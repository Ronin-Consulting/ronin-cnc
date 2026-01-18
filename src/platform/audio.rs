//! Rust audio system using cpal
//!
//! Native audio via cpal (CoreAudio on macOS).
//! Provides 4 SFX channels + 1 music channel with mixing.
//! Also supports VQA cutscene audio via callback mechanism.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Arc;

/// VQA audio callback type - matches C signature: void (*)(uint8_t*, int)
pub type VqaAudioCallback = Option<unsafe extern "C" fn(*mut u8, i32)>;

/// AudioSpec structure for VQA (C-compatible layout)
/// Used for audio format negotiation with VQA video library
#[repr(C)]
pub struct AudioSpec {
    pub freq: i32,           // Sample rate (e.g., 48000)
    pub format: u16,         // Audio format (0x8010 = S16, 0x8120 = F32)
    pub channels: u8,        // Number of channels (1 = mono, 2 = stereo)
    pub silence: u8,         // Silence value (0 for signed formats)
    pub samples: u16,        // Buffer size in sample frames
    pub padding: u16,        // Alignment padding
    pub size: u32,           // Buffer size in bytes
    pub callback: *const (), // Unused (we use pull-style audio)
    pub userdata: *const (), // Unused
}

impl Default for AudioSpec {
    fn default() -> Self {
        Self {
            freq: 0,
            format: 0,
            channels: 0,
            silence: 0,
            samples: 0,
            padding: 0,
            size: 0,
            callback: std::ptr::null(),
            userdata: std::ptr::null(),
        }
    }
}

// Safety: AudioSpec contains only POD data and null pointers
unsafe impl Send for AudioSpec {}
unsafe impl Sync for AudioSpec {}

/// Global AudioSpec for VQA compatibility
/// Must be accessible from FFI functions
pub static AUDIO_SPEC: Mutex<AudioSpec> = Mutex::new(AudioSpec {
    freq: 0,
    format: 0,
    channels: 0,
    silence: 0,
    samples: 0,
    padding: 0,
    size: 0,
    callback: std::ptr::null(),
    userdata: std::ptr::null(),
});

/// Global VQA callback function pointer
/// VQA writes its callback here via Get_Audio_Callback_Ptr()
/// Then the audio thread reads it to call VQA's audio handler
pub static VQA_CALLBACK: AtomicPtr<unsafe extern "C" fn(*mut u8, i32)> =
    AtomicPtr::new(std::ptr::null_mut());

/// Maximum number of simultaneous sound effects
pub const MAX_SFX: usize = 8;

/// Default sample rate for game audio
pub const DEFAULT_SAMPLE_RATE: u32 = 22050;

/// Audio compression types (matching C++ SCompressType)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CompressionType {
    None = 0,
    Westwood = 1,
    Sonarc = 33,
    Sos = 99,
}

impl From<u8> for CompressionType {
    fn from(val: u8) -> Self {
        match val {
            0 => CompressionType::None,
            1 => CompressionType::Westwood,
            33 => CompressionType::Sonarc,
            99 => CompressionType::Sos,
            _ => CompressionType::None,
        }
    }
}

/// AUD file header (matching C++ AUDHeaderType)
#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
pub struct AudHeader {
    pub rate: u16,
    pub size: i32,
    pub uncomp_size: i32,
    pub flags: u8,
    pub compression: u8,
}

impl AudHeader {
    pub fn is_stereo(&self) -> bool {
        self.flags & 1 != 0
    }

    pub fn is_16bit(&self) -> bool {
        self.flags & 2 != 0
    }

    pub fn channels(&self) -> u8 {
        if self.is_stereo() { 2 } else { 1 }
    }

    pub fn bits(&self) -> u8 {
        if self.is_16bit() { 16 } else { 8 }
    }

    /// Safely read the rate field (avoiding unaligned access)
    pub fn get_rate(&self) -> u16 {
        unsafe { std::ptr::addr_of!(self.rate).read_unaligned() }
    }

    /// Safely read the size field (avoiding unaligned access)
    pub fn get_size(&self) -> i32 {
        unsafe { std::ptr::addr_of!(self.size).read_unaligned() }
    }

    /// Safely read the uncomp_size field (avoiding unaligned access)
    pub fn get_uncomp_size(&self) -> i32 {
        unsafe { std::ptr::addr_of!(self.uncomp_size).read_unaligned() }
    }
}

