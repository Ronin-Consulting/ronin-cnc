//! Window management using winit
//!
//! Creates a native platform window for the game.
//! This gives us proper Dock integration, native window controls, and Mission Control support.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::{c_char, c_void, CStr};
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock};
use winit::dpi::LogicalSize;
use winit::event_loop::EventLoop;
use winit::window::{Window, WindowBuilder};

/// Global window instance (created once, lives for game duration)
/// Uses Arc for shared ownership with wgpu surface
static WINDOW: OnceLock<Mutex<Option<Arc<Window>>>> = OnceLock::new();

fn window_storage() -> &'static Mutex<Option<Arc<Window>>> {
    WINDOW.get_or_init(|| Mutex::new(None))
}

/// Result of creating a game window
pub struct GameWindowResult {
    /// Arc to the window (needed for wgpu surface creation)
    pub window: Arc<Window>,
    /// Native window handle for C++ platform layer
    pub native_handle: *mut c_void,
    /// Event loop for running the game (Phase 1.4+)
    pub event_loop: EventLoop<()>,
}

/// Create a game window and return both the native handle and event loop
///
/// This is the Rust-native entry point for Phase 1.4+ where Rust owns the event loop.
/// The EventLoop is returned to the caller instead of being dropped.
/// Returns an Arc<Window> for shared ownership (required by wgpu surface).
pub fn create_game_window(title: &str, width: u32, height: u32) -> Result<GameWindowResult, String> {
    log::info!("Creating winit window: '{}' {}x{}", title, width, height);

    // Create event loop
    let event_loop = EventLoop::new().map_err(|e| format!("Failed to create event loop: {}", e))?;

    // Create window
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(width, height))
        .with_resizable(true)
        .build(&event_loop)
        .map_err(|e| format!("Failed to create window: {}", e))?;

    // Wrap in Arc for shared ownership (required by wgpu surface)
    let window = Arc::new(window);

    // Extract native handle for C++ platform layer
    let native_handle = extract_native_handle(&window);
    if native_handle.is_null() {
        return Err("Failed to extract native window handle".to_string());
    }

    // Store window globally (keep it alive for the game's lifetime)
    let mut guard = window_storage()
        .lock()
        .map_err(|e| format!("Failed to lock window storage: {}", e))?;

    if guard.is_some() {
        log::warn!("Window already exists, replacing");
    }

    *guard = Some(Arc::clone(&window));

    log::info!("Window created successfully, native handle: {:p}", native_handle);

    Ok(GameWindowResult {
        window,
        native_handle,
        event_loop,
    })
}

/// Create a window for Phase 1.3 mode (Rust-friendly wrapper)
///
/// Creates a window and returns the native handle. The EventLoop is dropped
/// since C++ owns the main loop in this mode.
///
/// For Phase 1.4+ where Rust owns the event loop, use `create_game_window()` instead.
pub fn create_window(title: &str, width: u32, height: u32) -> Result<*mut c_void, String> {
    use std::ffi::CString;

    let c_title = CString::new(title).map_err(|e| format!("Invalid title: {}", e))?;
    let handle = rust_create_window(c_title.as_ptr(), width as i32, height as i32);

    if handle.is_null() {
        Err("Failed to create window".to_string())
    } else {
        Ok(handle)
    }
}

/// Create a window and return its native handle (FFI version)
///
/// This is the C++ FFI entry point used when C++ owns the main loop (Phase 1.3 mode).
/// The EventLoop is dropped after window creation since C++ handles events.
/// For Rust-owned event loop (Phase 1.4+), use `create_game_window()` instead.
///
/// Returns null pointer on failure.
#[no_mangle]
pub extern "C" fn rust_create_window(
    title: *const c_char,
    width: i32,
    height: i32,
) -> *mut c_void {
    // Catch panics at FFI boundary - never unwind into C++
    let result = std::panic::catch_unwind(|| create_window_impl(title, width, height));

    match result {
        Ok(handle) => handle,
        Err(e) => {
            log::error!("rust_create_window panicked: {:?}", e);
            ptr::null_mut()
        }
    }
}

