//! Build script - compiles C++ code alongside Rust

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=CODE/");
    println!("cargo:rerun-if-changed=BRIDGE/");
    println!("cargo:rerun-if-changed=port/");
    println!("cargo:rerun-if-changed=WINVQ/");

    // Build C++ code using cmake
    let mut cmake_config = cmake::Config::new(".");
    cmake_config.define("CMAKE_BUILD_TYPE", "Release");

    // Enable Rust-driven architecture (Rust owns event loop, rendering, audio)
    cmake_config.define("USE_RUST_EVENTS", "1");  // Rust owns the event loop
    cmake_config.define("USE_WGPU_RENDER", "1");  // GPU rendering via wgpu/Metal

    let dst = cmake_config.build_target("ra_game").build();

    // Link directories for all libraries
    println!(
        "cargo:rustc-link-search=native={}/build/CODE",
        dst.display()
    );
    println!(
        "cargo:rustc-link-search=native={}/build/BRIDGE",
        dst.display()
    );
    println!(
        "cargo:rustc-link-search=native={}/build/WINVQ/VQA32",
        dst.display()
    );

    // Link CODE game library and its dependencies
    println!("cargo:rustc-link-lib=static=ra_game");
    println!("cargo:rustc-link-lib=static=tech");
    println!("cargo:rustc-link-lib=static=jshell");
    println!("cargo:rustc-link-lib=static=bridge");
    println!("cargo:rustc-link-lib=static=vqa32");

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

    #[cfg(target_os = "linux")]
    {
        println!("cargo:rustc-link-lib=stdc++");
    }
}