/// IMA ADPCM decoding tables
const IMA_ADPCM_INDEX_TABLE: [i8; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

const IMA_ADPCM_STEP_TABLE: [i16; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73,
    80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494,
    544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499,
    2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442,
    11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// Westwood compression decode tables
const WW_2BIT_DECODE: [i8; 4] = [-2, -1, 0, 1];
const WW_4BIT_DECODE: [i8; 16] = [-9, -8, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 8];

/// ADPCM decoder state
#[derive(Debug, Clone, Default)]
pub struct AdpcmState {
    pub step: i8,
    pub predictor: i16,
}

impl AdpcmState {
    /// Decode a block of IMA ADPCM data (low nibble first, then high nibble)
    pub fn decode_adpcm_block(&mut self, input: &[u8], output: &mut Vec<i16>) {
        for &byte in input {
            // Low nibble first
            let nibble = (byte & 0x0F) as usize;
            let step = IMA_ADPCM_STEP_TABLE[self.step as usize] as i32;
            self.step = (self.step + IMA_ADPCM_INDEX_TABLE[nibble]).clamp(0, 88);

            let diff = ((((nibble & 7) * 2 + 1) as i32 * step) >> 3)
                * if nibble & 8 != 0 { -1 } else { 1 };
            self.predictor = (self.predictor as i32 + diff).clamp(-32768, 32767) as i16;
            output.push(self.predictor);

            // High nibble second
            let nibble = ((byte >> 4) & 0x0F) as usize;
            let step = IMA_ADPCM_STEP_TABLE[self.step as usize] as i32;
            self.step = (self.step + IMA_ADPCM_INDEX_TABLE[nibble]).clamp(0, 88);

            let diff = ((((nibble & 7) * 2 + 1) as i32 * step) >> 3)
                * if nibble & 8 != 0 { -1 } else { 1 };
            self.predictor = (self.predictor as i32 + diff).clamp(-32768, 32767) as i16;
            output.push(self.predictor);
        }
    }
}

/// Decode Westwood compression format
pub fn decode_westwood_block(input: &[u8], output: &mut Vec<u8>) {
    let mut prev_sample: i32 = 0x80;
    let mut ptr = 0;

    while ptr < input.len() {
        let code = input[ptr];
        ptr += 1;
        let data = (code & 0x3F) as i32;
        let code_type = code >> 6;

        if code_type == 2 {
            // Raw sequence
            if data & 0x20 != 0 {
                // 5-bit signed delta
                let v = if data & 0x10 != 0 {
                    (data | 0xE0) as i8 as i32
                } else {
                    (data & 0xF) as i32
                };
                prev_sample += v;
                output.push(prev_sample as u8);
            } else {
                // Raw samples
                let count = data + 1;
                for _ in 0..count {
                    if ptr < input.len() {
                        output.push(input[ptr]);
                        prev_sample = input[ptr] as i32;
                        ptr += 1;
                    }
                }
            }
        } else {
            let count = data + 1;
            if code_type == 1 {
                // 4-bit deltas
                for _ in 0..count {
                    if ptr >= input.len() {
                        break;
                    }
                    let deltacodes = input[ptr];
                    ptr += 1;

                    for i in 0..2 {
                        let nibble = if i == 0 {
                            deltacodes & 0xF
                        } else {
                            deltacodes >> 4
                        } as usize;
                        prev_sample += WW_4BIT_DECODE[nibble] as i32;
                        prev_sample = prev_sample.clamp(0, 255);
                        output.push(prev_sample as u8);
                    }
                }
            } else if code_type == 0 {
                // 2-bit deltas
                for _ in 0..count {
                    if ptr >= input.len() {
                        break;
                    }
                    let deltacodes = input[ptr];
                    ptr += 1;

                    for i in 0..4 {
                        let code_idx = ((deltacodes >> (i * 2)) & 3) as usize;
                        prev_sample += WW_2BIT_DECODE[code_idx] as i32;
                        prev_sample = prev_sample.clamp(0, 255);
                        output.push(prev_sample as u8);
                    }
                }
            } else {
                // Zero deltas - repeat previous sample
                for _ in 0..count {
                    output.push(prev_sample as u8);
                }
            }
        }
    }
}

/// State for a single audio channel
#[derive(Debug)]
pub struct ChannelState {
    /// Whether this channel is currently playing
    pub playing: bool,
    /// Priority level (higher = more important)
    pub priority: i32,
    /// Volume (0-32767 internal scale)
    pub volume: i16,
    /// Raw volume (input local * global vol, 0-65025 range)
    pub raw_volume: i32,
    /// Fade amount per callback
    pub fade: i32,
    /// Pointer to the original sample data (for identification)
    pub sample_ptr: usize,

    /// Decoded audio data (16-bit samples)
    pub decoded_data: Vec<i16>,
    /// Current playback position in decoded_data (integer part)
    pub playback_pos: usize,
    /// Fractional playback position for sub-sample accuracy in resampling
    pub playback_frac: f32,
    /// Source sample rate
    pub sample_rate: u32,
    /// Number of source channels
    pub channels: u8,

    /// Compression state for streaming
    pub adpcm_state: AdpcmState,
    /// Compression type
    pub compression: CompressionType,
    /// Remaining compressed data to decode
    pub compressed_data: Vec<u8>,
    /// Current offset in compressed data
    pub compressed_offset: usize,

    /// File handle for streaming (-1 if not streaming from file)
    pub file_handle: i32,
    /// Total uncompressed samples expected
    pub total_samples: u32,
    /// Samples decoded so far
    pub samples_decoded: u32,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            playing: false,
            priority: 0,
            volume: 32767,
            raw_volume: 0,
            fade: 0,
            sample_ptr: 0,
            decoded_data: Vec::new(),
            playback_pos: 0,
            playback_frac: 0.0,
            sample_rate: DEFAULT_SAMPLE_RATE,
            channels: 1,
            adpcm_state: AdpcmState::default(),
            compression: CompressionType::None,
            compressed_data: Vec::new(),
            compressed_offset: 0,
            file_handle: -1,
            total_samples: 0,
            samples_decoded: 0,
        }
    }
}

