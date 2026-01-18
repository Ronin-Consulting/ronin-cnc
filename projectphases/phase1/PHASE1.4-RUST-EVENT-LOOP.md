# Phase 1.4: Rust Event Loop

## Goal
Move the event loop from SDL to Rust (winit). Rust will handle window events and input, forwarding them to C++ game code via FFI.

## Prerequisites
- Phase 1.3 complete (Rust window with SDL rendering)
- Game playable with native macOS window

## Deliverables
- [ ] winit event loop running in Rust
- [ ] Keyboard events forwarded to C++ game code
- [ ] Mouse events forwarded to C++ game code
- [ ] Window events (focus, resize) handled properly
- [ ] Game fully playable with Rust event handling

## Architecture

```
┌─────────────────────────────────────────┐
│  Rust Event Loop (winit)                │
│                                         │
│  ┌───────────────────────────────────┐ │
│  │  Event::WindowEvent               │ │
│  │  - CloseRequested → quit game     │ │
│  │  - Focused → focus callbacks      │ │
│  │  - Resized → resize handling      │ │
│  └───────────────────────────────────┘ │
│  ┌───────────────────────────────────┐ │
│  │  Event::DeviceEvent               │ │
│  │  - KeyboardInput → key callback   │ │
│  │  - MouseMotion → mouse callback   │ │
│  │  - MouseButton → mouse callback   │ │
│  └───────────────────────────────────┘ │
│                 │                       │
│                 ▼ FFI callbacks         │
└─────────────────┼───────────────────────┘
                  │
┌─────────────────┼───────────────────────┐
│  C++ Game Code  │                       │
│                 ▼                       │
│  ┌───────────────────────────────────┐ │
│  │  WWKeyboardClass                  │ │
│  │  - Receives key events from Rust  │ │
│  │  - Queues for game processing     │ │
│  └───────────────────────────────────┘ │
│  ┌───────────────────────────────────┐ │
│  │  Game Logic                       │ │
│  │  - Processes queued input         │ │
│  │  - Updates game state             │ │
│  └───────────────────────────────────┘ │
└─────────────────────────────────────────┘
```

## Key Challenge

The game's main loop is in C++, but winit requires owning the event loop in Rust. We need to integrate these:

**Option A**: Run game logic from within winit's event loop
**Option B**: Use winit's `pump_events` (if available) from C++
**Option C**: Run event loop in separate thread, communicate via channels

We'll use **Option A** as it's most compatible with winit's model.

## Implementation Steps

### Step 1: Add Event Handling Module

