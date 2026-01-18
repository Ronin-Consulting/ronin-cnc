//! FFI bindings for Rust audio system
//!
//! Provides C-callable functions for the audio subsystem.

use crate::platform::audio::{AudHeader, AudioSystem, AUDIO_SPEC, VQA_CALLBACK, MAX_SFX};
use std::ffi::c_char;
use std::sync::OnceLock;

/// Global audio system instance
/// Initialized once at startup, never cleared (audio persists until program exit)
static AUDIO_SYSTEM: OnceLock<AudioSystem> = OnceLock::new();

/// Get reference to the global audio system
fn get_audio() -> Option<&'static AudioSystem> {
    AUDIO_SYSTEM.get()
}

// C wrappers for file I/O functions (defined in platform library audio.cpp)
// These have extern "C" linkage to avoid C++ name mangling
extern "C" {
    fn C_Open_File(filename: *const c_char, mode: i32) -> i32;
    fn C_Read_File(handle: i32, buffer: *mut u8, size: i32) -> i32;
    fn C_Close_File(handle: i32);
}

const READ: i32 = 1; // File open mode

/// Initialize the Rust audio system
///
/// # Arguments
/// * `sample_rate` - Desired sample rate (typically 22050)
/// * `stereo` - 1 for stereo, 0 for mono
///
/// # Returns
/// 1 on success, 0 on failure
#[no_mangle]
pub extern "C" fn rust_audio_init(sample_rate: i32, stereo: i32) -> i32 {
    log::info!(
        "rust_audio_init: rate={}, stereo={}",
        sample_rate,
        stereo != 0
    );

    // Check if already initialized
    if AUDIO_SYSTEM.get().is_some() {
        log::info!("Audio system already initialized");
        return 1;
    }

    // Initialize the audio system (once only)
    match AudioSystem::new(sample_rate as u32, stereo != 0) {
        Ok(system) => {
            if AUDIO_SYSTEM.set(system).is_err() {
                log::warn!("Audio system was initialized by another thread");
            }
            1
        }
        Err(e) => {
            log::error!("Failed to initialize audio: {}", e);
            0
        }
    }
}

/// Shutdown the Rust audio system
///
/// Note: The audio system persists until program exit. This function
/// stops all playing sounds but doesn't destroy the audio device.
#[no_mangle]
pub extern "C" fn rust_audio_shutdown() {
    log::info!("rust_audio_shutdown");
    // Stop all playing sounds (the system itself persists until program exit)
    if let Some(audio) = get_audio() {
        audio.pause();
    }
}

/// Get a free sample handle with the given priority
///
/// # Arguments
/// * `priority` - Priority level (0-255)
///
/// # Returns
/// Channel handle (0 to MAX_SFX-1) or -1 if no channel available
#[no_mangle]
pub extern "C" fn rust_get_free_sample_handle(priority: i32) -> i32 {
    let Some(audio) = get_audio() else {
        return -1;
    };

    audio.get_free_handle(priority).map(|h| h as i32).unwrap_or(-1)
}