impl ChannelState {
    /// Reset channel to default state
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Check if this channel has finished playing
    pub fn is_finished(&self) -> bool {
        if !self.playing {
            return true;
        }
        // Finished if we've played all decoded data and there's no more compressed data
        self.playback_pos >= self.decoded_data.len()
            && self.compressed_offset >= self.compressed_data.len()
            && self.file_handle == -1
    }
}

/// Audio mixer state (shared between main thread and audio callback)
pub struct MixerState {
    /// Sound effect channels
    pub channels: [ChannelState; MAX_SFX],
    /// Score/music volume (0-255)
    pub score_volume: i32,
    /// Output sample rate
    pub output_rate: u32,
    /// Output channels (1 = mono, 2 = stereo)
    pub output_channels: u16,
    /// Audio initialized flag
    pub initialized: bool,
}

impl Default for MixerState {
    fn default() -> Self {
        Self {
            channels: Default::default(),
            score_volume: 255,
            output_rate: DEFAULT_SAMPLE_RATE,
            output_channels: 1,
            initialized: false,
        }
    }
}

/// Calculate internal volume from raw volume (0-65025 range to 0-32767)
fn calculate_volume(raw_vol: i32) -> i16 {
    // Scale from 0-65025 to 0-32767
    ((raw_vol as i64 * 32767) / (255 * 255)) as i16
}

/// Wrapper around the audio stream that is !Send + !Sync
/// We store it in a Box so we can use Option and swap it
struct StreamHolder {
    _stream: Stream,
}

// Safety: The stream is only created and destroyed on the main thread.
// The audio callback accesses only the MixerState through Arc<Mutex<>>.
unsafe impl Send for StreamHolder {}
unsafe impl Sync for StreamHolder {}

/// The main audio system
pub struct AudioSystem {
    /// Shared mixer state
    pub mixer: Arc<Mutex<MixerState>>,
    /// The cpal output stream holder (must be kept alive, not accessed)
    #[allow(dead_code)]
    stream_holder: Mutex<Option<StreamHolder>>,
}

// Safety: AudioSystem is only accessed from the main thread for control operations.
// The audio callback only accesses the MixerState through Arc<Mutex<>>.
unsafe impl Send for AudioSystem {}
unsafe impl Sync for AudioSystem {}

impl AudioSystem {
    /// Initialize the audio system
    pub fn new(_sample_rate: u32, _stereo: bool) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("No output device available")?;

        log::info!("Audio device: {}", device.name().unwrap_or_default());

        // Get the default output config - this is what the device actually supports
        let config = device
            .default_output_config()
            .map_err(|e| format!("Error getting default config: {}", e))?;

        log::info!(
            "Default config: {} Hz, {} channels, {:?}",
            config.sample_rate().0,
            config.channels(),
            config.sample_format()
        );

        let sample_format = config.sample_format();
        let stream_config: StreamConfig = config.into();
        log::info!(
            "Audio config: {} Hz, {} channels, {:?}",
            stream_config.sample_rate.0,
            stream_config.channels,
            sample_format
        );

