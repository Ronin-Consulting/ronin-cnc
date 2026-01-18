//! Ronin C&C - Rust platform layer for Command & Conquer games

pub mod ffi;
pub mod platform;

/// Initialize the Rust platform layer
/// Called from C++ before game starts
#[no_mangle]
pub extern "C" fn rust_platform_init() {
    // Logger may already be initialized by the binary entry point
    let _ = env_logger::try_init();
    log::info!("Rust platform initialized");
}

/// Shutdown the Rust platform layer
/// Called from C++ when game exits
#[no_mangle]
pub extern "C" fn rust_platform_shutdown() {
    log::info!("Rust platform shutdown");
}