**src/platform/events.rs**
```rust
//! Event handling and translation

use winit::event::{ElementState, Event, KeyEvent, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};
use std::os::raw::{c_int, c_uint};

// Key code translation table (winit → game key codes)
pub fn translate_key(key: PhysicalKey) -> Option<c_uint> {
    match key {
        PhysicalKey::Code(code) => translate_keycode(code),
        _ => None,
    }
}

fn translate_keycode(code: KeyCode) -> Option<c_uint> {
    // Map winit KeyCode to SDL scancodes (which the game uses)
    // This mapping matches SDLLIB/keyboard.h
    Some(match code {
        KeyCode::Escape => 0x01,
        KeyCode::Digit1 => 0x02,
        KeyCode::Digit2 => 0x03,
        KeyCode::Digit3 => 0x04,
        KeyCode::Digit4 => 0x05,
        KeyCode::Digit5 => 0x06,
        KeyCode::Digit6 => 0x07,
        KeyCode::Digit7 => 0x08,
        KeyCode::Digit8 => 0x09,
        KeyCode::Digit9 => 0x0A,
        KeyCode::Digit0 => 0x0B,
        KeyCode::KeyA => 0x1E,
        KeyCode::KeyB => 0x30,
        KeyCode::KeyC => 0x2E,
        KeyCode::KeyD => 0x20,
        KeyCode::KeyE => 0x12,
        KeyCode::KeyF => 0x21,
        KeyCode::KeyG => 0x22,
        KeyCode::KeyH => 0x23,
        KeyCode::KeyI => 0x17,
        KeyCode::KeyJ => 0x24,
        KeyCode::KeyK => 0x25,
        KeyCode::KeyL => 0x26,
        KeyCode::KeyM => 0x32,
        KeyCode::KeyN => 0x31,
        KeyCode::KeyO => 0x18,
        KeyCode::KeyP => 0x19,
        KeyCode::KeyQ => 0x10,
        KeyCode::KeyR => 0x13,
        KeyCode::KeyS => 0x1F,
        KeyCode::KeyT => 0x14,
        KeyCode::KeyU => 0x16,
        KeyCode::KeyV => 0x2F,
        KeyCode::KeyW => 0x11,
        KeyCode::KeyX => 0x2D,
        KeyCode::KeyY => 0x15,
        KeyCode::KeyZ => 0x2C,
        KeyCode::Space => 0x39,
        KeyCode::Enter => 0x1C,
        KeyCode::Tab => 0x0F,
        KeyCode::Backspace => 0x0E,
        KeyCode::ArrowUp => 0x48,
        KeyCode::ArrowDown => 0x50,
        KeyCode::ArrowLeft => 0x4B,
        KeyCode::ArrowRight => 0x4D,
        KeyCode::F1 => 0x3B,
        KeyCode::F2 => 0x3C,
        KeyCode::F3 => 0x3D,
        KeyCode::F4 => 0x3E,
        KeyCode::F5 => 0x3F,
        KeyCode::F6 => 0x40,
        KeyCode::F7 => 0x41,
        KeyCode::F8 => 0x42,
        KeyCode::F9 => 0x43,
        KeyCode::F10 => 0x44,
        KeyCode::F11 => 0x57,
        KeyCode::F12 => 0x58,
        // Add more as needed...
        _ => return None,
    })
}

pub fn translate_mouse_button(button: MouseButton) -> Option<c_uint> {
    Some(match button {
        MouseButton::Left => 0x01,   // VK_LBUTTON
        MouseButton::Right => 0x02,  // VK_RBUTTON
        MouseButton::Middle => 0x04, // VK_MBUTTON
        _ => return None,
    })
}

// Modifier flags (matches SDLLIB/keyboard.h)
pub const KN_SHIFT_BIT: c_uint = 0x100;
pub const KN_CTRL_BIT: c_uint = 0x200;
pub const KN_ALT_BIT: c_uint = 0x400;
pub const KN_RLSE_BIT: c_uint = 0x800;
```

### Step 2: Create FFI Callbacks to C++

**src/ffi/input.rs**
```rust
//! Input FFI to C++ game code

use std::os::raw::{c_int, c_uint};

extern "C" {
    /// Queue a key event for the game
    /// key: translated key code with modifier bits
    pub fn game_queue_key_event(key: c_uint);

    /// Queue a mouse button event
    /// button: mouse button code
    /// pressed: 1 if pressed, 0 if released
    /// x, y: mouse position
    pub fn game_queue_mouse_button(button: c_uint, pressed: c_int, x: c_int, y: c_int);

    /// Update mouse position
    pub fn game_set_mouse_position(x: c_int, y: c_int);

    /// Notify focus change
    pub fn game_set_focus(focused: c_int);

    /// Request game to quit
    pub fn game_request_quit();

    /// Called each frame to let game process
    /// Returns non-zero if game wants to quit
    pub fn game_frame_tick() -> c_int;
}
```

### Step 3: Implement C++ Callback Receivers

**SDLLIB/rust_input.cpp** (new file)
```cpp
#include "keyboard.h"
#include "mouse.h"
#include "ww_win.h"

extern WWKeyboardClass* Keyboard;
extern void (*Misc_Focus_Loss_Function)(void);
extern void (*Misc_Focus_Restore_Function)(void);
extern bool GameInFocus;
extern bool ReadyToQuit;

extern "C" {

void game_queue_key_event(unsigned int key) {
    if (Keyboard) {
        Keyboard->Queue_Key_Event(key);
    }
}

void game_queue_mouse_button(unsigned int button, int pressed, int x, int y) {
    if (Keyboard) {
        // Game handles mouse as keyboard events (legacy quirk)
        unsigned int key = button;
        if (!pressed) key |= 0x800; // Release bit
        Keyboard->Queue_Mouse_Event(key, x, y);
    }
}

void game_set_mouse_position(int x, int y) {
    // Update mouse tracking
    extern int MouseX, MouseY;
    MouseX = x;
    MouseY = y;
}

void game_set_focus(int focused) {
    if (focused && !GameInFocus) {
        GameInFocus = true;
        if (Misc_Focus_Restore_Function) {
            Misc_Focus_Restore_Function();
        }
    } else if (!focused && GameInFocus) {
        GameInFocus = false;
        if (Misc_Focus_Loss_Function) {
            Misc_Focus_Loss_Function();
        }
    }
}

void game_request_quit() {
    ReadyToQuit = true;
}

int game_frame_tick() {
    // Process one frame of game logic
    // This will be called from Rust's event loop
    extern int Main_Loop();
    return Main_Loop();
}

} // extern "C"
```