        let mixer = Arc::new(Mutex::new(MixerState {
            output_rate: stream_config.sample_rate.0,
            output_channels: stream_config.channels,
            initialized: true,
            ..Default::default()
        }));

        // Initialize the global AudioSpec for VQA compatibility
        // SDL_AUDIO_S16 = 0x8010 (signed, 16-bit, little-endian)
        // SDL_AUDIO_F32 = 0x8120 (floating point, 32-bit, little-endian)
        let sdl_format = match sample_format {
            SampleFormat::I16 => 0x8010u16, // SDL_AUDIO_S16LSB
            SampleFormat::F32 => 0x8120u16, // SDL_AUDIO_F32LSB
            _ => 0x8010u16,                 // Default to S16
        };

        // Calculate buffer size (typical callback size is ~1024-4096 samples)
        let buffer_samples: u16 = 2048;
        let bytes_per_sample = match sample_format {
            SampleFormat::I16 => 2,
            SampleFormat::F32 => 4,
            _ => 2,
        };
        let buffer_size = buffer_samples as u32 * stream_config.channels as u32 * bytes_per_sample;

        {
            let mut spec = AUDIO_SPEC.lock();
            spec.freq = stream_config.sample_rate.0 as i32;
            spec.format = sdl_format;
            spec.channels = stream_config.channels as u8;
            spec.silence = 0;
            spec.samples = buffer_samples;
            spec.padding = 0;
            spec.size = buffer_size;
            spec.callback = std::ptr::null();
            spec.userdata = std::ptr::null();
        }

        log::info!(
            "AudioSpec initialized: freq={}, format=0x{:04x}, channels={}, samples={}",
            stream_config.sample_rate.0,
            sdl_format,
            stream_config.channels,
            buffer_samples
        );

        let mixer_clone = Arc::clone(&mixer);
        let num_channels = stream_config.channels as usize;

