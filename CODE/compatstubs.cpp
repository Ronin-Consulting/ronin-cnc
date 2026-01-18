// Platform compatibility stubs - bridges C++ game code to Rust platform layer
// Replaces both sdlstub.cpp and BRIDGE/window.cpp

#include <stdio.h>
#include <ctype.h>
#include <stdlib.h>
#include <string.h>

#include "function.h"
#include "ww_win.h"
#include "net_select.h"
#include "gbuffer.h"

#ifdef __EMSCRIPTEN__
#include <emscripten/emscripten.h>
#endif

// Forward declarations for focus handling
void Focus_Loss(void);
void Focus_Restore(void);
void VQA_ResumeAudio(void);

// Rust FFI - event handling
extern "C" void rust_poll_input_events(void);

// Rust FFI - window creation
extern "C" {
    void* rust_create_window(const char* title, int width, int height);
    int rust_destroy_window();
    void game_request_quit(void);
}

// Window state variables
unsigned int WinX;
unsigned int WinY;
unsigned int Window;

// Legacy compatibility - no longer used with pure Rust platform
void *PlatformRenderer = nullptr;
unsigned int ForceRenderEventID = 0;

// Window focus state - managed by Rust event loop
extern bool GameInFocus;

//------------------------------------------------------------------------------
// Debug utilities
//------------------------------------------------------------------------------

void WWDebugString(char const *string)
{
    (void)string;
}

//------------------------------------------------------------------------------
// Platform window functions (called from game code)
//------------------------------------------------------------------------------

int Change_Window(int windnum)
{
    printf("%s\n", __func__);
    return 0;
}

void Platform_Create_Window(const char *title, int width, int height)
{
    // Create window via Rust/winit
    void* native_handle = rust_create_window(title, width, height);

    if (native_handle != nullptr) {
        // Store handle for compatibility (MainWindow is void* in ww_win.h)
        MainWindow = native_handle;
        printf("Created Rust/winit window (native platform)\n");
        // Rust window starts with focus
        GameInFocus = true;
    } else {
        fprintf(stderr, "Failed to create Rust window\n");
        MainWindow = nullptr;
    }
}

void Platform_Event_Loop()
{
#ifdef __EMSCRIPTEN__
    // sometimes we loop waiting for input
    // which isn't going to happen if the browser never gets control
    emscripten_sleep(0);
#endif

    // Handle network events (replaces WSAAsyncSelect from Windows)
    Socket_Select();

    // Poll events from the Rust/winit event loop
    // This processes any pending events and queues them to the Keyboard buffer
    rust_poll_input_events();
}

void Platform_Send_Quit()
{
    // Request quit via Rust
    game_request_quit();
}

/**
 * Initialize platform with an existing native window handle from Rust
 *
 * This is called when Rust owns the event loop.
 * The window was created by Rust/winit before this call.
 */
extern "C" void platform_init_with_window(void *native_handle, int width, int height)
{
    (void)width;
    (void)height;

    // Store the native handle
    MainWindow = native_handle;

    if (MainWindow == nullptr) {
        fprintf(stderr, "platform_init_with_window: null handle\n");
        return;
    }

    printf("Platform initialized with Rust window handle\n");

    // Focus is managed by Rust, set initial state
    GameInFocus = true;
}

//------------------------------------------------------------------------------
// Focus handling
//------------------------------------------------------------------------------

void Check_For_Focus_Loss(void)
{
    if (!GameInFocus)
    {
        Platform_Event_Loop();
        if (GameInFocus)
            VQA_ResumeAudio();
    }
}

//------------------------------------------------------------------------------
// Error handling
//------------------------------------------------------------------------------

void Memory_Error_Handler(void)
{
    VisiblePage.Clear();
    CCPalette.Set();
    while (Get_Mouse_State()) { Show_Mouse(); };
    WWMessageBox().Process(TEXT_MEMORY_ERROR, TEXT_ABORT);

    ReadyToQuit = 1;

    do
    {
        Keyboard->Check();
    } while (ReadyToQuit == 1);

    exit(0);
}

//------------------------------------------------------------------------------
// Window name based on language
//------------------------------------------------------------------------------

