# Phase 1.7: Integration & SDL2 Removal

## Goal
Final integration of all Rust platform components. Remove SDL2 dependency entirely. The game will run purely on Rust platform code (winit, wgpu, cpal).

## Prerequisites
- Phase 1.6 complete (Rust audio working)
- All platform components functional individually
- Game playable with Rust window, events, graphics, and audio

## Deliverables
- [ ] SDL2 dependency removed from Cargo.toml/build.rs
- [ ] All SDL2 code paths removed from C++
- [ ] Game compiles and links without SDL2
- [ ] Both RA and TD fully playable
- [ ] Performance comparable to SDL2 version
- [ ] All features working (graphics, audio, input)

## Architecture

### Before (Hybrid)
```
┌─────────────────────────────────────────────────────────────┐
│  Rust Layer                                                  │
│  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐       │
│  │ winit   │  │ wgpu    │  │ cpal    │  │ Events  │       │
│  └─────────┘  └─────────┘  └─────────┘  └─────────┘       │
└─────────────────────────────────────────────────────────────┘
                              │
┌─────────────────────────────┼───────────────────────────────┐
│  C++ Game Code              │                               │
│                             ▼                               │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  SDLLIB (still present, unused)                      │   │
│  │  - window.cpp                                        │   │
│  │  - audio.cpp                                         │   │
│  │  - keyboard.cpp                                      │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

### After (Clean)
```
┌─────────────────────────────────────────────────────────────┐
│  Rust Platform Layer                                         │
│                                                              │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐        │
│  │ Window      │  │ Graphics    │  │ Audio       │        │
│  │ (winit)     │  │ (wgpu)      │  │ (cpal)      │        │
│  ├─────────────┤  ├─────────────┤  ├─────────────┤        │
│  │ Events      │  │ Renderer    │  │ Mixer       │        │
│  │ (input)     │  │ (8-bit→GPU) │  │ (multi-ch)  │        │
│  └─────────────┘  └─────────────┘  └─────────────┘        │
│         │               │                │                  │
│         └───────────────┴────────────────┘                  │
│                         │                                   │
│                         ▼ FFI (clean interface)             │
└─────────────────────────┼───────────────────────────────────┘
                          │
┌─────────────────────────┼───────────────────────────────────┐
│  C++ Game Code          │                                   │
│                         ▼                                   │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  Game Logic (unchanged)                              │   │
│  │  - Unit AI, pathfinding                              │   │
│  │  - Mission scripting                                 │   │
│  │  - Networking                                        │   │
│  └─────────────────────────────────────────────────────┘   │
│                                                             │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  Rendering (8-bit)                                   │   │
│  │  - Sprites, terrain                                  │   │
│  │  - UI elements                                       │   │
│  │  - Palette management                                │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

## Implementation Steps

### Step 1: Create Unified Platform Interface

**src/platform/mod.rs**
```rust
//! Unified platform layer

pub mod window;
pub mod events;
pub mod graphics;
pub mod audio;

use std::sync::Arc;
use parking_lot::Mutex;

/// Platform state - single point of access
pub struct Platform {
    pub window: window::GameWindow,
    pub graphics: graphics::Graphics,
    pub audio: audio::Audio,
}

impl Platform {
    pub fn new(config: PlatformConfig) -> Result<Self, String> {
        let window = window::GameWindow::new(window::WindowConfig {
            title: config.title,
            width: config.width,
            height: config.height,
        });

        let graphics = graphics::Graphics::new(&window)?;
        let audio = audio::Audio::new()?;

        Ok(Self {
            window,
            graphics,
            audio,
        })
    }
}

pub struct PlatformConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl Default for PlatformConfig {
    fn default() -> Self {
        Self {
            title: "Ronin C&C".to_string(),
            width: 640,
            height: 400,
        }
    }
}

// Global platform instance
static PLATFORM: Mutex<Option<Platform>> = Mutex::new(None);

pub fn init(config: PlatformConfig) -> Result<(), String> {
    let platform = Platform::new(config)?;
    *PLATFORM.lock() = Some(platform);
    Ok(())
}

pub fn shutdown() {
    *PLATFORM.lock() = None;
}

pub fn with_platform<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&Platform) -> R,
{
    PLATFORM.lock().as_ref().map(f)
}

pub fn with_platform_mut<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut Platform) -> R,
{
    PLATFORM.lock().as_mut().map(f)
}
```

### Step 2: Unified FFI Layer

