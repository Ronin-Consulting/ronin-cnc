# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This is a **hybrid Rust/C++ port** of the Command & Conquer: Red Alert source code (originally released by EA). The architecture uses a modern Rust platform layer (winit, wgpu, cpal) for window management, graphics, and audio, while preserving the original C++ game logic. Builds for Linux, macOS, and Windows.

## Build Commands

### Primary Build (Rust + C++)

```bash
# Development build
cargo build

# Release build
cargo build --release

# macOS app bundle (requires cargo-bundle)
cargo bundle --release
```

### Running the Games

The games require original data files (`.mix` files) in the working directory.

```bash
# Development (from project root)
cd gamedata/ra && cargo run --bin ra

# Release binary
cd gamedata/ra && ../../target/release/ra

# macOS app bundle
open target/release/bundle/osx/Red\ Alert.app --args $(pwd)/gamedata/ra
```

## Architecture

### Hybrid Design

| Layer | Technology | Responsibility |
|-------|------------|----------------|
| Platform | Rust (winit, wgpu, cpal) | Window creation, GPU rendering, audio output, event loop |
| Game | C++ (original code) | Game logic, entities, UI, networking, AI |
| Bridge | C++/Rust FFI | Connects platform layer to game code |

### Key Directories

| Directory | Purpose |
|-----------|---------|
| `src/` | Rust platform layer (`window.rs`, `graphics.rs`, `audio.rs`, `event_loop.rs`) |
| `CODE/` | C++ game code (Red Alert) - 267 source files |
| `BRIDGE/` | C++/Rust FFI bridge layer |
| `WINVQ/VQA32/` | VQA video playback library |

### C++ Libraries

- **ra_game** - Main Red Alert game code (compiled as static library)
- **tech** - Compression (LZO, LZW, LCW), encryption (Blowfish), file I/O, MIX handling
- **jshell** - Sprite/bitmap rotation utilities
- **bridge** - C++/Rust FFI functions
- **vqa32** - VQA video codec and playback

### Rust Dependencies

- **winit** - Cross-platform window creation and event loop
- **wgpu** - GPU abstraction (Metal/Vulkan/DX12/WebGPU)
- **cpal** - Cross-platform audio I/O

### Key Portability Files

Files ending in `stub.cpp` contain platform abstraction:
- `nondosstub.cpp` - DOS function replacements
- `winstub.cpp` - Windows API stubs
- `compatstubs.cpp` - Platform integration (calls Rust FFI)

Assembly files (`.asm`) from the original code have been replaced with C++ equivalents:
- `2keyfbuf.cpp`, `winasm.cpp` - Key frame buffer and assembly replacements

### Preprocessor Defines

- `PORTABLE=1` - Enables portable code paths (non-Windows/DOS)
- `WIN32` - Always defined (simplifies original Windows-oriented code)
- `ENGLISH=1` - Language selection (RA supports FRENCH, GERMAN)
- `WINSOCK_IPX=1` - Uses WinSock for IPX emulation
