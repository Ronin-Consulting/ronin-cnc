//! Event translation from winit to game key codes
//!
//! Translates winit KeyCode to scancodes (which the game uses via keyboard.h VK_* defines).
//! Also handles mouse button translation and modifier key tracking.

use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// Modifier bit flags (must match keyboard.h in the platform library)
pub const WWKEY_SHIFT_BIT: u32 = 0x100;
pub const WWKEY_CTRL_BIT: u32 = 0x200;
pub const WWKEY_ALT_BIT: u32 = 0x400;
pub const WWKEY_RLS_BIT: u32 = 0x800;

/// Mouse button codes (must match keyboard.h VK_LBUTTON, etc.)
pub const VK_LBUTTON: u32 = 1;
pub const VK_RBUTTON: u32 = 2;
pub const VK_MBUTTON: u32 = 3;

/// Translate winit KeyCode to scancode
///
/// The game uses scancodes directly as VK_* codes.
/// These values match keyboard.h in the platform library.
pub fn keycode_to_scancode(code: KeyCode) -> Option<u32> {
    Some(match code {
        // Letters (A = 4, etc.)
        KeyCode::KeyA => 4,
        KeyCode::KeyB => 5,
        KeyCode::KeyC => 6,
        KeyCode::KeyD => 7,
        KeyCode::KeyE => 8,
        KeyCode::KeyF => 9,
        KeyCode::KeyG => 10,
        KeyCode::KeyH => 11,
        KeyCode::KeyI => 12,
        KeyCode::KeyJ => 13,
        KeyCode::KeyK => 14,
        KeyCode::KeyL => 15,
        KeyCode::KeyM => 16,
        KeyCode::KeyN => 17,
        KeyCode::KeyO => 18,
        KeyCode::KeyP => 19,
        KeyCode::KeyQ => 20,
        KeyCode::KeyR => 21,
        KeyCode::KeyS => 22,
        KeyCode::KeyT => 23,
        KeyCode::KeyU => 24,
        KeyCode::KeyV => 25,
        KeyCode::KeyW => 26,
        KeyCode::KeyX => 27,
        KeyCode::KeyY => 28,
        KeyCode::KeyZ => 29,

        // Numbers (1 = 30, etc.)
        KeyCode::Digit1 => 30,
        KeyCode::Digit2 => 31,
        KeyCode::Digit3 => 32,
        KeyCode::Digit4 => 33,
        KeyCode::Digit5 => 34,
        KeyCode::Digit6 => 35,
        KeyCode::Digit7 => 36,
        KeyCode::Digit8 => 37,
        KeyCode::Digit9 => 38,
        KeyCode::Digit0 => 39,

        // Special keys
        KeyCode::Enter => 40,
        KeyCode::Escape => 41,
        KeyCode::Backspace => 42,
        KeyCode::Tab => 43,
        KeyCode::Space => 44,

        // Symbols
        KeyCode::Minus => 45,
        KeyCode::Equal => 46,
        KeyCode::BracketLeft => 47,
        KeyCode::BracketRight => 48,
        KeyCode::Backslash => 49,
        KeyCode::Semicolon => 51,
        KeyCode::Quote => 52,
        KeyCode::Backquote => 53,
        KeyCode::Comma => 54,
        KeyCode::Period => 55,
        KeyCode::Slash => 56,

        // Caps lock
        KeyCode::CapsLock => 57,

        // Function keys
        KeyCode::F1 => 58,
        KeyCode::F2 => 59,
        KeyCode::F3 => 60,
        KeyCode::F4 => 61,
        KeyCode::F5 => 62,
        KeyCode::F6 => 63,
        KeyCode::F7 => 64,
        KeyCode::F8 => 65,
        KeyCode::F9 => 66,
        KeyCode::F10 => 67,
        KeyCode::F11 => 68,
        KeyCode::F12 => 69,

        // Print screen, scroll lock, pause
        KeyCode::PrintScreen => 70,
        KeyCode::ScrollLock => 71,
        KeyCode::Pause => 72,
        KeyCode::Insert => 73,

        // Navigation
        KeyCode::Home => 74,
        KeyCode::PageUp => 75,
        KeyCode::Delete => 76,
        KeyCode::End => 77,
        KeyCode::PageDown => 78,
        KeyCode::ArrowRight => 79,
        KeyCode::ArrowLeft => 80,
        KeyCode::ArrowDown => 81,
        KeyCode::ArrowUp => 82,

        // Numpad
        KeyCode::NumLock => 83,
        KeyCode::NumpadDivide => 84,
        KeyCode::NumpadMultiply => 85,
        KeyCode::NumpadSubtract => 86,
        KeyCode::NumpadAdd => 87,
        KeyCode::NumpadEnter => 88,
        KeyCode::Numpad1 => 89,
        KeyCode::Numpad2 => 90,
        KeyCode::Numpad3 => 91,
        KeyCode::Numpad4 => 92,
        KeyCode::Numpad5 => 93,
        KeyCode::Numpad6 => 94,
        KeyCode::Numpad7 => 95,
        KeyCode::Numpad8 => 96,
        KeyCode::Numpad9 => 97,
        KeyCode::Numpad0 => 98,
        KeyCode::NumpadDecimal => 99,

        // Modifiers (used for Down() key state checking)
        KeyCode::ControlLeft | KeyCode::ControlRight => 224,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => 225,
        KeyCode::AltLeft | KeyCode::AltRight => 226,

        _ => return None,
    })
}

