# Phase 1.6: Rust Audio (cpal)

## Goal
Replace SDL2 audio with Rust's `cpal` and `rodio`. The C++ game code will provide audio samples, and Rust will mix and play them.

## Prerequisites
- Phase 1.5 complete (Rust graphics working)
- Game renders correctly with wgpu

## Deliverables
- [ ] cpal audio device initialization
- [ ] C++ can submit sound samples to Rust
- [ ] Audio mixing in Rust
- [ ] Music streaming works
- [ ] Sound effects work
- [ ] Volume control works
- [ ] Game audio fully functional

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│  C++ Audio Sources                                          │
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐        │
│  │ Sound FX    │  │ Music       │  │ Speech      │        │
│  │ (samples)   │  │ (streaming) │  │ (samples)   │        │
│  └─────────────┘  └─────────────┘  └─────────────┘        │
│        │               │                │                  │
│        └───────────────┴────────────────┘                  │
│                        │                                   │
│                        ▼ FFI (audio data)                  │
└────────────────────────┼───────────────────────────────────┘
                         │
┌────────────────────────┼───────────────────────────────────┐
│  Rust Audio Layer      │                                   │
│                        ▼                                   │
│  ┌───────────────────────────────────────────────────────┐│
│  │  Audio Mixer                                          ││
│  │  - Multiple channels (4 SFX + 1 music)               ││
│  │  - Volume control                                     ││
│  │  - Sample rate conversion                             ││
│  └───────────────────────────────────────────────────────┘│
│                        │                                   │
│                        ▼                                   │
│  ┌───────────────────────────────────────────────────────┐│
│  │  cpal Output Stream                                   ││
│  │  - Low-latency audio callback                         ││
│  │  - Platform-native audio                              ││
│  └───────────────────────────────────────────────────────┘│
└────────────────────────────────────────────────────────────┘
```

## Implementation Steps

### Step 1: Add Dependencies

**Cargo.toml**
```toml
[dependencies]
cpal = "0.15"
parking_lot = "0.12"  # Better mutexes for audio thread
```

### Step 2: Create Audio Module

**src/platform/audio.rs**
```rust
//! Audio system using cpal

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use std::sync::Arc;

const SAMPLE_RATE: u32 = 22050;
const CHANNELS: usize = 2;  // Stereo
const MAX_SFX_CHANNELS: usize = 4;

/// Audio sample data
pub struct AudioSample {
    pub data: Vec<i16>,
    pub sample_rate: u32,
    pub channels: u8,
}

/// Active sound channel
struct Channel {
    sample: Option<Arc<AudioSample>>,
    position: usize,
    volume: f32,
    looping: bool,
}

impl Channel {
    fn new() -> Self {
        Self {
            sample: None,
            position: 0,
            volume: 1.0,
            looping: false,
        }
    }

    fn play(&mut self, sample: Arc<AudioSample>, volume: f32, looping: bool) {
        self.sample = Some(sample);
        self.position = 0;
        self.volume = volume;
        self.looping = looping;
    }

    fn stop(&mut self) {
        self.sample = None;
    }

    fn get_sample(&mut self) -> i16 {
        if let Some(ref sample) = self.sample {
            if self.position < sample.data.len() {
                let value = sample.data[self.position];
                self.position += 1;
                return (value as f32 * self.volume) as i16;
            } else if self.looping {
                self.position = 0;
                return self.get_sample();
            } else {
                self.sample = None;
            }
        }
        0
    }
}

/// Audio mixer state (shared with audio callback)
struct MixerState {
    sfx_channels: [Channel; MAX_SFX_CHANNELS],
    music_channel: Channel,
    master_volume: f32,
    sfx_volume: f32,
    music_volume: f32,
}

impl MixerState {
    fn new() -> Self {
        Self {
            sfx_channels: [
                Channel::new(),
                Channel::new(),
                Channel::new(),
                Channel::new(),
            ],
            music_channel: Channel::new(),
            master_volume: 1.0,
            sfx_volume: 1.0,
            music_volume: 1.0,
        }
    }

