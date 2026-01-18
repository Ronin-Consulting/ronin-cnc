# Phase 1.2: Rust Entry Point

## Goal
Make Rust own `main()`. The Rust entry point will call into C++ to run the game. Game should be fully playable when launched from Rust.

## Prerequisites
- Phase 1.1 complete (Cargo.toml, basic Rust structure)
- C++ CMake build still works

## Deliverables
- [ ] C++ code compiles as a library (not executable)
- [ ] Rust `main()` calls C++ `game_main()`
- [ ] `cargo run --bin ra` launches Red Alert
- [ ] Game is fully playable

## Architecture

```
┌─────────────────────────────────┐
│  Rust main()                    │
│  - Initialize logging           │
│  - Parse command line           │
│  - Call C++ game_main()         │
└─────────────────────────────────┘
              │
              ▼ FFI call
┌─────────────────────────────────┐
│  C++ game_main()                │
│  - Original main() renamed      │
│  - All existing game code       │
│  - SDL2 still handles platform  │
└─────────────────────────────────┘
```

## Implementation Steps

### Step 1: Modify C++ to Export Entry Point

**CODE/startup.cpp** - Add at the end:
```cpp
// Exported entry point for Rust
extern "C" int ra_game_main(int argc, char** argv) {
#ifdef _WIN32
    return WinMain(GetModuleHandle(NULL), NULL, GetCommandLineA(), SW_SHOW);
#else
    return main(argc, argv);
#endif
}
```

### Step 2: Modify CMakeLists.txt

Change from building executables to building libraries:

```cmake
# Build C++ as a static library for Rust to link
add_library(ra_game STATIC ${RA_SOURCES})
target_compile_definitions(ra_game PRIVATE BUILDING_LIBRARY)
```

### Step 3: Update build.rs

```rust
use std::env;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Build C++ code using cmake
    let dst = cmake::Config::new(".")
        .define("CMAKE_BUILD_TYPE", "Release")
        .build_target("ra_game")
        .build();

    println!("cargo:rustc-link-search=native={}/build/CODE", dst.display());
    println!("cargo:rustc-link-lib=static=ra_game");

    // Link system libraries
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rustc-link-lib=framework=Cocoa");
        println!("cargo:rustc-link-lib=framework=IOKit");
        println!("cargo:rustc-link-lib=framework=CoreVideo");
        println!("cargo:rustc-link-lib=framework=CoreAudio");
        println!("cargo:rustc-link-lib=framework=AudioToolbox");
        println!("cargo:rustc-link-lib=framework=ForceFeedback");
        println!("cargo:rustc-link-lib=framework=Carbon");
        println!("cargo:rustc-link-lib=framework=Metal");
        println!("cargo:rustc-link-lib=framework=QuartzCore");
        println!("cargo:rustc-link-lib=c++");
    }

    println!("cargo:rerun-if-changed=CODE/");
    println!("cargo:rerun-if-changed=BRIDGE/");
}
```

### Step 4: Create Rust FFI Bindings

**src/ffi/mod.rs**
```rust
//! FFI bindings to C++ game code

pub mod game;
```

**src/ffi/game.rs**
```rust
//! Game entry points

use std::ffi::CString;
use std::os::raw::{c_char, c_int};

extern "C" {
    /// Red Alert main entry point
    pub fn ra_game_main(argc: c_int, argv: *const *const c_char) -> c_int;
}

/// Convert Rust args to C-style argc/argv
pub fn args_to_c() -> (c_int, Vec<*const c_char>, Vec<CString>) {
    let args: Vec<CString> = std::env::args()
        .map(|arg| CString::new(arg).unwrap())
        .collect();

    let argv: Vec<*const c_char> = args.iter().map(|arg| arg.as_ptr()).collect();

    let argc = argv.len() as c_int;

    (argc, argv, args) // Return args to keep CStrings alive
}
```

### Step 5: Implement Rust Entry Points

**src/bin/ra.rs**
```rust
//! Red Alert entry point

use ronin_cnc::ffi::game::{args_to_c, ra_game_main};

fn main() {
    // Initialize logging
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info")
    ).init();

    log::info!("Red Alert - Starting from Rust");

    // Convert args and call C++ main
    let (argc, argv, _args) = args_to_c();

    let exit_code = unsafe { ra_game_main(argc, argv.as_ptr()) };

    log::info!("Red Alert - Exiting with code {}", exit_code);
    std::process::exit(exit_code);
}
```

### Step 6: Update Cargo.toml

```toml
[package]
name = "ronin-cnc"
version = "0.1.0"
edition = "2021"
build = "build.rs"

[lib]
name = "ronin_cnc"
path = "src/lib.rs"

[[bin]]
name = "ra"
path = "src/bin/ra.rs"

[dependencies]
log = "0.4"
env_logger = "0.10"
libc = "0.2"

[build-dependencies]
cc = "1.0"
cmake = "0.1"
```

## Testing Checklist

- [ ] `cargo build --bin ra` compiles successfully
- [ ] Red Alert launches: `cd gamedata/ra && ../../target/debug/ra`
- [ ] Game is fully playable (menu, missions, audio)
- [ ] `RUST_LOG=debug cargo run --bin ra` shows log output

## Common Issues

### Linking Errors
- Missing C++ runtime: Add `-lc++` on macOS, `-lstdc++` on Linux
- Missing SDL2: Ensure SDL2 is installed and in library path

### Symbol Not Found
- Ensure `extern "C"` on C++ functions
- Check function names match between Rust and C++

### Working Directory
- Game expects to run from `gamedata/ra/` or `gamedata/td/`
- Either `cd` to that directory or set it programmatically

## Next Phase

Once this phase is complete and the game is playable from Rust, proceed to [Phase 1.3: Rust Window](PHASE1.3-RUST-WINDOW.md)

## Rollback

If something goes wrong:
```bash
# Revert CMakeLists.txt changes
git checkout CMakeLists.txt

# Revert C++ changes
git checkout CODE/startup.cpp
```
