cmake_minimum_required(VERSION 3.12)
project(CnCRedAlert)

set(CMAKE_CXX_STANDARD 11)
set(CMAKE_CXX_EXTENSIONS OFF)

if(MSVC)
    add_compile_options(
        /wd4996 # yes, this code is old and uses "unsafe" functions
        /wd4068 /wd4081 # old #pragmas for another compiler
        /wd4661 # missing template definitions, 10000s of these
    )
else()
    # for noise
    add_compile_options(-Wno-write-strings)
    # workarounds
    add_compile_definitions(__cdecl= __far= __stdcall= cdecl= far=)
endif()

add_compile_definitions(WIN32) # hopefully easier than DOS

# Phase 1.3: Enable Rust window when building via Cargo
# Cargo sets CARGO_MANIFEST_DIR environment variable during build
if(DEFINED ENV{CARGO_MANIFEST_DIR})
    add_compile_definitions(USE_RUST_WINDOW)
    message(STATUS "USE_RUST_WINDOW enabled (building via Cargo)")

    # Phase 1.4: Enable Rust event loop (opt-in)
    # Pass -DUSE_RUST_EVENTS=1 from build.rs when rust-events feature is enabled
    if(DEFINED USE_RUST_EVENTS OR DEFINED ENV{RUST_EVENTS})
        add_compile_definitions(USE_RUST_EVENTS)
        message(STATUS "USE_RUST_EVENTS enabled (Phase 1.4 event loop)")
    endif()

    # Phase 1.5: Enable wgpu rendering (opt-in)
    # Pass -DUSE_WGPU_RENDER=1 from build.rs when wgpu-render feature is enabled
    if(DEFINED USE_WGPU_RENDER)
        add_compile_definitions(USE_WGPU_RENDER)
        message(STATUS "USE_WGPU_RENDER enabled (Phase 1.5 GPU rendering)")
    endif()

endif()

add_subdirectory(BRIDGE)
add_subdirectory(WINVQ)

add_subdirectory(CODE)