        // Build stream based on sample format
        let stream = match sample_format {
            SampleFormat::I16 => device
                .build_output_stream(
                    &stream_config,
                    move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        audio_callback_i16(data, &mixer_clone, num_channels);
                    },
                    |err| log::error!("Audio stream error: {}", err),
                    None,
                )
                .map_err(|e| format!("Failed to build i16 stream: {}", e))?,
            SampleFormat::F32 => {
                let mixer_clone = Arc::clone(&mixer);
                device
                    .build_output_stream(
                        &stream_config,
                        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                            audio_callback_f32(data, &mixer_clone, num_channels);
                        },
                        |err| log::error!("Audio stream error: {}", err),
                        None,
                    )
                    .map_err(|e| format!("Failed to build f32 stream: {}", e))?
            }
            _ => return Err(format!("Unsupported sample format: {:?}", sample_format)),
        };

        stream
            .play()
            .map_err(|e| format!("Failed to play stream: {}", e))?;

        log::info!("Audio system initialized");

        Ok(Self {
            mixer,
            stream_holder: Mutex::new(Some(StreamHolder { _stream: stream })),
        })
    }

    /// Get a free channel handle based on priority
    pub fn get_free_handle(&self, priority: i32) -> Option<usize> {
        let mixer = self.mixer.lock();

        // First, look for a channel that's not playing
        for (i, chan) in mixer.channels.iter().enumerate().rev() {
            if !chan.playing {
                return Some(i);
            }
        }

        // No free channel, look for lower priority
        for (i, chan) in mixer.channels.iter().enumerate() {
            if chan.priority < priority {
                return Some(i);
            }
        }

        None
    }

    /// Play a sample on the given channel
    pub fn play_sample(
        &self,
        handle: usize,
        sample_ptr: usize,
        sample_data: &[u8],
        priority: i32,
        volume: i32,
    ) -> bool {
        if handle >= MAX_SFX || sample_data.len() < std::mem::size_of::<AudHeader>() {
            return false;
        }

        // Parse header
        let header: AudHeader = unsafe { std::ptr::read_unaligned(sample_data.as_ptr() as *const _) };
        let compression = CompressionType::from(header.compression);

        // Validate compression
        let valid = match compression {
            CompressionType::Sos => header.is_16bit(),
            CompressionType::Westwood => !header.is_16bit(),
            _ => false,
        };

        if !valid || header.channels() != 1 {
            let rate = header.get_rate();
            log::warn!(
                "Invalid sample format: rate={}, comp={:?}, bits={}, channels={}",
                rate,
                compression,
                header.bits(),
                header.channels()
            );
            return false;
        }

        let mut mixer = self.mixer.lock();
        let chan = &mut mixer.channels[handle];

        // Stop any existing playback
        chan.reset();

        // Copy compressed data (skip header)
        let data_start = std::mem::size_of::<AudHeader>();
        chan.compressed_data = sample_data[data_start..].to_vec();
        chan.compressed_offset = 0;

        // Set up channel state
        chan.sample_ptr = sample_ptr;
        chan.playing = true;
        chan.priority = priority;
        chan.raw_volume = volume * 255;
        chan.volume = calculate_volume(chan.raw_volume);
        chan.fade = 0;
        chan.sample_rate = header.get_rate() as u32;
        chan.channels = header.channels();
        chan.compression = compression;
        chan.adpcm_state = AdpcmState::default();
        chan.total_samples =
            header.get_uncomp_size() as u32 / header.channels() as u32 / (header.bits() as u32 / 8);
        chan.samples_decoded = 0;
        chan.file_handle = -1;

        // Pre-decode enough data to fill several audio callbacks
        decode_more_samples(chan, 16384);

        true
    }

    /// Stop playback on a channel
    pub fn stop_sample(&self, handle: usize) {
        if handle >= MAX_SFX {
            return;
        }
        let mut mixer = self.mixer.lock();
        mixer.channels[handle].playing = false;
        mixer.channels[handle].file_handle = -1;
    }

    /// Check if a channel is playing
    pub fn sample_status(&self, handle: usize) -> bool {
        if handle >= MAX_SFX {
            return false;
        }
        let mixer = self.mixer.lock();
        mixer.channels[handle].playing
    }

    /// Check if a sample (by pointer) is playing
    pub fn is_sample_playing(&self, sample_ptr: usize) -> bool {
        let mixer = self.mixer.lock();
        mixer
            .channels
            .iter()
            .any(|c| c.sample_ptr == sample_ptr && c.playing)
    }

    /// Stop all channels playing a specific sample
    pub fn stop_sample_playing(&self, sample_ptr: usize) {
        let mut mixer = self.mixer.lock();
        for chan in &mut mixer.channels {
            if chan.sample_ptr == sample_ptr {
                chan.playing = false;
            }
        }
    }

    /// Set score/music volume
    pub fn set_score_volume(&self, volume: i32) -> i32 {
        let mut mixer = self.mixer.lock();
        let old = mixer.score_volume;
        mixer.score_volume = volume;

        // Update volume for file streams (music)
        for chan in &mut mixer.channels {
            if chan.playing && chan.file_handle != -1 {
                if volume > 0 && old > 0 {
                    chan.raw_volume = chan.raw_volume / old * volume;
                    chan.volume = calculate_volume(chan.raw_volume);
                } else if volume == 0 {
                    chan.playing = false;
                }
            }
        }

        old
    }

    /// Start fade on a channel
    pub fn fade_sample(&self, handle: usize, ticks: i32) {
        if handle >= MAX_SFX {
            return;
        }

        let mut mixer = self.mixer.lock();
        if !mixer.channels[handle].playing {
            return;
        }

        // Calculate fade amount per audio callback
        // Game runs at 60 ticks/sec, audio callback is ~100 times/sec
        let fade_time_ms = (1000 / 60) * ticks;
        let callback_interval_ms =
            (2048 * 1000) / mixer.output_rate as i32; // Approximate callback size
        let num_steps = fade_time_ms / callback_interval_ms.max(1);

        if num_steps > 0 {
            mixer.channels[handle].fade = mixer.channels[handle].raw_volume / num_steps;
        }
    }

    /// Setup file streaming for music
    pub fn setup_file_stream(
        &self,
        handle: usize,
        header: &AudHeader,
        volume: i32,
        file_handle: i32,
    ) {
        let mut mixer = self.mixer.lock();
        let score_volume = mixer.score_volume;
        let chan = &mut mixer.channels[handle];

        chan.reset();
        chan.playing = true;
        chan.priority = 0xFF;
        chan.raw_volume = volume * score_volume;
        chan.volume = calculate_volume(chan.raw_volume);
        chan.sample_rate = header.get_rate() as u32;
        chan.channels = header.channels();
        chan.compression = CompressionType::from(header.compression);
        chan.adpcm_state = AdpcmState::default();
        chan.total_samples =
            header.get_uncomp_size() as u32 / header.channels() as u32 / (header.bits() as u32 / 8);
        chan.file_handle = file_handle;
    }

    /// Add streaming data to a channel
    pub fn add_stream_data(&self, handle: usize, data: &[u8], in_size: usize, out_size: usize) {
        if handle >= MAX_SFX {
            return;
        }
        let mut mixer = self.mixer.lock();
        let chan = &mut mixer.channels[handle];

        // Check if this is a raw block (in_size == out_size) or compressed
        if in_size == out_size {
            // Raw 16-bit PCM data (for SOS/16-bit streams)
            for chunk in data.chunks_exact(2) {
                let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
                chan.decoded_data.push(sample);
            }
        } else {
            // ADPCM compressed data
            chan.adpcm_state.decode_adpcm_block(data, &mut chan.decoded_data);
        }

    }

    /// Mark a file stream as complete
    pub fn finish_file_stream(&self, handle: usize) {
        if handle >= MAX_SFX {
            return;
        }
        let mut mixer = self.mixer.lock();
        mixer.channels[handle].file_handle = -1;
    }

    /// Check if a channel is a file stream that needs data
    pub fn needs_stream_data(&self, handle: usize, max_buffered: usize) -> bool {
        if handle >= MAX_SFX {
            return false;
        }
        let mixer = self.mixer.lock();
        let chan = &mixer.channels[handle];
        if !chan.playing || chan.file_handle == -1 {
            return false;
        }
        // Check available samples ahead of playback position, not total buffer size
        let available = chan.decoded_data.len().saturating_sub(chan.playback_pos);
        available < max_buffered
    }

    /// Get the file handle for a channel (for streaming)
    pub fn get_file_handle(&self, handle: usize) -> i32 {
        if handle >= MAX_SFX {
            return -1;
        }
        let mixer = self.mixer.lock();
        mixer.channels[handle].file_handle
    }

    /// Check if a channel is playing (for streaming cleanup)
    pub fn is_channel_playing(&self, handle: usize) -> bool {
        if handle >= MAX_SFX {
            return false;
        }
        let mixer = self.mixer.lock();
        mixer.channels[handle].playing
    }

    /// Pause audio playback
    pub fn pause(&self) {
        // cpal streams don't have built-in pause, but we can mute
        let mut mixer = self.mixer.lock();
        for chan in &mut mixer.channels {
            chan.playing = false;
        }
    }

    /// Resume audio playback
    pub fn resume(&self) {
        // Nothing to do - channels will be restarted as needed
    }

    /// Check if audio is initialized
    pub fn is_initialized(&self) -> bool {
        let mixer = self.mixer.lock();
        mixer.initialized
    }
}