/// Play a sample on the specified handle
///
/// # Arguments
/// * `sample` - Pointer to sample data (AUDHeaderType followed by compressed data)
/// * `priority` - Priority level
/// * `volume` - Volume (0-255)
/// * `panloc` - Pan location (ignored, mono output)
/// * `handle` - Channel handle from get_free_sample_handle
///
/// # Returns
/// Handle on success, -1 on failure
#[no_mangle]
pub extern "C" fn rust_play_sample_handle(
    sample: *const u8,
    priority: i32,
    volume: i32,
    _panloc: i16,
    handle: i32,
) -> i32 {
    if sample.is_null() || handle < 0 || handle >= MAX_SFX as i32 {
        log::debug!("rust_play_sample_handle: invalid args");
        return -1;
    }

    let Some(audio) = get_audio() else {
        log::warn!("rust_play_sample_handle: audio not initialized");
        return -1;
    };

    // First, stop any existing playback on this handle
    audio.stop_sample(handle as usize);

    // Read the header to get the total size
    let header: AudHeader = unsafe { std::ptr::read_unaligned(sample as *const AudHeader) };
    let total_size = std::mem::size_of::<AudHeader>() + header.get_size() as usize;

    log::debug!(
        "Playing sample: handle={} rate={} size={} comp={} vol={}",
        handle, header.get_rate(), header.get_size(), header.compression, volume
    );

    // Create a slice from the sample data
    let sample_data = unsafe { std::slice::from_raw_parts(sample, total_size) };

    if audio.play_sample(
        handle as usize,
        sample as usize,
        sample_data,
        priority,
        volume,
    ) {
        handle
    } else {
        log::warn!("rust_play_sample_handle: play_sample failed");
        -1
    }
}

/// Play a sample (allocates a handle automatically)
///
/// # Arguments
/// * `sample` - Pointer to sample data
/// * `priority` - Priority level
/// * `volume` - Volume (0-255)
/// * `panloc` - Pan location (ignored)
///
/// # Returns
/// Handle on success, -1 on failure
#[no_mangle]
pub extern "C" fn rust_play_sample(
    sample: *const u8,
    priority: i32,
    volume: i32,
    panloc: i16,
) -> i32 {
    log::debug!("rust_play_sample called: sample={:?}, priority={}, volume={}", sample, priority, volume);
    let handle = rust_get_free_sample_handle(priority);
    if handle < 0 {
        log::warn!("rust_play_sample: no free handle");
        return -1;
    }
    rust_play_sample_handle(sample, priority, volume, panloc, handle)
}

/// Stop playback on a channel
///
/// # Arguments
/// * `handle` - Channel handle
#[no_mangle]
pub extern "C" fn rust_stop_sample(handle: i32) {
    if handle < 0 || handle >= MAX_SFX as i32 {
        return;
    }

    if let Some(audio) = get_audio() {
        audio.stop_sample(handle as usize);
    }
}

/// Check if a channel is playing
///
/// # Arguments
/// * `handle` - Channel handle
///
/// # Returns
/// 1 if playing, 0 if not
#[no_mangle]
pub extern "C" fn rust_sample_status(handle: i32) -> i32 {
    if handle < 0 || handle >= MAX_SFX as i32 {
        return 0;
    }

    let Some(audio) = get_audio() else {
        return 0;
    };

    if audio.sample_status(handle as usize) {
        1
    } else {
        0
    }
}

/// Check if a specific sample is playing on any channel
///
/// # Arguments
/// * `sample` - Pointer to sample data
///
/// # Returns
/// 1 if playing, 0 if not
#[no_mangle]
pub extern "C" fn rust_is_sample_playing(sample: *const u8) -> i32 {
    if sample.is_null() {
        return 0;
    }

    let Some(audio) = get_audio() else {
        return 0;
    };

    if audio.is_sample_playing(sample as usize) {
        1
    } else {
        0
    }
}

/// Stop all channels playing a specific sample
///
/// # Arguments
/// * `sample` - Pointer to sample data
#[no_mangle]
pub extern "C" fn rust_stop_sample_playing(sample: *const u8) {
    if sample.is_null() {
        return;
    }

    if let Some(audio) = get_audio() {
        audio.stop_sample_playing(sample as usize);
    }
}

