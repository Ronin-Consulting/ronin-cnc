#include <string.h>

#include "keyboard.h"
#include "mouse.h"
#include "ww_win.h"

// Platform event loop (defined in compatstubs.cpp)
void Platform_Event_Loop();

// Rust FFI for getting mouse button state
extern "C" int rust_get_mouse_button(int button);

// Rust FFI for getting modifier state (returns WWKEY bits)
extern "C" unsigned int rust_get_mod_state(void);

WWKeyboardClass::WWKeyboardClass() : MouseQX(0), MouseQY(0), Head(0), Tail(0)
{
    // clear buffer
    memset(Buffer, 0, 256);
}

bool WWKeyboardClass::Check(void)
{
    // poll for events, return key if any pressed
    Platform_Event_Loop();

    if(Head == Tail) return false;

    return Buffer[Head];
}

int WWKeyboardClass::Get(void)
{
	while(!Check()) {}								// wait for key in buffer
	return Buff_Get();
}

bool WWKeyboardClass::Put(int key)
{
	int	temp = (Tail + 1) & 255;
	if(temp != Head)
	{
		Buffer[Tail] = (short)key;

		Tail = temp;
		return true;
	}
	return false;
}

bool WWKeyboardClass::Put_Key_Message(unsigned vk_key, bool release, unsigned modifiers)
{
	// Apply modifiers passed in (from Rust event system)
	// For mouse keys, don't apply modifiers (compatibility with DOS version)
	if (vk_key != VK_LBUTTON && vk_key != VK_MBUTTON && vk_key != VK_RBUTTON)
    {
		vk_key |= modifiers;
	}
	if (release)
        vk_key |= WWKEY_RLS_BIT;

	return Put(vk_key);
}

// Simple scancode to ASCII lookup for common keys
static int scancode_to_ascii(int scancode)
{
    // Remove modifier bits
    scancode &= 0xFF;

    // Letter keys (scancodes 4-29 = A-Z)
    if (scancode >= 4 && scancode <= 29) {
        return 'a' + (scancode - 4);
    }

    // Number keys (scancodes 30-39 = 1-9, 0)
    if (scancode >= 30 && scancode <= 38) {
        return '1' + (scancode - 30);
    }
    if (scancode == 39) {
        return '0';
    }

    // Special keys
    switch (scancode) {
        case 40: return '\r';  // Return
        case 41: return 27;    // Escape
        case 42: return '\b';  // Backspace
        case 43: return '\t';  // Tab
        case 44: return ' ';   // Space
        case 45: return '-';   // Minus
        case 46: return '=';   // Equals
        case 47: return '[';   // Left bracket
        case 48: return ']';   // Right bracket
        case 49: return '\\';  // Backslash
        case 51: return ';';   // Semicolon
        case 52: return '\'';  // Apostrophe
        case 53: return '`';   // Grave
        case 54: return ',';   // Comma
        case 55: return '.';   // Period
        case 56: return '/';   // Slash
    }

    return 0;
}

int WWKeyboardClass::To_ASCII(int num)
{
    if(num & WWKEY_RLS_BIT)
        return 0;

    return scancode_to_ascii(num);
}

void WWKeyboardClass::Clear(void)
{
    Head = Tail;
}

int WWKeyboardClass::Down(int key)
{
    // Gadget uses this to poll mouse buttons
    if(Is_Mouse_Key(key))
    {
        int result = 0;
        switch(key)
        {
            case KN_LMOUSE:
                result = rust_get_mouse_button(1);
                break;
            case KN_RMOUSE:
                result = rust_get_mouse_button(2);
                break;
            case VK_MBUTTON:
                result = rust_get_mouse_button(3);
                break;
        }
        return result;
    }

    // Check modifier keys
    if(key == KN_LSHIFT || key == KN_LCTRL || key == KN_LALT)
    {
        unsigned int mods = rust_get_mod_state();
        switch(key)
        {
            case KN_LSHIFT:
                return (mods & WWKEY_SHIFT_BIT) ? 1 : 0;
            case KN_LCTRL:
                return (mods & WWKEY_CTRL_BIT) ? 1 : 0;
            case KN_LALT:
                return (mods & WWKEY_ALT_BIT) ? 1 : 0;
        }
    }

    // For other keys, we don't have real-time polling
    // The game primarily uses the event buffer, not polling
    return 0;
}

bool WWKeyboardClass::Is_Mouse_Key(int key)
{
	key &= 0xFF;
	return key == VK_LBUTTON || key == VK_MBUTTON || key == VK_RBUTTON;
}

int WWKeyboardClass::Buff_Get(void)
{
	while (!Check()) {}								    // wait for key in buffer
	int temp = Buffer[Head];						    // get key out of the buffer
	int newhead = Head;									// save off head for manipulation
	if (Is_Mouse_Key(temp))
    {								// if key is a mouse then
		MouseQX	= Buffer[(Head + 1) & 255];			//		get the x and y pos
		MouseQY	= Buffer[(Head + 2) & 255];			//		from the buffer
		newhead += 3;		  									//		adjust head forward
	}
    else
    {
		newhead += 1;		  									//		adjust head forward
	}

	newhead	&= 255;
	Head		 = newhead;
	return temp ;
}