/// Decode more samples from compressed data
fn decode_more_samples(chan: &mut ChannelState, max_samples: usize) {
    if chan.compressed_offset >= chan.compressed_data.len() {
        return;
    }

    let samples_to_gen = max_samples.min(
        chan.total_samples.saturating_sub(chan.samples_decoded) as usize,
    );
    if samples_to_gen == 0 {
        return;
    }

    // Decode blocks until we have enough samples
    while chan.decoded_data.len().saturating_sub(chan.playback_pos) < samples_to_gen
        && chan.compressed_offset < chan.compressed_data.len()
    {
        // Read block header (8 bytes: u16 in_size, u16 out_size, u32 magic)
        if chan.compressed_offset + 8 > chan.compressed_data.len() {
            break;
        }

        let block_in_size =
            u16::from_le_bytes([chan.compressed_data[chan.compressed_offset], chan.compressed_data[chan.compressed_offset + 1]])
                as usize;
        let block_out_size = u16::from_le_bytes([
            chan.compressed_data[chan.compressed_offset + 2],
            chan.compressed_data[chan.compressed_offset + 3],
        ]) as usize;
        chan.compressed_offset += 8;

        if chan.compressed_offset + block_in_size > chan.compressed_data.len() {
            break;
        }

        let block_data = &chan.compressed_data[chan.compressed_offset..chan.compressed_offset + block_in_size];

        // Check for raw block first (applies to all compression types)
        // Raw blocks have block_in_size == block_out_size
        if block_in_size == block_out_size {
            // Raw block - for SOS (16-bit), read as i16 samples
            // For 8-bit formats, convert from unsigned to signed
            if chan.compression == CompressionType::Sos {
                // SOS raw blocks are 16-bit PCM (little-endian)
                for chunk in block_data.chunks_exact(2) {
                    let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
                    chan.decoded_data.push(sample);
                }
            } else {
                // 8-bit raw data - convert to 16-bit
                for &sample in block_data {
                    chan.decoded_data.push(((sample as i16) - 128) * 256);
                }
            }
        } else {
            // Compressed block
            match chan.compression {
                CompressionType::Sos => {
                    // IMA ADPCM
                    chan.adpcm_state.decode_adpcm_block(block_data, &mut chan.decoded_data);
                }
                CompressionType::Westwood => {
                    // Westwood compression - 8-bit delta encoding
                    let mut decoded_8bit = Vec::new();
                    decode_westwood_block(block_data, &mut decoded_8bit);
                    // Convert 8-bit to 16-bit
                    for sample in decoded_8bit {
                        chan.decoded_data.push(((sample as i16) - 128) * 256);
                    }
                }
                _ => {
                    // Unknown compression with different sizes - skip
                    log::warn!("Unknown compressed block: in={} out={}", block_in_size, block_out_size);
                }
            }
        }

        chan.compressed_offset += block_in_size;
        chan.samples_decoded += block_out_size as u32 / (chan.channels as u32) / 2; // Assuming 16-bit
    }
}