/// Stream audio from a file (used for music/score)
///
/// # Arguments
/// * `filename` - Path to AUD file
/// * `volume` - Volume (0-255)
/// * `real_time_start` - Whether to start immediately (ignored)
///
/// # Returns
/// Handle on success, -1 on failure
#[no_mangle]
pub extern "C" fn rust_file_stream_sample_vol(
    filename: *const c_char,
    volume: i32,
    _real_time_start: i32,
) -> i32 {
    let fname = if filename.is_null() {
        log::warn!("rust_file_stream_sample_vol: null filename");
        return -1;
    } else {
        unsafe { std::ffi::CStr::from_ptr(filename).to_string_lossy() }
    };
    log::info!("rust_file_stream_sample_vol: filename={}, volume={}", fname, volume);

    let Some(audio) = get_audio() else {
        return -1;
    };

    let handle = match audio.get_free_handle(0xFF) {
        Some(h) => h,
        None => return -1,
    };

    // Open the file using C++ file I/O
    let file_handle = unsafe { C_Open_File(filename, READ) };
    if file_handle < 0 {
        return -1;
    }

    // Read the header
    let mut header = AudHeader {
        rate: 0,
        size: 0,
        uncomp_size: 0,
        flags: 0,
        compression: 0,
    };
    let header_size = std::mem::size_of::<AudHeader>() as i32;
    let bytes_read =
        unsafe { C_Read_File(file_handle, &mut header as *mut _ as *mut u8, header_size) };

    if bytes_read != header_size {
        unsafe { C_Close_File(file_handle) };
        return -1;
    }

    // Validate format (must be SOS/ADPCM, 16-bit, mono)
    if header.compression != 99 || header.channels() != 1 || !header.is_16bit() {
        let rate = header.get_rate();
        log::warn!(
            "Invalid music format: rate={}, comp={}, channels={}, bits={}",
            rate,
            header.compression,
            header.channels(),
            header.bits()
        );
        unsafe { C_Close_File(file_handle) };
        return -1;
    }

    // Setup the file stream
    audio.setup_file_stream(handle, &header, volume, file_handle);

    handle as i32
}

/// Sound callback - called once per game frame to pump streaming audio
#[no_mangle]
pub extern "C" fn rust_sound_callback() {
    let Some(audio) = get_audio() else {
        return;
    };

    // For each channel that's a file stream and needs more data
    for handle in 0..MAX_SFX {
        // Check if this channel needs data (limit buffered amount)
        let max_buffered = 44100; // ~1 second at 22050 Hz stereo
        if !audio.needs_stream_data(handle, max_buffered) {
            continue;
        }

        // Get the file handle
        let file_handle = {
            let mixer = audio.mixer.lock();
            let fh = mixer.channels[handle].file_handle;
            if fh < 0 || !mixer.channels[handle].playing {
                continue;
            }
            fh
        };

        // Read a block from the file
        let mut block_header = [0u8; 8];
        let bytes_read = unsafe { C_Read_File(file_handle, block_header.as_mut_ptr(), 8) };

        if bytes_read != 8 {
            // End of file
            audio.finish_file_stream(handle);
            unsafe { C_Close_File(file_handle) };
            continue;
        }

        let in_size = u16::from_le_bytes([block_header[0], block_header[1]]) as usize;
        let out_size = u16::from_le_bytes([block_header[2], block_header[3]]) as usize;
        // magic at [4..8]

        // Read the block data
        let mut block_data = vec![0u8; in_size];
        let bytes_read = unsafe { C_Read_File(file_handle, block_data.as_mut_ptr(), in_size as i32) };

        if bytes_read != in_size as i32 {
            // Unexpected end of file
            audio.finish_file_stream(handle);
            unsafe { C_Close_File(file_handle) };
            continue;
        }

        // Add the data to the stream
        audio.add_stream_data(handle, &block_data, in_size, out_size);
    }

    // Check for channels that have finished
    {
        let mixer = audio.mixer.lock();
        for handle in 0..MAX_SFX {
            let chan = &mixer.channels[handle];
            if chan.file_handle != -1 && !chan.playing {
                // Channel stopped (e.g., due to fade)
                let fh = chan.file_handle;
                drop(mixer);
                unsafe { C_Close_File(fh) };
                audio.finish_file_stream(handle);
                break; // Re-acquire lock for next iteration
            }
        }
    }
}

