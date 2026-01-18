//! Main event loop using winit
//!
//! Runs the winit event loop, translates events to game format,
//! and calls C++ game logic each frame.
//!
//! Threading model (Phase 1.4):
//! - Main thread: runs winit event loop, processes input events
//! - Game thread: runs game logic (game_frame_tick)
//! - Communication: thread-safe event queue

use crate::ffi::input;
use crate::platform::events::{keycode_to_scancode, mouse_button_to_vk, ModifierState};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use winit::event::{ElementState, Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget};
use winit::keyboard::PhysicalKey;
use winit::window::Window;

/// Shutdown timeout in seconds
/// With the VQA callback fix, normal shutdown completes in <200ms.
/// This timeout is a safety net for unexpected blocking scenarios.
const SHUTDOWN_TIMEOUT_SECS: u64 = 3;

/// Global flag to track if game thread has exited
static GAME_THREAD_EXITED: AtomicBool = AtomicBool::new(false);

use crate::platform::graphics::{self, GpuRenderer, GAME_ASPECT, GAME_HEIGHT, GAME_WIDTH};

/// Input event types for the game thread
#[derive(Debug, Clone)]
enum GameInputEvent {
    KeyEvent { scancode: u32, modifiers: u32, pressed: bool },
    MouseButton { button: u32, x: i32, y: i32, pressed: bool },
    MouseMotion { x: i32, y: i32 },
    FocusChange { focused: bool },
    Quit,
}

/// Global event sender for the game thread to receive events
static EVENT_SENDER: OnceLock<Mutex<Sender<GameInputEvent>>> = OnceLock::new();

/// Global receiver - accessible from C++ via rust_poll_input_events
static EVENT_RECEIVER: OnceLock<Mutex<Receiver<GameInputEvent>>> = OnceLock::new();

