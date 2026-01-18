# Phase 1.1: Rust Project Setup

## Goal
Set up a Rust project that can build alongside the existing C++ code. No functionality changes yet - just get `cargo build` working.

## Prerequisites
- Rust toolchain installed (`rustup`)
- Existing C++ build works (`cmake --build build`)

## Deliverables
- [ ] `Cargo.toml` at project root
- [ ] `src/lib.rs` with minimal code
- [ ] `build.rs` that compiles C++ code
- [ ] `cargo build` produces working game executable
- [ ] RA builds successfully

## Implementation Steps

### Step 1: Create Cargo.toml

```toml
[package]
name = "ronin-cnc"
version = "0.1.0"
edition = "2021"
description = "Command & Conquer: Red Alert"
license = "GPL-3.0"

[lib]
name = "ronin_cnc"
crate-type = ["staticlib", "cdylib"]

[[bin]]
name = "ra"
path = "src/bin/ra.rs"

[dependencies]
# Will add more as we progress through phases
log = "0.4"
env_logger = "0.10"

[build-dependencies]
cc = "1.0"
cmake = "0.1"
```

### Step 2: Create Minimal Rust Source

**src/lib.rs**
```rust
//! Ronin C&C - Rust platform layer for Command & Conquer games

pub mod ffi;

/// Initialize the Rust platform layer
/// Called from C++ before game starts
#[no_mangle]
pub extern "C" fn rust_platform_init() {
    env_logger::init();
    log::info!("Rust platform initialized");
}

/// Shutdown the Rust platform layer
/// Called from C++ when game exits
#[no_mangle]
pub extern "C" fn rust_platform_shutdown() {
    log::info!("Rust platform shutdown");
}
```

**src/ffi/mod.rs**
```rust
//! FFI bindings between Rust and C++

// Placeholder - will expand in later phases
```

**src/bin/ra.rs**
```rust
//! Red Alert entry point (placeholder - Phase 1.2 will implement)

fn main() {
    // For now, just call the C++ main
    // This will be replaced in Phase 1.2
    println!("Red Alert - Rust entry point (placeholder)");
    std::process::exit(1);
}
```

### Step 3: Create build.rs

```rust
//! Build script - compiles C++ code alongside Rust

fn main() {
    // For Phase 1.1, we just verify the setup works
    // Later phases will integrate C++ compilation

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/");

    // Link against SDL2 (still needed until we replace it)
    println!("cargo:rustc-link-lib=SDL2");

    #[cfg(target_os = "macos")]
    {
        println!("cargo:rustc-link-lib=framework=Cocoa");
        println!("cargo:rustc-link-lib=framework=Metal");
        println!("cargo:rustc-link-lib=framework=QuartzCore");
    }
}
```

### Step 4: Directory Structure

Create this structure:
```
ronin-cnc/
├── Cargo.toml
├── build.rs
├── src/
│   ├── lib.rs
│   ├── ffi/
│   │   └── mod.rs
│   └── bin/
│       └── ra.rs
├── CODE/               # Red Alert game code
├── BRIDGE/             # C++/Rust FFI bridge
└── build/              # CMake build (keep for now)
```

### Step 5: Verify Build

```bash
# Rust build should work
cargo build

# Executable exists
ls target/debug/ra
```

## Testing Checklist

- [ ] `cargo build` completes without errors
- [ ] `cargo build --release` completes without errors
- [ ] `cargo clippy` passes
- [ ] `cargo fmt` applied

## Notes

- The Rust binaries don't work yet (they're placeholders)
- The C++ game still uses CMake build
- This phase is just about getting the Rust toolchain integrated
- We're NOT replacing anything yet

## Next Phase

Once this phase is complete and tested, proceed to [Phase 1.2: Rust Entry Point](PHASE1.2-RUST-ENTRY-POINT.md)

## Rollback

If something goes wrong:
```bash
# Remove Rust files
rm -rf Cargo.toml Cargo.lock build.rs src/ target/

# CMake build is unchanged and still works
cmake --build build
```
