//! Red Alert entry point
//!
//! Rust owns the event loop and drives game frames via winit.
//! GPU rendering via wgpu/Metal, audio via cpal/CoreAudio.
//!
//! macOS application bundle support:
//! - When running as a .app bundle, resource paths are resolved from Contents/Resources
//! - Working directory is set to the bundled game data location

use ronin_cnc::ffi::input;
use ronin_cnc::platform::bundle::init_resource_path;
use ronin_cnc::platform::event_loop::run_event_loop;
use ronin_cnc::platform::window::create_game_window;
use std::ffi::c_void;

extern "C" {
    fn platform_init_with_window(native_handle: *mut c_void, width: i32, height: i32);
}

fn main() {
    // Initialize logging
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init();

    // Set working directory to resource path (handles both bundle and dev)
    // This must happen before C++ code tries to load game files
    init_resource_path();

    log::info!("Ronin Red Alert - Starting from Rust");

    // Convert args for C++
    let (argc, argv, _args) = ronin_cnc::ffi::game::args_to_c();

    // Create window and get event loop
    let window_result = match create_game_window("Ronin Red Alert", 640, 400) {
        Ok(r) => r,
        Err(e) => {
            log::error!("Failed to create window: {}", e);
            std::process::exit(1);
        }
    };

    log::info!("Window created, initializing platform and game...");

    // Initialize platform layer with our window handle
    unsafe {
        platform_init_with_window(window_result.native_handle, 640, 400);
    }

    // Initialize the game
    let init_result = unsafe { input::game_init(argc, argv.as_ptr()) };
    if init_result != 0 {
        log::error!("Game initialization failed with code {}", init_result);
        std::process::exit(init_result);
    }

    log::info!("Game initialized, starting event loop...");

    // Run the event loop - this takes ownership and never returns normally
    // Pass the Arc<Window> for wgpu surface creation
    run_event_loop(window_result.event_loop, window_result.window);
}