/// Translate winit MouseButton to VK button code
pub fn mouse_button_to_vk(button: MouseButton) -> Option<u32> {
    Some(match button {
        MouseButton::Left => VK_LBUTTON,
        MouseButton::Right => VK_RBUTTON,
        MouseButton::Middle => VK_MBUTTON,
        _ => return None,
    })
}

/// Track modifier key state
#[derive(Default, Clone, Copy)]
pub struct ModifierState {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl ModifierState {
    /// Convert to WWKEY modifier bits
    pub fn to_bits(&self) -> u32 {
        let mut bits = 0;
        if self.shift {
            bits |= WWKEY_SHIFT_BIT;
        }
        if self.ctrl {
            bits |= WWKEY_CTRL_BIT;
        }
        if self.alt {
            bits |= WWKEY_ALT_BIT;
        }
        bits
    }

    /// Update from winit ModifiersState
    pub fn update(&mut self, state: &winit::event::Modifiers) {
        self.shift = state.state().shift_key();
        self.ctrl = state.state().control_key();
        self.alt = state.state().alt_key();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_letter_keys() {
        assert_eq!(keycode_to_scancode(KeyCode::KeyA), Some(4));
        assert_eq!(keycode_to_scancode(KeyCode::KeyZ), Some(29));
    }

    #[test]
    fn test_special_keys() {
        assert_eq!(keycode_to_scancode(KeyCode::Escape), Some(41));
        assert_eq!(keycode_to_scancode(KeyCode::Enter), Some(40));
        assert_eq!(keycode_to_scancode(KeyCode::Space), Some(44));
    }

    #[test]
    fn test_arrow_keys() {
        assert_eq!(keycode_to_scancode(KeyCode::ArrowUp), Some(82));
        assert_eq!(keycode_to_scancode(KeyCode::ArrowDown), Some(81));
        assert_eq!(keycode_to_scancode(KeyCode::ArrowLeft), Some(80));
        assert_eq!(keycode_to_scancode(KeyCode::ArrowRight), Some(79));
    }

    #[test]
    fn test_modifier_bits() {
        let mut mods = ModifierState::default();
        assert_eq!(mods.to_bits(), 0);

        mods.shift = true;
        assert_eq!(mods.to_bits(), WWKEY_SHIFT_BIT);

        mods.ctrl = true;
        assert_eq!(mods.to_bits(), WWKEY_SHIFT_BIT | WWKEY_CTRL_BIT);
    }

    #[test]
    fn test_mouse_buttons() {
        assert_eq!(mouse_button_to_vk(MouseButton::Left), Some(1));
        assert_eq!(mouse_button_to_vk(MouseButton::Right), Some(2));
        assert_eq!(mouse_button_to_vk(MouseButton::Middle), Some(3));
    }
}
