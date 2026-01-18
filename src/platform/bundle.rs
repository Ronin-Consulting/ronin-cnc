//! macOS Application Bundle path resolution
//!
//! This module provides functions to locate game resources and user data
//! both when running as a macOS .app bundle and during development.
//!
//! Bundle structure:
//! ```
//! Ronin Red Alert.app/
//! ├── Contents/
//! │   ├── Info.plist
//! │   ├── MacOS/
//! │   │   └── ra              <- executable
//! │   └── Resources/
//! │       └── gamedata/
//! │           └── ra/         <- game data (.MIX files)
//! ```

use std::ffi::CString;
use std::os::raw::c_char;
use std::path::PathBuf;

/// Get the path to bundled resources (game data)
///
/// In a macOS bundle: `App.app/Contents/Resources/gamedata/ra`
/// In development: current working directory
pub fn get_resource_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Ok(exe) = std::env::current_exe() {
            // exe is at: App.app/Contents/MacOS/ra
            // resources at: App.app/Contents/Resources/gamedata/ra
            if let Some(contents) = exe.parent().and_then(|p| p.parent()) {
                let resources = contents.join("Resources/gamedata/ra");
                if resources.exists() {
                    log::info!("Using bundled resources at: {:?}", resources);
                    return resources;
                }
            }
        }
    }

    // Fallback to current directory (for development)
    log::info!("Using current directory for resources (development mode)");
    PathBuf::from(".")
}

/// Get user data path for saves and config
///
/// On macOS: `~/Library/Application Support/RoninRedAlert`
/// Fallback: current directory
pub fn get_user_data_path() -> PathBuf {
    dirs::data_dir()
        .map(|p| p.join("RoninRedAlert"))
        .unwrap_or_else(|| {
            log::warn!("Could not determine user data directory, using current directory");
            PathBuf::from(".")
        })
}

/// FFI function for C++ to get the resource path
///
/// Writes the resource path to the provided buffer.
///
/// # Arguments
/// * `buffer` - Pointer to a char buffer to write the path into
/// * `buffer_len` - Size of the buffer
///
/// # Returns
/// * Length of the path string (excluding null terminator) on success
/// * -1 if the buffer is too small or an error occurred
#[no_mangle]
pub extern "C" fn rust_get_resource_path(buffer: *mut c_char, buffer_len: usize) -> i32 {
    if buffer.is_null() || buffer_len == 0 {
        return -1;
    }

    let path = get_resource_path();
    let path_str = path.to_string_lossy();
    let c_str = match CString::new(path_str.as_ref()) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let bytes = c_str.as_bytes_with_nul();
    if bytes.len() > buffer_len {
        return -1;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer as *mut u8, bytes.len());
    }
    bytes.len() as i32 - 1 // Return length without null terminator
}

/// FFI function for C++ to get the user data path
///
/// Writes the user data path to the provided buffer and creates the directory if needed.
///
/// # Arguments
/// * `buffer` - Pointer to a char buffer to write the path into
/// * `buffer_len` - Size of the buffer
///
/// # Returns
/// * Length of the path string (excluding null terminator) on success
/// * -1 if the buffer is too small or an error occurred
#[no_mangle]
pub extern "C" fn rust_get_user_data_path(buffer: *mut c_char, buffer_len: usize) -> i32 {
    if buffer.is_null() || buffer_len == 0 {
        return -1;
    }

    let path = get_user_data_path();

    // Create the directory if it doesn't exist
    if let Err(e) = std::fs::create_dir_all(&path) {
        log::warn!("Failed to create user data directory {:?}: {}", path, e);
    }

    let path_str = path.to_string_lossy();
    let c_str = match CString::new(path_str.as_ref()) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let bytes = c_str.as_bytes_with_nul();
    if bytes.len() > buffer_len {
        return -1;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer as *mut u8, bytes.len());
    }
    bytes.len() as i32 - 1
}

/// Initialize the resource path by setting the current working directory
///
/// This should be called early in main() to ensure C++ code can find game files.
/// Returns true if the working directory was changed, false if staying in current directory.
pub fn init_resource_path() -> bool {
    let resource_path = get_resource_path();

    // Only change directory if we found a valid bundle resources path
    if resource_path != PathBuf::from(".") && resource_path.exists() {
        match std::env::set_current_dir(&resource_path) {
            Ok(_) => {
                log::info!("Changed working directory to: {:?}", resource_path);
                return true;
            }
            Err(e) => {
                log::error!("Failed to change to resource directory {:?}: {}", resource_path, e);
            }
        }
    }

    // Log current directory for debugging
    if let Ok(cwd) = std::env::current_dir() {
        log::info!("Working directory: {:?}", cwd);
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_resource_path_returns_valid_path() {
        let path = get_resource_path();
        // In test environment, should return current directory
        assert!(!path.to_string_lossy().is_empty());
    }

    #[test]
    fn test_get_user_data_path_returns_valid_path() {
        let path = get_user_data_path();
        assert!(!path.to_string_lossy().is_empty());
        // Should contain "RoninRedAlert" in the path
        assert!(path.to_string_lossy().contains("RoninRedAlert"));
    }

    #[test]
    fn test_ffi_get_resource_path() {
        let mut buffer = [0i8; 1024];
        let len = rust_get_resource_path(buffer.as_mut_ptr(), buffer.len());
        assert!(len > 0);
    }

    #[test]
    fn test_ffi_get_user_data_path() {
        let mut buffer = [0i8; 1024];
        let len = rust_get_user_data_path(buffer.as_mut_ptr(), buffer.len());
        assert!(len > 0);
    }

    #[test]
    fn test_ffi_buffer_too_small() {
        let mut buffer = [0i8; 1]; // Too small
        let len = rust_get_resource_path(buffer.as_mut_ptr(), buffer.len());
        assert_eq!(len, -1);
    }

    #[test]
    fn test_ffi_null_buffer() {
        let len = rust_get_resource_path(std::ptr::null_mut(), 1024);
        assert_eq!(len, -1);
    }
}
