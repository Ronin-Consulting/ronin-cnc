/**
 * Mouse handling - Platform layer
 *
 * Simplified mouse class that tracks mouse position and cursor state.
 * Custom cursor shapes are not currently supported (uses system cursor).
 * This is a minimal implementation to get the game running with Rust.
 *
 * Future enhancement: Add Rust FFI to set cursor images via winit.
 */

#include <cstring>
#include <cstdint>
#include <cstdlib>
#include <cstdio>

#include "mouse.h"
#include "iff.h"
#include "shape.h"

extern void *MainWindow;

static WWMouseClass *_Mouse = NULL;

WWMouseClass::WWMouseClass(GraphicViewPortClass *scr, int mouse_max_width, int mouse_max_height)
    : MaxWidth(mouse_max_width), MaxHeight(mouse_max_height), State(0)
{
    (void)scr;  // Unused in this implementation

    Set_Cursor_Clip();
    _Mouse = this;

    // Allocate cursor buffer for potential future software cursor support
    MouseCursor = new uint8_t[MaxWidth * MaxHeight];
    memset(MouseCursor, 0, MaxWidth * MaxHeight);
}

WWMouseClass::~WWMouseClass()
{
    Clear_Cursor_Clip();

    delete[] MouseCursor;
    MouseCursor = nullptr;
}

/**
 * Set the mouse cursor shape
 *
 * In this minimal implementation, we just store the cursor data but
 * don't actually change the system cursor. The system default cursor is used.
 * Future enhancement: Add Rust FFI to set cursor via winit.
 */
void *WWMouseClass::Set_Cursor(int xhotspot, int yhotspot, void *cursor)
{
    if (!cursor || PrevCursor == cursor)
        return cursor;

    auto cursor_shape = (Shape_Type *)cursor;

    if (cursor_shape->Width > MaxWidth || cursor_shape->OriginalHeight > MaxHeight)
        return PrevCursor;

    // Only handle standard type 0 shapes
    if (cursor_shape->ShapeType != 0)
    {
        printf("Set_Cursor: unsupported type %i\n", cursor_shape->ShapeType);
        return PrevCursor;
    }

    // Decompress cursor shape data
    auto decompressed_data = new uint8_t[cursor_shape->DataLength];
    LCW_Uncompress((uint8_t *)cursor + 10, decompressed_data, cursor_shape->DataLength);

    // Decode the shape into MouseCursor buffer
    auto inptr = decompressed_data;
    int remaining = cursor_shape->Width * cursor_shape->OriginalHeight;
    auto outptr = MouseCursor;

    while (remaining > 0)
    {
        uint8_t pixel = *inptr++;
        if (pixel)
        {
            *outptr++ = pixel;
            remaining--;
        }
        else
        {
            // Run of zeros
            int count = *inptr++;
            remaining -= count;
            while (count-- > 0)
            {
                *outptr++ = 0;
            }
        }
    }

    delete[] decompressed_data;

    // Store cursor info for potential future use
    auto old_cursor = PrevCursor;
    PrevCursor = (char *)cursor;
    MouseXHot = xhotspot;
    MouseYHot = yhotspot;
    CursorWidth = cursor_shape->Width;
    CursorHeight = cursor_shape->OriginalHeight;

    // Note: Not actually setting system cursor - using default cursor
    // Future: Add rust_set_cursor_image() FFI to winit

    return old_cursor;
}

void WWMouseClass::Hide_Mouse(void)
{
    State++;
    // Note: Not hiding system cursor - would need Rust FFI
}

void WWMouseClass::Show_Mouse(void)
{
    if (!State)
        return;

    if (--State == 0)
    {
        if (PaletteDirty)
            Update_Palette();
        // Note: Not showing system cursor - would need Rust FFI
    }
}

void WWMouseClass::Conditional_Hide_Mouse(int x1, int y1, int x2, int y2)
{
    (void)x1; (void)y1; (void)x2; (void)y2;
    // Used for software cursor to avoid flicker during screen updates
    // Not needed when using hardware/system cursor
}

void WWMouseClass::Conditional_Show_Mouse(void)
{
    // Counterpart to Conditional_Hide_Mouse
}

int WWMouseClass::Get_Mouse_State(void)
{
    return State;
}

int WWMouseClass::Get_Mouse_X(void)
{
    return LastX;
}

int WWMouseClass::Get_Mouse_Y(void)
{
    return LastY;
}

void WWMouseClass::Draw_Mouse(GraphicViewPortClass *scr)
{
    (void)scr;
    // Software cursor drawing - not implemented
    // Using system cursor instead
}

void WWMouseClass::Erase_Mouse(GraphicViewPortClass *scr, bool forced)
{
    (void)scr; (void)forced;
    // Software cursor erasing - not implemented
    // Using system cursor instead
}

void WWMouseClass::Set_Cursor_Clip(void)
{
    // Cursor clipping/confining not implemented
    // Would need Rust FFI to winit's set_cursor_grab
}

void WWMouseClass::Clear_Cursor_Clip(void)
{
    // Cursor clip release not implemented
}

void WWMouseClass::Update_Palette()
{
    // Palette update for cursor - not needed for system cursor
    PaletteDirty = false;
}

void WWMouseClass::Update_Pos(int x, int y)
{
    LastX = x;
    LastY = y;
}

// Global function wrappers

void Hide_Mouse(void)
{
    if (_Mouse)
        _Mouse->Hide_Mouse();
}

void Show_Mouse(void)
{
    if (_Mouse)
        _Mouse->Show_Mouse();
}

void Conditional_Hide_Mouse(int x1, int y1, int x2, int y2)
{
    if (_Mouse)
        _Mouse->Conditional_Hide_Mouse(x1, y1, x2, y2);
}

void Conditional_Show_Mouse(void)
{
    if (_Mouse)
        _Mouse->Conditional_Show_Mouse();
}

int Get_Mouse_State(void)
{
    if (_Mouse)
        return _Mouse->Get_Mouse_State();
    return 0;
}

void *Set_Mouse_Cursor(int hotx, int hoty, void *cursor)
{
    if (_Mouse)
        return _Mouse->Set_Cursor(hotx, hoty, cursor);
    return 0;
}

int Get_Mouse_X(void)
{
    if (_Mouse)
        return _Mouse->Get_Mouse_X();
    return 0;
}

int Get_Mouse_Y(void)
{
    if (_Mouse)
        return _Mouse->Get_Mouse_Y();
    return 0;
}

void Update_Mouse_Palette()
{
    if (_Mouse)
        _Mouse->Update_Palette();
}

void Update_Mouse_Pos(int x, int y)
{
    if (_Mouse)
        _Mouse->Update_Pos(x, y);
}
