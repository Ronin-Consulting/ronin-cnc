# Phase 1.3: Rust Window (winit)

## Goal
Replace SDL2 window creation with Rust's `winit`. The game will use a native macOS window while SDL2 still handles rendering (by rendering into the Rust-owned window).

## Prerequisites
- Phase 1.2 complete (Rust entry point works)
- Game fully playable via `cargo run --bin ra`

## Deliverables
- [ ] Window created by winit (native macOS window)
- [ ] SDL2 renderer attached to winit window
- [ ] Proper macOS window behavior (Dock icon, minimize, etc.)
- [ ] Game still fully playable

## Architecture

```
┌─────────────────────────────────────┐
│  Rust                               │
│  ┌─────────────────────────────┐   │
│  │  winit                       │   │
│  │  - Window creation           │   │
│  │  - Native macOS window       │   │
│  │  - Window handle (RawWindow) │   │
│  └─────────────────────────────┘   │
│              │                      │
│              ▼ raw window handle    │
└──────────────┼──────────────────────┘
               │
┌──────────────┼──────────────────────┐
│  C++ / SDL2  │                      │
│              ▼                      │
│  ┌─────────────────────────────┐   │
│  │  SDL_CreateWindowFrom()     │   │
│  │  - Attaches to Rust window  │   │
│  │  - Creates renderer         │   │
│  │  - Renders as before        │   │
│  └─────────────────────────────┘   │
└─────────────────────────────────────┘
```

## Key Insight

SDL2 has `SDL_CreateWindowFrom()` which creates an SDL window from an existing native window handle. This allows:
1. Rust creates the window with winit
2. C++/SDL attaches to that window for rendering
3. We get native macOS window behavior

## Implementation Steps

### Step 1: Add Dependencies

**Cargo.toml**
```toml
[dependencies]
winit = "0.29"
raw-window-handle = "0.5"
log = "0.4"
env_logger = "0.10"
libc = "0.2"

[target.'cfg(target_os = "macos")'.dependencies]
cocoa = "0.25"
objc = "0.2"
```

### Step 2: Create Rust Window Module

**src/platform/mod.rs**
```rust
pub mod window;
```

**src/platform/window.rs**
```rust
//! Window management using winit

use raw_window_handle::{HasRawWindowHandle, RawWindowHandle};
use std::sync::Arc;
use winit::{
    dpi::LogicalSize,
    event_loop::EventLoop,
    window::{Window, WindowBuilder},
};

/// Window configuration
pub struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Ronin C&C".to_string(),
            width: 640,
            height: 400,
        }
    }
}

/// Our window wrapper
pub struct GameWindow {
    window: Arc<Window>,
    event_loop: Option<EventLoop<()>>,
}

impl GameWindow {
    /// Create a new window
    pub fn new(config: WindowConfig) -> Self {
        let event_loop = EventLoop::new().expect("Failed to create event loop");

        let window = WindowBuilder::new()
            .with_title(&config.title)
            .with_inner_size(LogicalSize::new(config.width, config.height))
            .with_resizable(true)
            .build(&event_loop)
            .expect("Failed to create window");

        Self {
            window: Arc::new(window),
            event_loop: Some(event_loop),
        }
    }

    /// Get the raw window handle for SDL2
    pub fn raw_handle(&self) -> RawWindowHandle {
        self.window.raw_window_handle()
    }

    /// Get window dimensions
    pub fn size(&self) -> (u32, u32) {
        let size = self.window.inner_size();
        (size.width, size.height)
    }

    /// Take the event loop (can only be done once)
    pub fn take_event_loop(&mut self) -> Option<EventLoop<()>> {
        self.event_loop.take()
    }
}

// Global window instance (accessed from C++)
static mut GAME_WINDOW: Option<GameWindow> = None;

/// Initialize the window (called from Rust main)
#[no_mangle]
pub extern "C" fn rust_create_window(
    title: *const std::os::raw::c_char,
    width: i32,
    height: i32,
) -> *mut std::ffi::c_void {
    let title = unsafe {
        std::ffi::CStr::from_ptr(title)
            .to_string_lossy()
            .into_owned()
    };

    let config = WindowConfig {
        title,
        width: width as u32,
        height: height as u32,
    };

    let window = GameWindow::new(config);

    // Get the native window handle for SDL
    let handle = match window.raw_handle() {
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(handle) => handle.ns_view as *mut std::ffi::c_void,
        #[cfg(target_os = "windows")]
        RawWindowHandle::Win32(handle) => handle.hwnd as *mut std::ffi::c_void,
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(handle) => handle.window as *mut std::ffi::c_void,
        _ => std::ptr::null_mut(),
    };

    unsafe {
        GAME_WINDOW = Some(window);
    }

    handle
}

/// Destroy the window
#[no_mangle]
pub extern "C" fn rust_destroy_window() {
    unsafe {
        GAME_WINDOW = None;
    }
}
```

