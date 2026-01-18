//! Input FFI bindings to C++ game code
//!
//! These functions are implemented in the platform library (rust_input.cpp) and handle
//! forwarding input events from Rust to the game's existing input system.

use std::os::raw::c_int;

extern "C" {
    /// Queue a keyboard event for the game
    ///
    /// # Arguments
    /// * `scancode` - Scancode (matches VK_* defines in keyboard.h)
    /// * `modifiers` - Modifier bits (WWKEY_SHIFT_BIT, WWKEY_CTRL_BIT, WWKEY_ALT_BIT)
    /// * `pressed` - 1 if key pressed, 0 if released
    pub fn game_key_event(scancode: u32, modifiers: u32, pressed: c_int);

    /// Queue a mouse button event
    ///
    /// # Arguments
    /// * `button` - Button code (VK_LBUTTON=1, VK_RBUTTON=2, VK_MBUTTON=3)
    /// * `x`, `y` - Mouse position in logical pixels
    /// * `pressed` - 1 if button pressed, 0 if released
    pub fn game_mouse_button(button: u32, x: c_int, y: c_int, pressed: c_int);

    /// Update mouse cursor position
    ///
    /// Called on mouse movement to update the game's tracked cursor position.
    pub fn game_mouse_motion(x: c_int, y: c_int);

    /// Notify the game of focus change
    ///
    /// # Arguments
    /// * `focused` - 1 if window gained focus, 0 if lost focus
    pub fn game_set_focus(focused: c_int);

    /// Request the game to quit
    ///
    /// Called when the window close button is pressed.
    pub fn game_request_quit();

    /// Initialize the game (called before event loop starts)
    ///
    /// This performs all game initialization up to (but not including) the main loop.
    /// Returns 0 on success, non-zero on failure.
    pub fn game_init(argc: c_int, argv: *const *const i8) -> c_int;

    /// Run one frame of game logic
    ///
    /// This is called from Rust's event loop on each AboutToWait event.
    /// Returns non-zero if the game wants to quit.
    pub fn game_frame_tick() -> c_int;

    /// Shutdown the game
    ///
    /// Called after the event loop exits to clean up.
    pub fn game_shutdown();
}