    fn mix_sample(&mut self) -> (i16, i16) {
        let mut left: i32 = 0;
        let mut right: i32 = 0;

        // Mix SFX channels
        for channel in &mut self.sfx_channels {
            let sample = channel.get_sample() as i32;
            left += (sample as f32 * self.sfx_volume) as i32;
            right += (sample as f32 * self.sfx_volume) as i32;
        }

        // Mix music
        let music_sample = self.music_channel.get_sample() as i32;
        left += (music_sample as f32 * self.music_volume) as i32;
        right += (music_sample as f32 * self.music_volume) as i32;

        // Apply master volume and clamp
        left = ((left as f32) * self.master_volume) as i32;
        right = ((right as f32) * self.master_volume) as i32;

        (
            left.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            right.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
        )
    }
}

/// Audio system
pub struct Audio {
    _stream: cpal::Stream,
    mixer: Arc<Mutex<MixerState>>,
}

impl Audio {
    pub fn new() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host.default_output_device()
            .ok_or("No audio output device")?;

        let config = cpal::StreamConfig {
            channels: CHANNELS as u16,
            sample_rate: cpal::SampleRate(SAMPLE_RATE),
            buffer_size: cpal::BufferSize::Default,
        };

        let mixer = Arc::new(Mutex::new(MixerState::new()));
        let mixer_clone = mixer.clone();

        let stream = device.build_output_stream(
            &config,
            move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                let mut mixer = mixer_clone.lock();
                for frame in data.chunks_mut(2) {
                    let (left, right) = mixer.mix_sample();
                    frame[0] = left;
                    frame[1] = right;
                }
            },
            |err| {
                log::error!("Audio stream error: {}", err);
            },
            None,
        ).map_err(|e| e.to_string())?;

        stream.play().map_err(|e| e.to_string())?;

        Ok(Self {
            _stream: stream,
            mixer,
        })
    }

    /// Play a sound effect
    pub fn play_sfx(&self, sample: Arc<AudioSample>, volume: f32) -> Option<usize> {
        let mut mixer = self.mixer.lock();

        // Find an available channel
        for (i, channel) in mixer.sfx_channels.iter_mut().enumerate() {
            if channel.sample.is_none() {
                channel.play(sample, volume, false);
                return Some(i);
            }
        }

        // All channels busy - could implement priority system
        None
    }

    /// Stop a sound effect
    pub fn stop_sfx(&self, channel: usize) {
        if channel < MAX_SFX_CHANNELS {
            self.mixer.lock().sfx_channels[channel].stop();
        }
    }

    /// Play music (streaming)
    pub fn play_music(&self, sample: Arc<AudioSample>, looping: bool) {
        self.mixer.lock().music_channel.play(sample, 1.0, looping);
    }

    /// Stop music
    pub fn stop_music(&self) {
        self.mixer.lock().music_channel.stop();
    }

    /// Set master volume (0.0 - 1.0)
    pub fn set_master_volume(&self, volume: f32) {
        self.mixer.lock().master_volume = volume.clamp(0.0, 1.0);
    }

    /// Set SFX volume (0.0 - 1.0)
    pub fn set_sfx_volume(&self, volume: f32) {
        self.mixer.lock().sfx_volume = volume.clamp(0.0, 1.0);
    }

    /// Set music volume (0.0 - 1.0)
    pub fn set_music_volume(&self, volume: f32) {
        self.mixer.lock().music_volume = volume.clamp(0.0, 1.0);
    }
}
```

### Step 3: FFI for Audio

**src/ffi/audio.rs**
```rust
//! Audio FFI

use crate::platform::audio::{Audio, AudioSample};
use std::os::raw::{c_int, c_uchar};
use std::sync::Arc;

static mut AUDIO: Option<Audio> = None;

/// Initialize audio system
#[no_mangle]
pub unsafe extern "C" fn rust_audio_init(sample_rate: c_int, stereo: c_int) -> c_int {
    match Audio::new() {
        Ok(audio) => {
            AUDIO = Some(audio);
            1
        }
        Err(e) => {
            log::error!("Failed to initialize audio: {}", e);
            0
        }
    }
}

/// Shutdown audio system
#[no_mangle]
pub unsafe extern "C" fn rust_audio_shutdown() {
    AUDIO = None;
}