### Step 3: Modify SDLLIB/window.cpp

Replace SDL window creation with using the Rust-provided window:

```cpp
#include <stdio.h>
#include <SDL.h>
#include "ww_win.h"
#include "gbuffer.h"

// FFI to Rust
extern "C" {
    void* rust_create_window(const char* title, int width, int height);
    void rust_destroy_window();
}

SDL_Renderer *SDLRenderer;
Uint32 ForceRenderEventID;

// Indicates if we're using Rust window
static bool using_rust_window = false;

void SDL_Create_Main_Window(const char *title, int width, int height)
{
    SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO);

#ifdef USE_RUST_WINDOW
    // Get native window handle from Rust
    void* native_handle = rust_create_window(title, width, height);

    if (native_handle) {
        // Create SDL window from Rust's native window
        MainWindow = SDL_CreateWindowFrom(native_handle);
        using_rust_window = true;
    } else {
        // Fallback to SDL window
        MainWindow = SDL_CreateWindow(title, SDL_WINDOWPOS_CENTERED,
            SDL_WINDOWPOS_CENTERED, width, height,
            SDL_WINDOW_RESIZABLE | SDL_WINDOW_ALLOW_HIGHDPI);
    }
#else
    // Original SDL window creation
    MainWindow = SDL_CreateWindow(title, SDL_WINDOWPOS_CENTERED,
        SDL_WINDOWPOS_CENTERED, width, height,
        SDL_WINDOW_RESIZABLE | SDL_WINDOW_ALLOW_HIGHDPI);
#endif

    ForceRenderEventID = SDL_RegisterEvents(1);
    SDLRenderer = SDL_CreateRenderer((SDL_Window *)MainWindow, -1,
        SDL_RENDERER_PRESENTVSYNC);
    SDL_RenderSetLogicalSize(SDLRenderer, width, height);
    SDL_RenderSetIntegerScale(SDLRenderer, SDL_TRUE);

    SDL_RenderClear(SDLRenderer);
    SDL_RenderPresent(SDLRenderer);
}

void SDL_Destroy_Main_Window()
{
    if (SDLRenderer) {
        SDL_DestroyRenderer(SDLRenderer);
        SDLRenderer = nullptr;
    }

    if (MainWindow) {
        SDL_DestroyWindow((SDL_Window*)MainWindow);
        MainWindow = nullptr;
    }

#ifdef USE_RUST_WINDOW
    if (using_rust_window) {
        rust_destroy_window();
        using_rust_window = false;
    }
#endif
}
```

### Step 4: Add Compile Flag

**CMakeLists.txt**
```cmake
# Enable Rust window when building with Cargo
if(DEFINED ENV{CARGO_MANIFEST_DIR})
    add_definitions(-DUSE_RUST_WINDOW)
endif()
```

### Step 5: Update Rust Entry Point

**src/bin/ra.rs**
```rust
use ronin_cnc::ffi::game::{args_to_c, ra_game_main};
use ronin_cnc::platform::window;

fn main() {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info")
    ).init();

    log::info!("Red Alert - Starting from Rust with native window");

    let (argc, argv, _args) = args_to_c();

    // Game will call rust_create_window() during init
    let exit_code = unsafe { ra_game_main(argc, argv.as_ptr()) };

    log::info!("Red Alert - Exiting with code {}", exit_code);
    std::process::exit(exit_code);
}
```

## Testing Checklist

- [ ] `cargo build --bin ra` compiles
- [ ] Game window appears as native macOS window
- [ ] Window shows in Dock with proper icon
- [ ] Window can be minimized/maximized
- [ ] Window can be resized
- [ ] Game renders correctly
- [ ] SDL-only build still works (without USE_RUST_WINDOW)
- [ ] Both RA and TD work

## macOS-Specific Behavior

With a native winit window, you should see:
- Proper Dock icon
- Window appears in Window menu
- Standard window controls (traffic lights)
- Proper fullscreen behavior
- Mission Control integration

## Common Issues

### Black Window
- SDL_CreateWindowFrom might not inherit all properties
- Ensure SDL_RenderClear is called before first present

### Window Not Responding
- Event loop might not be running
- In this phase, SDL still handles events

### Incorrect Size
- winit uses logical pixels, SDL might use physical
- Handle DPI scaling properly

## Next Phase

Once this phase is complete and the game runs with a native macOS window, proceed to [Phase 1.4: Rust Event Loop](PHASE1.4-RUST-EVENT-LOOP.md)

## Rollback

```bash
# Remove USE_RUST_WINDOW flag, revert window.cpp
git checkout SDLLIB/window.cpp

# Game falls back to pure SDL
cargo build --bin ra  # Still works, uses SDL window
```