**src/ffi/platform.rs**
```rust
//! Clean FFI interface for C++ game code

use crate::platform;
use std::os::raw::{c_char, c_int, c_uchar};

// ============ Initialization ============

#[no_mangle]
pub unsafe extern "C" fn rust_platform_init(
    title: *const c_char,
    width: c_int,
    height: c_int,
) -> c_int {
    let title = std::ffi::CStr::from_ptr(title)
        .to_string_lossy()
        .into_owned();

    let config = platform::PlatformConfig {
        title,
        width: width as u32,
        height: height as u32,
    };

    match platform::init(config) {
        Ok(()) => 1,
        Err(e) => {
            log::error!("Platform init failed: {}", e);
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn rust_platform_shutdown() {
    platform::shutdown();
}

// ============ Graphics ============

#[no_mangle]
pub unsafe extern "C" fn rust_render_frame(
    pixels: *const c_uchar,
    palette: *const c_uchar,
    width: c_int,
    height: c_int,
) {
    platform::with_platform(|p| {
        let pixel_slice = std::slice::from_raw_parts(
            pixels,
            (width * height) as usize
        );
        let palette_slice = std::slice::from_raw_parts(
            palette,
            256 * 3
        );
        p.graphics.render_frame(pixel_slice, palette_slice);
    });
}

#[no_mangle]
pub extern "C" fn rust_present_frame() {
    platform::with_platform(|p| {
        p.graphics.present();
    });
}

// ============ Audio ============

#[no_mangle]
pub unsafe extern "C" fn rust_play_sample(
    data: *const i16,
    length: c_int,
    sample_rate: c_int,
    volume: c_int,
) -> c_int {
    platform::with_platform(|p| {
        let data_slice = std::slice::from_raw_parts(data, length as usize);
        p.audio.play_sfx_raw(data_slice, sample_rate as u32, volume as f32 / 255.0)
            .map(|ch| ch as c_int)
            .unwrap_or(-1)
    }).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn rust_stop_sample(channel: c_int) {
    platform::with_platform(|p| {
        if channel >= 0 {
            p.audio.stop_sfx(channel as usize);
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn rust_play_music(
    data: *const i16,
    length: c_int,
    sample_rate: c_int,
    looping: c_int,
) {
    platform::with_platform(|p| {
        let data_slice = std::slice::from_raw_parts(data, length as usize);
        p.audio.play_music_raw(data_slice, sample_rate as u32, looping != 0);
    });
}

#[no_mangle]
pub extern "C" fn rust_stop_music() {
    platform::with_platform(|p| {
        p.audio.stop_music();
    });
}

#[no_mangle]
pub extern "C" fn rust_set_volume(volume: c_int) {
    platform::with_platform(|p| {
        p.audio.set_master_volume((volume as f32) / 255.0);
    });
}

// ============ Input State ============

#[no_mangle]
pub extern "C" fn rust_get_mouse_x() -> c_int {
    platform::with_platform(|p| p.window.mouse_x() as c_int).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn rust_get_mouse_y() -> c_int {
    platform::with_platform(|p| p.window.mouse_y() as c_int).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn rust_is_key_down(key: c_int) -> c_int {
    platform::with_platform(|p| {
        if p.window.is_key_down(key as u32) { 1 } else { 0 }
    }).unwrap_or(0)
}
```

### Step 3: Remove SDL2 from C++

**SDLLIB/window.cpp** - Replace entirely:
```cpp
// SDL2 removed - all platform code now in Rust

extern "C" {
    int rust_platform_init(const char* title, int width, int height);
    void rust_platform_shutdown();
    void rust_render_frame(unsigned char* pixels, unsigned char* palette, int width, int height);
    void rust_present_frame();
}

void* MainWindow = nullptr;  // Kept for compatibility, unused

void SDL_Create_Main_Window(const char *title, int width, int height)
{
    rust_platform_init(title, width, height);
}

void SDL_Destroy_Main_Window()
{
    rust_platform_shutdown();
}

// Event loop now in Rust - this is a no-op
void SDL_Event_Loop()
{
    // Events handled by Rust winit event loop
}
```

**SDLLIB/audio.cpp** - Replace entirely:
```cpp
// SDL2 audio removed - all audio now in Rust

extern "C" {
    int rust_play_sample(short* data, int length, int sample_rate, int volume);
    void rust_stop_sample(int channel);
    void rust_play_music(short* data, int length, int sample_rate, int looping);
    void rust_stop_music();
    void rust_set_volume(int volume);
}

int Audio_Init(int bits_per_sample, int stereo, int rate, int reverse_channels)
{
    // Audio initialized by Rust platform
    return 1;
}

void Audio_End()
{
    // Audio shutdown by Rust platform
}

int Play_Sample(void* sample_data, int length, int priority, int volume)
{
    return rust_play_sample((short*)sample_data, length / 2, 22050, volume);
}

void Stop_Sample(int channel)
{
    rust_stop_sample(channel);
}

void Set_Sample_Volume(int volume)
{
    rust_set_volume(volume);
}
```

### Step 4: Update CMakeLists.txt

Remove SDL2 dependency:
```cmake
# Remove these lines:
# find_package(SDL2 REQUIRED)
# target_link_libraries(ra_game SDL2::SDL2)

# SDLLIB becomes just thin wrappers to Rust
add_library(sdllib STATIC
    SDLLIB/window.cpp
    SDLLIB/audio.cpp
    SDLLIB/keyboard.cpp
)

# No SDL2 needed anymore
target_include_directories(sdllib PUBLIC SDLLIB/include)
```

