#include "gbuffer.h"
#include <cstring>
#include <cstdlib>

// Rust function to submit frame for GPU rendering
extern "C" void rust_submit_frame(const uint8_t* pixels, const uint8_t* palette, int width, int height);

// Forward declaration - platform compatibility layer
void Platform_Event_Loop();

// Simple palette surface structure for 8-bit indexed graphics
// Stores 8-bit indexed pixel data and a 256-color RGB palette
struct PaletteSurfaceData {
    uint8_t *pixels;           // 8-bit indexed pixel buffer
    int width;
    int height;
    int pitch;                 // bytes per row (usually == width for 8-bit)

    // Palette: 256 colors, 3 bytes each (R, G, B) stored as 8-bit values
    uint8_t palette[256 * 3];
    int num_colors;

    PaletteSurfaceData() : pixels(nullptr), width(0), height(0), pitch(0), num_colors(256) {
        memset(palette, 0, sizeof(palette));
    }

    ~PaletteSurfaceData() {
        if (pixels) {
            free(pixels);
            pixels = nullptr;
        }
    }

    bool create(int w, int h) {
        width = w;
        height = h;
        pitch = w;  // 8-bit, so pitch == width
        pixels = (uint8_t *)calloc(w * h, 1);
        return pixels != nullptr;
    }
};

bool GraphicBufferClass::Lock(void)
{
    if(!PaletteSurface)
        return true;

    if(!LockCount)
    {
        auto surf = (PaletteSurfaceData *)PaletteSurface;
        Offset = surf->pixels;
    }

    LockCount++;
    return true;
}

bool GraphicBufferClass::Unlock(void)
{
    if(!PaletteSurface || !LockCount)
        return true;

    LockCount--;

    if(!LockCount)
    {
        Offset = NULL;
        Update_Window_Surface(false);
    }

    return true;
}

void GraphicBufferClass::Update_Window_Surface(bool end_frame)
{
    // Submit frame to Rust/wgpu for GPU rendering
    if(!end_frame)
    {
        // For non-end frames, mark that we need a redraw
        // The Rust event loop handles timing via vsync
        RedrawTimer = 1;  // Just use as a dirty flag
        return;
    }

    RedrawTimer = 0;

    auto surf = (PaletteSurfaceData *)PaletteSurface;
    if (!surf || !surf->pixels)
        return;

    // Extract palette data (convert from 8-bit to 6-bit for Rust)
    uint8_t palette_data[768];
    for(int i = 0; i < 256; i++)
    {
        // Convert 8-bit values to 6-bit (Rust will convert back to 8-bit)
        palette_data[i * 3 + 0] = surf->palette[i * 3 + 0] >> 2;
        palette_data[i * 3 + 1] = surf->palette[i * 3 + 1] >> 2;
        palette_data[i * 3 + 2] = surf->palette[i * 3 + 2] >> 2;
    }

    // Submit frame to Rust
    rust_submit_frame(surf->pixels, palette_data, Width, Height);

    // Update event loop (for input polling)
    Platform_Event_Loop();
}

void GraphicBufferClass::Update_Palette(uint8_t *palette)
{
    auto surf = (PaletteSurfaceData *)PaletteSurface;
    if (!surf)
        return;

    bool changed = false;

    for(int i = 0; i < 256; i++)
    {
        // Convert from 6-bit to 8-bit
        int new_r = palette[i * 3 + 0] << 2 | palette[i * 3 + 0] >> 4;
        int new_g = palette[i * 3 + 1] << 2 | palette[i * 3 + 1] >> 4;
        int new_b = palette[i * 3 + 2] << 2 | palette[i * 3 + 2] >> 4;

        changed = changed ||
                  surf->palette[i * 3 + 0] != new_r ||
                  surf->palette[i * 3 + 1] != new_g ||
                  surf->palette[i * 3 + 2] != new_b;

        surf->palette[i * 3 + 0] = new_r;
        surf->palette[i * 3 + 1] = new_g;
        surf->palette[i * 3 + 2] = new_b;
    }

    if(!changed)
        return;

    Update_Window_Surface(false);
}

const void *GraphicBufferClass::Get_Palette() const
{
    auto surf = (PaletteSurfaceData *)PaletteSurface;
    if (!surf)
        return nullptr;
    return surf->palette;
}

void GraphicBufferClass::Init_Display_Surface()
{
    // WindowTexture is no longer used (wgpu handles rendering)
    WindowTexture = nullptr;

    // Create our simple palette surface
    auto surf = new PaletteSurfaceData();
    if (surf->create(Width, Height)) {
        PaletteSurface = surf;
    } else {
        delete surf;
        PaletteSurface = nullptr;
    }
}