#if (ENGLISH)
#define WINDOW_NAME "Red Alert"
#endif

#if (FRENCH)
#define WINDOW_NAME "Alerte Rouge"
#endif

#if (GERMAN)
#define WINDOW_NAME "Alarmstufe Rot"
#endif

void Create_Main_Window(HANDLE instance, int command_show, int width, int height)
{
    (void)instance;
    (void)command_show;

    Platform_Create_Window(WINDOW_NAME, width, height);

    Misc_Focus_Loss_Function = &Focus_Loss;
    Misc_Focus_Restore_Function = &Focus_Restore;
}

//------------------------------------------------------------------------------
// POSIX string utilities (from port library)
// These are not available on all platforms, so we provide our own implementations
//------------------------------------------------------------------------------

void _splitpath(const char *path, char *drive, char *dir, char *fname, char *ext)
{
    // whoops no drive letters
    if(drive)
        drive[0] = 0;

    const char *fwd = strrchr(path, '/');
    const char *back = strrchr(path, '\\');
    const char *last_slash = fwd > back ? fwd : back;
    const char *dot = strrchr(last_slash ? last_slash : path, '.');

    if(dir)
    {
        if(!last_slash)
            dir[0] = 0;
        else
        {
            strncpy(dir, path, last_slash - path + 1);
            dir[last_slash - path + 1] = 0;
        }
    }

    if(fname)
    {
        const char *start = last_slash ? last_slash + 1 : path;
        const char *end = dot ? dot : path + strlen(path);
        strncpy(fname, start, end - start);
        fname[end - start] = 0;
    }

    if(ext)
    {
        if(!dot)
            ext[0] = 0;
        else
            strcpy(ext, dot);
    }
}

void _makepath(char *path, const char *drive, const char *dir, const char *fname, const char *ext)
{
    (void)drive; // unused on POSIX

    const char *pre_sep = "";
    const char *post_sep = "";
    const char *dot = "";

    if(!dir)
        dir = "";
    else if(strlen(dir))
    {
        if(dir[0] != '/' && dir[0] != '\\')
            pre_sep = "/";
        char dir_end = dir[strlen(dir) - 1];
        if(dir_end != '/' && dir_end != '\\')
            post_sep = "/";
    }

    if(!fname)
        fname = "";

    if(!ext)
        ext = "";
    else if(strlen(ext) && ext[0] != '.')
        dot = ".";

    sprintf(path, "%s%s%s%s%s%s", pre_sep, dir, post_sep, fname, dot, ext);
}

int stricmp(const char *string1, const char *string2)
{
    while(*string1 && tolower(*string1) == tolower(*string2))
    {
        string1++;
        string2++;
    }
    return (unsigned char)tolower(*string1) - (unsigned char)tolower(*string2);
}

int strnicmp(const char *string1, const char *string2, size_t count)
{
    while(count-- && *string1 && tolower(*string1) == tolower(*string2))
    {
        string1++;
        string2++;
    }

    count++;

    if(count == 0)
        return 0;

    return (unsigned char)tolower(*string1) - (unsigned char)tolower(*string2);
}

int memicmp(const void *buffer1, const void *buffer2, size_t count)
{
    const char *cbuffer1 = (const char *)buffer1;
    const char *cbuffer2 = (const char *)buffer2;
    while(count-- && tolower(*cbuffer1) == tolower(*cbuffer2))
    {
        cbuffer1++;
        cbuffer2++;
    }

    count++;

    if(count == 0)
        return 0;

    return (unsigned char)tolower(*cbuffer1) - (unsigned char)tolower(*cbuffer2);
}

char *strupr(char *str)
{
    for(char *p = str; *p; p++)
        *p = toupper(*p);

    return str;
}

char *strlwr(char *str)
{
    for(char *p = str; *p; p++)
        *p = tolower(*p);

    return str;
}

char *strrev(char *str)
{
    int len = strlen(str);
    if(len < 2)
        return str;

    char *start = str;
    char *end = str + len - 1;

    while(end > start)
    {
        char tmp = *start;
        *start = *end;
        *end = tmp;
        start++;
        end--;
    }

    return str;
}