/// Audio callback for i16 output - called by cpal to fill the output buffer
fn audio_callback_i16(data: &mut [i16], mixer: &Arc<Mutex<MixerState>>, num_channels: usize) {
    // Clear the buffer
    for sample in data.iter_mut() {
        *sample = 0;
    }

    // Call VQA audio callback if registered
    // This allows VQA cutscenes to mix their audio into the output buffer
    let vqa_cb_ptr = VQA_CALLBACK.load(Ordering::Relaxed);
    if !vqa_cb_ptr.is_null() {
        // VQA writes a function pointer directly to the atomic storage
        // The stored value IS the function pointer, cast to *mut fn
        // We need to transmute it back to a callable function pointer
        let callback: unsafe extern "C" fn(*mut u8, i32) = unsafe {
            std::mem::transmute(vqa_cb_ptr)
        };
        let buffer_ptr = data.as_mut_ptr() as *mut u8;
        let buffer_len = (data.len() * std::mem::size_of::<i16>()) as i32;
        unsafe {
            callback(buffer_ptr, buffer_len);
        }
    }

    // Acquire lock - using regular lock to avoid static from try_lock failures
    let mut mixer = mixer.lock();
    let output_rate = mixer.output_rate;

    // Mix all playing channels
    for chan in &mut mixer.channels {
        if !chan.playing {
            continue;
        }

        // Decode more data if needed (and we have compressed data)
        let available = chan.decoded_data.len().saturating_sub(chan.playback_pos);
        if available < data.len() / num_channels
            && chan.compressed_offset < chan.compressed_data.len()
        {
            decode_more_samples(chan, 4096);
        }

        // Check if we're done
        if chan.playback_pos >= chan.decoded_data.len() {
            if chan.compressed_offset >= chan.compressed_data.len() && chan.file_handle == -1 {
                chan.playing = false;
            }
            continue;
        }

        // Handle fade
        if chan.fade > 0 {
            chan.raw_volume -= chan.fade;
            if chan.raw_volume <= 0 {
                chan.playing = false;
                continue;
            }
            chan.volume = calculate_volume(chan.raw_volume);
        }

        // Mixing with linear interpolation resampling
        // Track fractional position for seamless callback boundaries
        let src_rate = chan.sample_rate as f32;
        let dst_rate = output_rate as f32;
        let ratio = src_rate / dst_rate;

        let num_output_samples = data.len() / num_channels;
        let volume = chan.volume as i32;

        // Start from current position including fractional part
        let mut src_pos = chan.playback_pos as f32 + chan.playback_frac;

        for i in 0..num_output_samples {
            let src_idx = src_pos as usize;
            let frac = src_pos - src_idx as f32;

            // Check if we've reached the end of the buffer
            if src_idx >= chan.decoded_data.len() {
                break;
            }

            // Linear interpolation between samples for smooth resampling
            // For the last sample, use it directly without interpolation
            let interpolated = if src_idx + 1 < chan.decoded_data.len() {
                let s0 = chan.decoded_data[src_idx] as f32;
                let s1 = chan.decoded_data[src_idx + 1] as f32;
                s0 + (s1 - s0) * frac
            } else {
                chan.decoded_data[src_idx] as f32
            };

            let mixed = ((interpolated as i32) * volume) >> 15;

            // Mix into output (handle mono/stereo)
            for ch in 0..num_channels {
                let out_idx = i * num_channels + ch;
                if out_idx < data.len() {
                    data[out_idx] = (data[out_idx] as i32 + mixed).clamp(-32768, 32767) as i16;
                }
            }

            // Advance source position by exact ratio for each output sample
            src_pos += ratio;
        }

        // Update playback position with proper fractional tracking
        // Use src_pos directly since it's been incrementally updated
        chan.playback_pos = src_pos as usize;
        chan.playback_frac = src_pos - chan.playback_pos as f32;

        // Remove consumed samples to avoid unbounded memory growth
        if chan.playback_pos > 65536 {
            let drain_amount = chan.playback_pos - 32768;
            chan.decoded_data.drain(0..drain_amount);
            chan.playback_pos -= drain_amount;
        }
    }
}