/// Play a sound sample
/// Returns channel ID or -1 on failure
#[no_mangle]
pub unsafe extern "C" fn rust_play_sample(
    data: *const i16,
    length: c_int,
    sample_rate: c_int,
    channels: c_int,
    volume: c_int,
) -> c_int {
    if let Some(audio) = AUDIO.as_ref() {
        let data_slice = std::slice::from_raw_parts(data, length as usize);
        let sample = Arc::new(AudioSample {
            data: data_slice.to_vec(),
            sample_rate: sample_rate as u32,
            channels: channels as u8,
        });

        let vol = (volume as f32) / 255.0;
        if let Some(channel) = audio.play_sfx(sample, vol) {
            return channel as c_int;
        }
    }
    -1
}

/// Stop a sound on a channel
#[no_mangle]
pub unsafe extern "C" fn rust_stop_sample(channel: c_int) {
    if let Some(audio) = AUDIO.as_ref() {
        if channel >= 0 {
            audio.stop_sfx(channel as usize);
        }
    }
}

/// Set master volume (0-255)
#[no_mangle]
pub unsafe extern "C" fn rust_set_volume(volume: c_int) {
    if let Some(audio) = AUDIO.as_ref() {
        audio.set_master_volume((volume as f32) / 255.0);
    }
}

/// Play music
#[no_mangle]
pub unsafe extern "C" fn rust_play_music(
    data: *const i16,
    length: c_int,
    sample_rate: c_int,
    looping: c_int,
) {
    if let Some(audio) = AUDIO.as_ref() {
        let data_slice = std::slice::from_raw_parts(data, length as usize);
        let sample = Arc::new(AudioSample {
            data: data_slice.to_vec(),
            sample_rate: sample_rate as u32,
            channels: 1,
        });
        audio.play_music(sample, looping != 0);
    }
}

/// Stop music
#[no_mangle]
pub unsafe extern "C" fn rust_stop_music() {
    if let Some(audio) = AUDIO.as_ref() {
        audio.stop_music();
    }
}
```

### Step 4: Modify C++ Audio Code

**SDLLIB/audio.cpp** - Replace SDL audio calls:
```cpp
#ifdef USE_RUST_AUDIO

extern "C" {
    int rust_audio_init(int sample_rate, int stereo);
    void rust_audio_shutdown();
    int rust_play_sample(short* data, int length, int sample_rate, int channels, int volume);
    void rust_stop_sample(int channel);
    void rust_set_volume(int volume);
    void rust_play_music(short* data, int length, int sample_rate, int looping);
    void rust_stop_music();
}

int Audio_Init(int bits_per_sample, int stereo, int rate, int reverse_channels)
{
    return rust_audio_init(rate, stereo);
}

void Audio_End()
{
    rust_audio_shutdown();
}

int Play_Sample(void* sample_data, int length, int priority, int volume)
{
    // Decompress if needed (game uses various formats)
    // ... decompression code ...

    return rust_play_sample((short*)sample_data, length / 2, 22050, 1, volume);
}

void Stop_Sample(int channel)
{
    rust_stop_sample(channel);
}

#endif // USE_RUST_AUDIO
```

## Audio Format Notes

The game uses several audio formats:
- **Raw PCM**: 8-bit or 16-bit, various sample rates
- **ADPCM**: Compressed 4-bit audio
- **Westwood SOS**: Custom compression

The C++ code already handles decompression. Rust just receives raw PCM samples.

## Testing Checklist

- [ ] `cargo build --bin ra` compiles
- [ ] Audio initializes without errors
- [ ] Sound effects play (unit responses, explosions)
- [ ] Music plays (game themes)
- [ ] Volume controls work
- [ ] No audio glitches or pops
- [ ] Audio continues during gameplay
- [ ] Multiple simultaneous sounds work
- [ ] Music loops correctly

## Common Issues

### No Sound
- Check audio device permissions on macOS
- Verify cpal can open the device
- Check sample format conversion

### Audio Crackling
- Buffer underrun - increase buffer size
- Sample rate mismatch
- Mixing overflow - check clamping

### Audio Latency
- Decrease buffer size
- Use low-latency host (CoreAudio on macOS)

## Next Phase

Once audio works correctly, proceed to [Phase 1.7: Integration](PHASE1.7-INTEGRATION.md)

## Rollback

```bash
# Remove USE_RUST_AUDIO flag
# Revert audio.cpp
# SDL audio still works as fallback
```
