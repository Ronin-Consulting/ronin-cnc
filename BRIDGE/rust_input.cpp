/**
 * Rust Input FFI - Event receivers for Phase 1.4 Rust event loop
 *
 * This file provides the C++ side of the FFI for Rust to forward input events
 * to the game. It also provides game lifecycle functions (init, frame tick, shutdown).
 */

#include <stdio.h>

#include "keyboard.h"
#include "mouse.h"
#include "ww_win.h"

// External game state
extern WWKeyboardClass *Keyboard;
extern bool GameInFocus;
extern bool ReadyToQuit;
extern void (*Misc_Focus_Loss_Function)(void);
extern void (*Misc_Focus_Restore_Function)(void);

// Mouse button state for Phase 1.4 (tracked by Rust event system)
#ifdef USE_RUST_EVENTS
static bool RustMouseLeftDown = false;
static bool RustMouseRightDown = false;
static bool RustMouseMiddleDown = false;
#endif

extern "C" {

#ifdef USE_RUST_EVENTS
/**
 * Get mouse button state (called from keyboard.cpp in Phase 1.4 mode)
 *
 * @param button 1=left, 2=right, 3=middle
 * @return 1 if pressed, 0 if not
 */
int rust_get_mouse_button(int button) {
    switch (button) {
        case 1: return RustMouseLeftDown ? 1 : 0;
        case 2: return RustMouseRightDown ? 1 : 0;
        case 3: return RustMouseMiddleDown ? 1 : 0;
        default: return 0;
    }
}
#endif

/**
 * Queue a keyboard event from Rust
 *
 * @param scancode Scancode (matches VK_* defines)
 * @param modifiers Modifier bits (WWKEY_SHIFT_BIT, WWKEY_CTRL_BIT, WWKEY_ALT_BIT)
 * @param pressed 1 if pressed, 0 if released
 */
void game_key_event(unsigned int scancode, unsigned int modifiers, int pressed) {
    if (!Keyboard) return;

    unsigned int key = scancode | modifiers;
    if (!pressed) {
        key |= WWKEY_RLS_BIT;
    }

    Keyboard->Put(key);
}

/**
 * Queue a mouse button event from Rust
 *
 * @param button Button code (VK_LBUTTON=1, VK_RBUTTON=2, VK_MBUTTON=3)
 * @param x Mouse X position
 * @param y Mouse Y position
 * @param pressed 1 if pressed, 0 if released
 */
void game_mouse_button(unsigned int button, int x, int y, int pressed) {
    if (!Keyboard) {
        return;
    }

#ifdef USE_RUST_EVENTS
    // Track button state for polling (Rust event system)
    switch (button) {
        case 1: RustMouseLeftDown = (pressed != 0); break;
        case 2: RustMouseRightDown = (pressed != 0); break;
        case 3: RustMouseMiddleDown = (pressed != 0); break;
    }
#endif

    unsigned int key = button;
    if (!pressed) {
        key |= WWKEY_RLS_BIT;
    }

    // Mouse buttons are queued as: button code, x, y (3 entries)
    Keyboard->Put(key);
    Keyboard->Put(x);
    Keyboard->Put(y);
}

/**
 * Update mouse position from Rust
 */
void game_mouse_motion(int x, int y) {
    Update_Mouse_Pos(x, y);
}

/**
 * Handle focus change from Rust
 */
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

/**
 * Request game quit from Rust (window close button)
 */
void game_request_quit() {
    ReadyToQuit = true;
}

// Forward declarations for functions in startup.cpp
extern int Game_Init_For_Rust(int argc, char **argv);
extern int Game_Frame_Tick_For_Rust(void);
extern void Game_Shutdown_For_Rust(void);

/**
 * Initialize the game (called from Rust before event loop starts)
 *
 * This performs all game initialization up to (but not including) the main loop.
 * Note: Window and platform are already initialized by Rust calling platform_init_with_window().
 *
 * @return 0 on success, non-zero on failure
 */
int game_init(int argc, char **argv) {
    // Set focus since we're starting
    GameInFocus = true;

    // Call the refactored initialization in startup.cpp
    return Game_Init_For_Rust(argc, argv);
}

/**
 * Run one frame of game logic (called from Rust event loop)
 *
 * @return Non-zero if game wants to quit
 */
int game_frame_tick() {
    // Call the refactored frame tick in startup.cpp
    // This handles Main_Loop, special dialogs, and game restart via Select_Game
    return Game_Frame_Tick_For_Rust();
}

/**
 * Shutdown the game (called from Rust after event loop exits)
 */
void game_shutdown() {
    Game_Shutdown_For_Rust();
}

} // extern "C"