/// Set the score/music volume
///
/// # Arguments
/// * `volume` - Volume (0-255)
///
/// # Returns
/// Previous volume
#[no_mangle]
pub extern "C" fn rust_set_score_vol(volume: i32) -> i32 {
    let Some(audio) = get_audio() else {
        return 255;
    };

    audio.set_score_volume(volume)
}

/// Start fading a sample to silence
///
/// # Arguments
/// * `handle` - Channel handle
/// * `ticks` - Number of game ticks to fade over
#[no_mangle]
pub extern "C" fn rust_fade_sample(handle: i32, ticks: i32) {
    if handle < 0 || handle >= MAX_SFX as i32 {
        return;
    }

    if let Some(audio) = get_audio() {
        audio.fade_sample(handle as usize, ticks);
    }
}

/// Get the audio device handle (for compatibility checking)
///
/// # Returns
/// >= 0 if audio is available for VQA, -1 if not
#[no_mangle]
pub extern "C" fn rust_get_digi_handle() -> i32 {
    // Return 1 if audio is initialized and available for VQA
    // VQA checks for >= 0 to enable audio
    if get_audio().is_some() {
        1
    } else {
        -1
    }
}

/// Start/unpause the primary sound buffer
///
/// # Arguments
/// * `forced` - Whether to force start (ignored)
///
/// # Returns
/// 1 on success
#[no_mangle]
pub extern "C" fn rust_start_primary_sound_buffer(_forced: i32) -> i32 {
    if let Some(audio) = get_audio() {
        audio.resume();
    }
    1
}

/// Stop/pause the primary sound buffer
#[no_mangle]
pub extern "C" fn rust_stop_primary_sound_buffer() {
    if let Some(audio) = get_audio() {
        audio.pause();
    }
}

/// Get pointer to the VQA audio callback function pointer
///
/// VQA writes its callback function here: *ptr = VQA_Audio_Callback
/// Then the Rust audio callback reads it and calls VQA's handler.
///
/// # Returns
/// Pointer to where VQA should store its callback function pointer
#[no_mangle]
pub extern "C" fn rust_get_audio_callback_ptr() -> *mut *const std::ffi::c_void {
    if get_audio().is_none() {
        return std::ptr::null_mut();
    }

    // Return a pointer to the VQA_CALLBACK atomic pointer
    // VQA will write: *ptr = VQA_Audio_Callback
    // We use AtomicPtr so the audio thread can safely read it
    VQA_CALLBACK.as_ptr() as *mut *const std::ffi::c_void
}

/// Get the audio spec (sample rate, channels, etc.)
///
/// Returns a pointer to an SDL_AudioSpec-compatible structure that VQA
/// uses to configure its audio stream converter.
///
/// # Returns
/// Pointer to AudioSpec structure, or null if audio not initialized
#[no_mangle]
pub extern "C" fn rust_get_audio_spec() -> *mut std::ffi::c_void {
    if get_audio().is_none() {
        return std::ptr::null_mut();
    }

    // Return a pointer to the global AudioSpec data
    // We use parking_lot Mutex's data_ptr() method which gives us a raw pointer
    // Safety: AudioSpec is only modified during init, read-only after
    AUDIO_SPEC.data_ptr() as *mut std::ffi::c_void
}

/// Get the audio device ID (for VQA compatibility)
///
/// VQA uses this to lock/unlock the audio device. Since we use cpal,
/// we return a dummy ID that indicates audio is available.
///
/// # Returns
/// Non-zero if audio is available, 0 if not
#[no_mangle]
pub extern "C" fn rust_get_audio_device() -> u32 {
    // Return 1 if audio is initialized
    // VQA uses this for SDL_LockAudioDevice/SDL_UnlockAudioDevice
    // Since cpal doesn't need explicit locking, any non-zero value works
    if get_audio().is_some() {
        1
    } else {
        0
    }
}