fn create_window_impl(title: *const c_char, width: i32, height: i32) -> *mut c_void {
    // Check if window already exists (e.g., created by Rust entry point)
    // If so, return the existing handle instead of creating a new window
    if let Ok(guard) = window_storage().lock() {
        if let Some(ref window) = *guard {
            let handle = extract_native_handle(window.as_ref());
            if !handle.is_null() {
                log::info!("Window already exists, returning existing handle: {:p}", handle);
                return handle;
            }
        }
    }

    // Validate parameters
    if title.is_null() {
        log::error!("rust_create_window: title is null");
        return ptr::null_mut();
    }

    if width <= 0 || height <= 0 {
        log::error!(
            "rust_create_window: invalid dimensions {}x{}",
            width,
            height
        );
        return ptr::null_mut();
    }

    // Convert C string to Rust
    let title_str = unsafe {
        match CStr::from_ptr(title).to_str() {
            Ok(s) => s,
            Err(e) => {
                log::error!("rust_create_window: invalid UTF-8 in title: {}", e);
                return ptr::null_mut();
            }
        }
    };

    log::info!(
        "Creating winit window: '{}' {}x{}",
        title_str,
        width,
        height
    );

    // Create event loop (required to create window, but we'll drop it after)
    // C++ will handle events in Phase 1.3 mode - Phase 1.4 uses winit event loop
    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            log::error!("Failed to create event loop: {}", e);
            return ptr::null_mut();
        }
    };

    // Create window
    let window = match WindowBuilder::new()
        .with_title(title_str)
        .with_inner_size(LogicalSize::new(width as u32, height as u32))
        .with_resizable(true)
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            log::error!("Failed to create window: {}", e);
            return ptr::null_mut();
        }
    };

    // Extract native handle for C++ platform layer before storing (we need it before the move)
    let handle = extract_native_handle(&window);
    if handle.is_null() {
        log::error!("Failed to extract native window handle");
        return ptr::null_mut();
    }

    // Store window globally (keep it alive for the game's lifetime)
    let mut guard = match window_storage().lock() {
        Ok(g) => g,
        Err(e) => {
            log::error!("Failed to lock window storage: {}", e);
            return ptr::null_mut();
        }
    };

    if guard.is_some() {
        log::warn!("Window already exists, replacing");
    }

    *guard = Some(Arc::new(window));

    // Event loop is dropped here - C++ handles events in Phase 1.3 mode
    // This is intentional for Phase 1.3; Phase 1.4 will keep the event loop
    log::info!("Window created successfully, native handle: {:p}", handle);
    handle
}

/// Extract the native window handle for C++ platform layer
fn extract_native_handle(window: &Window) -> *mut c_void {
    let handle = match window.window_handle() {
        Ok(h) => h,
        Err(e) => {
            log::error!("Failed to get window handle: {}", e);
            return ptr::null_mut();
        }
    };

    match handle.as_raw() {
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(h) => {
            // Platform layer expects NSView on macOS
            let ns_view = h.ns_view.as_ptr() as *mut c_void;
            log::debug!("Extracted NSView handle: {:p}", ns_view);
            ns_view
        }

        #[cfg(target_os = "windows")]
        RawWindowHandle::Win32(h) => h.hwnd.get() as *mut c_void,

        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(h) => h.window as *mut c_void,

        _ => {
            log::error!("Unsupported window handle type for this platform");
            ptr::null_mut()
        }
    }
}

/// Destroy the window
///
/// Returns 0 on success, -1 on failure.
#[no_mangle]
pub extern "C" fn rust_destroy_window() -> i32 {
    let result = std::panic::catch_unwind(|| {
        let mut guard = match window_storage().lock() {
            Ok(g) => g,
            Err(e) => {
                log::error!("Failed to lock window storage: {}", e);
                return -1;
            }
        };

        if guard.is_none() {
            log::warn!("rust_destroy_window called but no window exists");
            return 0; // Not an error, just nothing to do
        }

        *guard = None;
        log::info!("Window destroyed");
        0
    });

    match result {
        Ok(code) => code,
        Err(e) => {
            log::error!("rust_destroy_window panicked: {:?}", e);
            -1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_null_title_returns_null() {
        let handle = rust_create_window(ptr::null(), 640, 400);
        assert!(handle.is_null());
    }

    #[test]
    fn test_invalid_dimensions_returns_null() {
        let title = std::ffi::CString::new("Test").unwrap();
        let handle = rust_create_window(title.as_ptr(), 0, 400);
        assert!(handle.is_null());

        let handle = rust_create_window(title.as_ptr(), 640, -1);
        assert!(handle.is_null());
    }
}