/// Global modifier state - accessible from C++ via rust_get_mod_state
static CURRENT_MODIFIERS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Update the global modifier state
fn update_global_modifiers(modifiers: &ModifierState) {
    CURRENT_MODIFIERS.store(modifiers.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// FFI: Get current modifier state (returns WWKEY bits)
#[no_mangle]
pub extern "C" fn rust_get_mod_state() -> u32 {
    CURRENT_MODIFIERS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Send an event to the game thread
fn send_event(event: GameInputEvent) {
    if let Some(sender) = EVENT_SENDER.get() {
        if let Ok(sender) = sender.lock() {
            let _ = sender.send(event);
        }
    }
}

/// Called from C++ (Platform_Event_Loop) to process pending input events
/// This allows the game to receive events while in its internal loops
#[no_mangle]
pub extern "C" fn rust_poll_input_events() {
    if let Some(receiver) = EVENT_RECEIVER.get() {
        if let Ok(receiver) = receiver.lock() {
            // Process all pending events
            while let Ok(event) = receiver.try_recv() {
                match event {
                    GameInputEvent::KeyEvent { scancode, modifiers, pressed } => {
                        unsafe {
                            input::game_key_event(scancode, modifiers, if pressed { 1 } else { 0 });
                        }
                    }
                    GameInputEvent::MouseButton { button, x, y, pressed } => {
                        unsafe {
                            input::game_mouse_button(button, x, y, if pressed { 1 } else { 0 });
                        }
                    }
                    GameInputEvent::MouseMotion { x, y } => {
                        unsafe {
                            input::game_mouse_motion(x, y);
                        }
                    }
                    GameInputEvent::FocusChange { focused } => {
                        unsafe {
                            input::game_set_focus(if focused { 1 } else { 0 });
                        }
                    }
                    GameInputEvent::Quit => {
                        unsafe {
                            input::game_request_quit();
                        }
                    }
                }
            }
        }
    }
}

/// Simplified game thread - just runs game_frame_tick in a loop
/// Events are polled via Platform_Event_Loop() -> rust_poll_input_events()
fn game_thread_main_simple() {
    log::info!("Game thread started (events via Platform_Event_Loop callback)");

    loop {
        // Run one frame of game logic
        // The game's internal loops call Platform_Event_Loop() which calls rust_poll_input_events()
        let quit = unsafe { input::game_frame_tick() };
        if quit != 0 {
            log::info!("SHUTDOWN: Game thread received quit signal from C++");
            break;
        }

        // Small sleep to prevent busy-waiting
        thread::sleep(Duration::from_millis(1));
    }

    // Signal that game thread has exited
    log::info!("SHUTDOWN: Game thread exiting, setting exit flag");
    GAME_THREAD_EXITED.store(true, Ordering::SeqCst);
}

/// Run the main event loop with wgpu rendering
///
/// This takes ownership of the EventLoop and runs until the game exits.
/// Game logic runs on a separate thread, while the main thread handles events and GPU rendering.
pub fn run_event_loop(event_loop: EventLoop<()>, window: Arc<Window>) -> ! {
    // Initialize wgpu renderer
    let mut renderer = pollster::block_on(GpuRenderer::new(Arc::clone(&window)))
        .expect("Failed to create GPU renderer");

    log::info!("wgpu renderer initialized");

    // Create event channel
    let (sender, receiver) = mpsc::channel::<GameInputEvent>();

    // Store sender and receiver globally
    EVENT_SENDER.set(Mutex::new(sender)).expect("Failed to set event sender");
    EVENT_RECEIVER.set(Mutex::new(receiver)).expect("Failed to set event receiver");

    // Spawn game thread with larger stack size (8MB instead of default 2MB)
    // The C++ game code uses significant stack space during initialization
    // Note: We don't join this handle - we track exit via GAME_THREAD_EXITED flag
    let _game_handle = thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            game_thread_main_simple();
        })
        .expect("Failed to spawn game thread");

    let mut modifiers = ModifierState::default();
    let mut mouse_x: i32 = 0;
    let mut mouse_y: i32 = 0;
    // Track window size for coordinate scaling
    let mut window_width: u32 = GAME_WIDTH;
    let mut window_height: u32 = GAME_HEIGHT;
    let mut should_quit = false;

    // Shutdown tracking
    let mut shutdown_start_time: Option<Instant> = None;

    event_loop
        .run(move |event, elwt| {
            // Poll mode for smooth rendering - check for frames frequently
            elwt.set_control_flow(ControlFlow::Poll);

            match event {
                Event::WindowEvent { event, .. } => {
                    handle_window_event(
                        event,
                        &mut modifiers,
                        &mut mouse_x,
                        &mut mouse_y,
                        &mut window_width,
                        &mut window_height,
                        &mut should_quit,
                        elwt,
                        Some(&mut renderer),
                    );
                }

                Event::AboutToWait => {
                    // Check if game thread exited on its own (e.g., user selected "Exit" from menu)
                    // This is different from window close - the game decided to quit internally
                    if !should_quit && GAME_THREAD_EXITED.load(Ordering::SeqCst) {
                        log::info!("SHUTDOWN: Game thread exited (menu exit), initiating shutdown");
                        should_quit = true;
                        // Signal graphics to stop (prevents crashes during static destruction)
                        graphics::signal_shutdown();
                    }

                    // Handle shutdown sequence
                    if should_quit {
                        // Initialize shutdown timer on first check
                        if shutdown_start_time.is_none() {
                            log::info!("SHUTDOWN: Starting graceful shutdown sequence");
                            // Signal graphics subsystem to stop accepting frame submissions
                            // This prevents crashes when process::exit destroys static objects
                            graphics::signal_shutdown();
                            shutdown_start_time = Some(Instant::now());
                        }

                        let elapsed = shutdown_start_time.unwrap().elapsed();

                        // Check if game thread has exited
                        if GAME_THREAD_EXITED.load(Ordering::SeqCst) {
                            log::info!(
                                "SHUTDOWN: Game thread exited gracefully after {:.2}s",
                                elapsed.as_secs_f32()
                            );
                            log::info!("SHUTDOWN: Calling game_shutdown() for final cleanup");
                            unsafe {
                                input::game_shutdown();
                            }
                            log::info!("SHUTDOWN: Exiting event loop");
                            elwt.exit();
                            return;
                        }

                        // Check timeout
                        if elapsed >= Duration::from_secs(SHUTDOWN_TIMEOUT_SECS) {
                            log::warn!(
                                "SHUTDOWN: Timeout after {}s - forcing exit (game thread may be hung)",
                                SHUTDOWN_TIMEOUT_SECS
                            );
                            elwt.exit();
                            return;
                        }

                        // Log progress every 3 seconds
                        let secs = elapsed.as_secs();
                        if secs > 0 && secs % 3 == 0 && elapsed.subsec_millis() < 50 {
                            log::info!(
                                "SHUTDOWN: Waiting for game thread... {}s elapsed",
                                secs
                            );
                        }

                        // Small sleep during shutdown to prevent busy-waiting
                        thread::sleep(Duration::from_millis(10));
                    } else {
                        // Normal operation: check if game thread submitted a new frame
                        if graphics::check_frame_ready() {
                            renderer.render();
                        }
                    }
                }

                _ => {}
            }
        })
        .expect("Event loop error");

    // This code is reached after elwt.exit() is called
    log::info!("SHUTDOWN: Event loop finished, process exiting");
    std::process::exit(0);
}

/// Scale window coordinates to game coordinates (640x400), accounting for letterboxing.
/// Clicks in black bars are clamped to the nearest game edge.
fn scale_coords(x: i32, y: i32, window_width: u32, window_height: u32) -> (i32, i32) {
    // Convert to normalized UV (0.0 to 1.0)
    let uv_x = x as f32 / window_width.max(1) as f32;
    let uv_y = y as f32 / window_height.max(1) as f32;

    // Calculate viewport uniforms (same logic as graphics.rs ViewportUniforms::calculate)
    let win_aspect = window_width as f32 / window_height.max(1) as f32;
    let (scale_x, scale_y, offset_x, offset_y) = if win_aspect > GAME_ASPECT {
        // Pillarbox (black bars on sides)
        let scale_x = GAME_ASPECT / win_aspect;
        let offset_x = (1.0 - scale_x) / 2.0;
        (scale_x, 1.0, offset_x, 0.0)
    } else {
        // Letterbox (black bars top/bottom)
        let scale_y = win_aspect / GAME_ASPECT;
        let offset_y = (1.0 - scale_y) / 2.0;
        (1.0, scale_y, 0.0, offset_y)
    };

    // Transform UV from screen space to game space (inverse of shader transformation)
    let game_u = (uv_x - offset_x) / scale_x;
    let game_v = (uv_y - offset_y) / scale_y;

    // Clamp to 0.0-1.0 range (handles clicks in black bars by clamping to nearest edge)
    let clamped_u = game_u.clamp(0.0, 1.0);
    let clamped_v = game_v.clamp(0.0, 1.0);

    // Convert to game coordinates
    let game_x = (clamped_u * GAME_WIDTH as f32) as i32;
    let game_y = (clamped_v * GAME_HEIGHT as f32) as i32;

    // Final clamp to game bounds (handles floating point edge cases at max)
    (
        game_x.min(GAME_WIDTH as i32 - 1),
        game_y.min(GAME_HEIGHT as i32 - 1),
    )
}

fn handle_window_event(
    event: WindowEvent,
    modifiers: &mut ModifierState,
    mouse_x: &mut i32,
    mouse_y: &mut i32,
    window_width: &mut u32,
    window_height: &mut u32,
    should_quit: &mut bool,
    _elwt: &EventLoopWindowTarget<()>,
    renderer: Option<&mut GpuRenderer>,
) {
    match event {
        WindowEvent::CloseRequested => {
            log::info!("SHUTDOWN: Window close requested - initiating graceful shutdown");
            send_event(GameInputEvent::Quit);
            *should_quit = true;
            // Don't call elwt.exit() here - let AboutToWait handle graceful shutdown
        }

        WindowEvent::Focused(focused) => {
            log::debug!("Window focus: {}", focused);
            send_event(GameInputEvent::FocusChange { focused });
        }

        WindowEvent::ModifiersChanged(mods) => {
            modifiers.update(&mods);
            update_global_modifiers(modifiers);
        }

        WindowEvent::Resized(size) => {
            *window_width = size.width;
            *window_height = size.height;
            log::info!("Window resized to {}x{}", size.width, size.height);
            // Notify wgpu renderer of resize
            if let Some(r) = renderer {
                r.resize(size);
            }
        }

        WindowEvent::KeyboardInput { event, .. } => {
            // Only handle physical key events, not synthetic repeats
            if let PhysicalKey::Code(keycode) = event.physical_key {
                if let Some(scancode) = keycode_to_scancode(keycode) {
                    let pressed = event.state == ElementState::Pressed;
                    log::trace!(
                        "Key event: {:?} scancode={} mods={:#x} pressed={}",
                        keycode,
                        scancode,
                        modifiers.to_bits(),
                        pressed
                    );

                    send_event(GameInputEvent::KeyEvent {
                        scancode,
                        modifiers: modifiers.to_bits(),
                        pressed,
                    });
                }
            }
        }

        WindowEvent::CursorMoved { position, .. } => {
            // Scale from window coordinates to game coordinates
            // Clicks in black bars are clamped to the nearest game edge
            let (scaled_x, scaled_y) = scale_coords(
                position.x as i32,
                position.y as i32,
                *window_width,
                *window_height,
            );
            *mouse_x = scaled_x;
            *mouse_y = scaled_y;
            send_event(GameInputEvent::MouseMotion { x: scaled_x, y: scaled_y });
        }

        WindowEvent::MouseInput { state, button, .. } => {
            if let Some(btn) = mouse_button_to_vk(button) {
                let pressed = state == ElementState::Pressed;

                log::info!(
                    "Mouse button: {:?} btn={} pos=({},{}) pressed={}",
                    button,
                    btn,
                    mouse_x,
                    mouse_y,
                    pressed
                );

                send_event(GameInputEvent::MouseButton {
                    button: btn,
                    x: *mouse_x,
                    y: *mouse_y,
                    pressed,
                });
            }
        }

        _ => {}
    }
}