### Step 5: Update build.rs

```rust
use std::env;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Build C++ code
    let dst = cmake::Config::new(".")
        .define("CMAKE_BUILD_TYPE", "Release")
        .build_target("ra_game")
        .build();

    println!("cargo:rustc-link-search=native={}/build/CODE", dst.display());
    println!("cargo:rustc-link-lib=static=ra_game");

    // System libraries (no SDL2!)
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rustc-link-lib=framework=Cocoa");
        println!("cargo:rustc-link-lib=framework=IOKit");
        println!("cargo:rustc-link-lib=framework=CoreVideo");
        println!("cargo:rustc-link-lib=framework=CoreAudio");
        println!("cargo:rustc-link-lib=framework=AudioToolbox");
        println!("cargo:rustc-link-lib=framework=Metal");
        println!("cargo:rustc-link-lib=framework=QuartzCore");
        println!("cargo:rustc-link-lib=c++");
    }

    println!("cargo:rerun-if-changed=CODE/");
    println!("cargo:rerun-if-changed=BRIDGE/");
}
```

### Step 6: Final Entry Point

**src/bin/ra.rs**
```rust
use ronin_cnc::platform::{self, PlatformConfig};
use ronin_cnc::ffi::game::ra_game_init;

fn main() {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info")
    ).init();

    log::info!("Red Alert - Starting (Pure Rust Platform)");

    // Initialize platform
    let config = PlatformConfig {
        title: "Red Alert".to_string(),
        width: 640,
        height: 400,
    };

    if let Err(e) = platform::init(config) {
        log::error!("Failed to initialize platform: {}", e);
        std::process::exit(1);
    }

    // Initialize game
    unsafe { ra_game_init(); }

    // Run event loop (takes ownership)
    platform::with_platform_mut(|p| {
        if let Some(event_loop) = p.window.take_event_loop() {
            ronin_cnc::platform::events::run_event_loop(event_loop);
        }
    });

    platform::shutdown();
    log::info!("Red Alert - Exiting");
}
```

## Testing Checklist

### Functionality
- [ ] Game launches without SDL2 installed
- [ ] Window appears with correct title and size
- [ ] Keyboard input works (all keys)
- [ ] Mouse input works (movement, clicks)
- [ ] Graphics render correctly (no artifacts)
- [ ] Sound effects play
- [ ] Music plays and loops
- [ ] Volume controls work
- [ ] Window resize works
- [ ] Fullscreen toggle works
- [ ] Alt+Tab works correctly
- [ ] Window close quits game

### Red Alert
- [ ] Red Alert fully playable
- [ ] Mission completion works
- [ ] Save/load works
- [ ] Multiplayer works (if applicable)

### Performance
- [ ] Frame rate >= 60 FPS
- [ ] No audio glitches
- [ ] No input lag
- [ ] Memory usage reasonable
- [ ] CPU usage reasonable

### Platform
- [ ] macOS builds without SDL2
- [ ] App bundle works correctly
- [ ] Dock icon appears
- [ ] Menu bar works

## Cleanup Tasks

After everything works:

1. **Remove SDL2 headers**
   ```bash
   rm -rf SDLLIB/include/SDL*.h
   ```

2. **Remove unused SDLLIB code**
   - Delete any remaining SDL-specific implementations
   - Keep only thin FFI wrappers to Rust

3. **Update documentation**
   - Remove SDL2 from README build instructions
   - Document new Rust platform requirements

4. **Clean up CMake**
   - Remove all SDL2 references
   - Simplify to just C++ game code compilation

## Verification Commands

```bash
# Verify SDL2 is not linked
otool -L target/release/ra | grep -i sdl
# Should show nothing

# Verify Rust dependencies
cargo tree | grep -E "(winit|wgpu|cpal)"
# Should show these crates

# Check binary size (should be smaller without SDL2)
ls -lh target/release/ra

# Run game
cd gamedata/ra && ../../target/release/ra
```

## Rollback

If integration fails:
```bash
# The USE_RUST_* flags allow easy fallback
# Remove flags from CMakeLists.txt to restore SDL2 path

# Or restore from git
git checkout .
```

## Success Criteria

Phase 1 is complete when:
1. Game launches purely from Rust (no SDL2)
2. Native macOS window with proper behavior
3. Metal rendering via wgpu
4. Native audio via cpal
5. All input working correctly
6. RA fully playable
7. Performance matches or exceeds SDL2 version

## Next Phase

With the Rust platform layer complete, proceed to:
- **Phase 2**: [macOS App Bundle](../PHASE2-MACOS-APP.md)
- **Phase 3**: [WebAssembly Port](../PHASE3-WEBASSEMBLY.md)