### Step 4: Main Event Loop in Rust

**src/platform/event_loop.rs**
```rust
//! Main event loop integration

use crate::ffi::input::*;
use crate::platform::events::*;
use winit::{
    event::{Event, WindowEvent, DeviceEvent, ElementState},
    event_loop::{ControlFlow, EventLoop},
};

pub fn run_event_loop(event_loop: EventLoop<()>) {
    let mut modifiers = 0u32;

    event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::Poll);

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    unsafe { game_request_quit(); }
                    elwt.exit();
                }

                WindowEvent::Focused(focused) => {
                    unsafe { game_set_focus(if focused { 1 } else { 0 }); }
                }

                WindowEvent::KeyboardInput { event, .. } => {
                    if let Some(keycode) = translate_key(event.physical_key) {
                        let mut key = keycode;

                        // Add modifier bits
                        key |= modifiers;

                        // Add release bit if key up
                        if event.state == ElementState::Released {
                            key |= KN_RLSE_BIT;
                        }

                        unsafe { game_queue_key_event(key); }
                    }

                    // Track modifier state
                    // (handled via ModifiersChanged event)
                }

                WindowEvent::ModifiersChanged(mods) => {
                    modifiers = 0;
                    if mods.state().shift_key() { modifiers |= KN_SHIFT_BIT; }
                    if mods.state().control_key() { modifiers |= KN_CTRL_BIT; }
                    if mods.state().alt_key() { modifiers |= KN_ALT_BIT; }
                }

                WindowEvent::CursorMoved { position, .. } => {
                    unsafe {
                        game_set_mouse_position(
                            position.x as i32,
                            position.y as i32
                        );
                    }
                }

                WindowEvent::MouseInput { state, button, .. } => {
                    if let Some(btn) = translate_mouse_button(button) {
                        let pressed = if state == ElementState::Pressed { 1 } else { 0 };
                        // Get current mouse position
                        // (we'd need to track this)
                        unsafe {
                            game_queue_mouse_button(btn, pressed, 0, 0);
                        }
                    }
                }

                _ => {}
            }

            Event::AboutToWait => {
                // Run one frame of game logic
                let should_quit = unsafe { game_frame_tick() };
                if should_quit != 0 {
                    elwt.exit();
                }
            }

            _ => {}
        }
    }).expect("Event loop error");
}
```

### Step 5: Update Entry Point

**src/bin/ra.rs**
```rust
use ronin_cnc::platform::{window::GameWindow, event_loop::run_event_loop};
use ronin_cnc::ffi::game::ra_game_init;

fn main() {
    env_logger::init();
    log::info!("Red Alert - Starting");

    // Create window
    let mut game_window = GameWindow::new(Default::default());

    // Initialize game (but don't run main loop yet)
    unsafe { ra_game_init(); }

    // Take event loop and run it
    if let Some(event_loop) = game_window.take_event_loop() {
        run_event_loop(event_loop);
    }

    log::info!("Red Alert - Exiting");
}
```

## Testing Checklist

- [ ] `cargo build --bin ra` compiles
- [ ] Game launches and shows window
- [ ] Keyboard input works (menus, game commands)
- [ ] Mouse clicks work (buttons, unit selection)
- [ ] Mouse movement works (cursor, scrolling)
- [ ] Window focus/unfocus handled correctly
- [ ] Window close button quits game
- [ ] Alt+Tab works properly
- [ ] Game runs at correct speed (frame timing)

## Common Issues

### Input Lag
- Ensure events are processed immediately, not batched
- Check that game_frame_tick is called frequently enough

### Wrong Key Codes
- Key mapping might differ between platforms
- Add debug logging to verify translations

### Mouse Coordinates Wrong
- Check coordinate space (logical vs physical pixels)
- Handle DPI scaling

### Game Runs Too Fast/Slow
- AboutToWait might fire too often/rarely
- May need frame timing in Rust

## Next Phase

Once input is working correctly, proceed to [Phase 1.5: Rust Graphics](PHASE1.5-RUST-GRAPHICS.md)

## Rollback

```bash
# Revert to SDL event handling
# Re-enable SDL_Event_Loop in C++
# Remove USE_RUST_EVENTS flag
```
