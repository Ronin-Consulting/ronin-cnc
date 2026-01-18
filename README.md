
# Command & Conquer: Red Alert — Ronin Consulting Port

A cross-platform port of Command & Conquer: Red Alert for macOS (and Linux), by [Ronin Consulting](https://github.com/roninconsulting). Based on the [original source code](https://github.com/electronicarts/CnC_Remastered_Collection) released by Electronic Arts under the GPL v3 license.

## What Is This?

EA released the Red Alert source code in 2020 as a preservation archive. It targeted Win32 with Watcom C/C++ and Borland TASM, relied on DirectX 5, and did not compile out of the box.

This fork is an active port that replaces the Windows/DOS platform layer with a modern **Rust + C++ hybrid architecture**, making the game buildable and runnable on macOS and Linux while preserving the original C++ game logic.

## Changes Made by Ronin

### Architecture Overhaul

- **Rust platform layer** — Window management (winit), GPU rendering (wgpu/Metal), and audio output (cpal) are all implemented in Rust, replacing DirectX, Win32 API, and HMI SOS
- **C++/Rust FFI bridge** — A dedicated `BRIDGE/` layer connects the original C++ game code to the Rust platform services
- **Preserved game logic** — All 267 original C++ source files in `CODE/` are kept intact with minimal modifications, ensuring gameplay fidelity

### Platform Changes

- **Removed dependencies** on DirectX 5, DirectX Media 5.1, GCL, and HMI SOS
- **Removed SDL2 dependency** — Initially used as an interim layer, replaced entirely by native Rust crates
- **Replaced x86 assembly** (TASM) with portable C++ equivalents (`2keyfbuf.cpp`, `winasm.cpp`)
- **Platform stubs** (`compatstubs.cpp`, `nondosstub.cpp`, `winstub.cpp`) abstract away Win32/DOS calls
- **Preprocessor portability** via `PORTABLE=1` define enables cross-platform code paths throughout the codebase

### Build System

- **Cargo + CMake hybrid** — `cargo build` drives the entire build; CMake compiles the C++ libraries which are linked by the Rust binary
- **macOS app bundle** support via `cargo bundle --release`
- **Removed Watcom/TASM toolchain** requirement — builds with standard Clang/GCC

### Project Organization

- `CODE/` — the C++ game source
- `BRIDGE/` — the FFI bridge layer between Rust and C++
- `gamedata/ra/` — game data directory (MIX files not included; see [gamedata/ra/README.md](gamedata/ra/README.md))
- `TOOLS/` — image converter utilities for mod workflows

### Other Changes

- VQA video playback library (`WINVQ/VQA32/`) updated for cross-platform audio
- Graceful shutdown handling for all exit scenarios
- macOS app bundle with proper resource path resolution

## Building

### Requirements

- Rust toolchain (stable)
- CMake
- C++ compiler (Clang or GCC)
- Original Red Alert data files (`.MIX` format) — see [gamedata/ra/README.md](gamedata/ra/README.md)

### Build

```bash
# Development build
cargo build

# Release build
cargo build --release

# macOS app bundle (requires cargo-bundle)
cargo bundle --release
```

### Run

The game must be run from the directory containing the `.MIX` data files:

```bash
# Development
cd gamedata/ra && cargo run --bin ra

# Release
cd gamedata/ra && ../../target/release/ra

# macOS app bundle
open target/release/bundle/osx/Red\ Alert.app --args $(pwd)/gamedata/ra
```

## Original Source

This is a fork of EA's [C&C Remastered Collection source release](https://github.com/electronicarts/CnC_Remastered_Collection). The original repository is archived and does not accept contributions.

## License

Licensed under GPL v3 with additional terms from EA. See [LICENSE.md](LICENSE.md) for details.