/// Audio callback for f32 output - called by cpal to fill the output buffer
fn audio_callback_f32(data: &mut [f32], mixer: &Arc<Mutex<MixerState>>, num_channels: usize) {
    // Clear the buffer
    for sample in data.iter_mut() {
        *sample = 0.0;
    }

    // Call VQA audio callback if registered
    // This allows VQA cutscenes to mix their audio into the output buffer
    let vqa_cb_ptr = VQA_CALLBACK.load(Ordering::Relaxed);
    if !vqa_cb_ptr.is_null() {
        // VQA writes a function pointer directly to the atomic storage
        // The stored value IS the function pointer, cast to *mut fn
        // We need to transmute it back to a callable function pointer
        let callback: unsafe extern "C" fn(*mut u8, i32) = unsafe {
            std::mem::transmute(vqa_cb_ptr)
        };
        let buffer_ptr = data.as_mut_ptr() as *mut u8;
        let buffer_len = (data.len() * std::mem::size_of::<f32>()) as i32;
        unsafe {
            callback(buffer_ptr, buffer_len);
        }
    }

    // Acquire lock - using regular lock to avoid static from try_lock failures
    let mut mixer = mixer.lock();
    let output_rate = mixer.output_rate;

    // Mix all playing channels
    for chan in &mut mixer.channels {
        if !chan.playing {
            continue;
        }

        // Decode more data if needed (and we have compressed data)
        let available = chan.decoded_data.len().saturating_sub(chan.playback_pos);
        if available < data.len() / num_channels
            && chan.compressed_offset < chan.compressed_data.len()
        {
            decode_more_samples(chan, 4096);
        }

        // Check if we're done
        if chan.playback_pos >= chan.decoded_data.len() {
            if chan.compressed_offset >= chan.compressed_data.len() && chan.file_handle == -1 {
                chan.playing = false;
            }
            continue;
        }

        // Handle fade
        if chan.fade > 0 {
            chan.raw_volume -= chan.fade;
            if chan.raw_volume <= 0 {
                chan.playing = false;
                continue;
            }
            chan.volume = calculate_volume(chan.raw_volume);
        }

        // Mixing with linear interpolation resampling
        // Track fractional position for seamless callback boundaries
        let src_rate = chan.sample_rate as f32;
        let dst_rate = output_rate as f32;
        let ratio = src_rate / dst_rate;

        let num_output_samples = data.len() / num_channels;
        let volume = chan.volume as f32 / 32767.0; // Normalize to 0.0-1.0

        // Start from current position including fractional part
        let mut src_pos = chan.playback_pos as f32 + chan.playback_frac;

        for i in 0..num_output_samples {
            let src_idx = src_pos as usize;
            let frac = src_pos - src_idx as f32;

            // Check if we've reached the end of the buffer
            if src_idx >= chan.decoded_data.len() {
                break;
            }

            // Linear interpolation between samples for resampling
            // For the last sample, use it directly without interpolation
            let interpolated = if src_idx + 1 < chan.decoded_data.len() {
                let s0 = chan.decoded_data[src_idx] as f32;
                let s1 = chan.decoded_data[src_idx + 1] as f32;
                s0 + (s1 - s0) * frac
            } else {
                // Last sample - no interpolation needed
                chan.decoded_data[src_idx] as f32
            };

            // Convert to f32 (-1.0 to 1.0) and apply volume
            let sample = (interpolated / 32768.0) * volume;

            // Mix into output (handle mono/stereo)
            for ch in 0..num_channels {
                let out_idx = i * num_channels + ch;
                if out_idx < data.len() {
                    data[out_idx] = (data[out_idx] + sample).clamp(-1.0, 1.0);
                }
            }

            // Advance source position by exact ratio for each output sample
            src_pos += ratio;
        }

        // Update playback position with proper fractional tracking
        // Use src_pos directly since it's been incrementally updated
        chan.playback_pos = src_pos as usize;
        chan.playback_frac = src_pos - chan.playback_pos as f32;

        // Remove consumed samples to avoid unbounded memory growth
        if chan.playback_pos > 65536 {
            let drain_amount = chan.playback_pos - 32768;
            chan.decoded_data.drain(0..drain_amount);
            chan.playback_pos -= drain_amount;
        }
    }
}
