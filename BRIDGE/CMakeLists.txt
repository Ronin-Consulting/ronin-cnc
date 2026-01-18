set(BRIDGE_SOURCES
    audio.cpp
    buffer.cpp
    dipthong.cpp
    drawbuff.cpp
    drawbuff_platform.cpp
    file.cpp
    font.cpp
    iconcach.cpp
    iff.cpp
    keyboard.cpp
    mem.cpp
    misc.cpp
    mouse.cpp
    net_select.cpp
    palette.cpp
    shape.cpp
    timer.cpp
    wincomm.cpp
    wsa.cpp
)

# Phase 1.4: Add Rust input handlers when Rust owns the event loop
if(DEFINED ENV{CARGO_MANIFEST_DIR})
    list(APPEND BRIDGE_SOURCES rust_input.cpp)
endif()

add_library(bridge STATIC ${BRIDGE_SOURCES})
target_include_directories(bridge PUBLIC ${CMAKE_CURRENT_LIST_DIR}/include)

# Some headers enable __WIN32__ which then tries to include windows headers - disable it
target_compile_options(bridge PRIVATE -UWIN32)

# Phase 1.7: Rust platform layer integration - propagate defines from build.rs
if(DEFINED USE_RUST_EVENTS)
    target_compile_definitions(bridge PRIVATE USE_RUST_EVENTS)
endif()
if(DEFINED USE_WGPU_RENDER)
    target_compile_definitions(bridge PRIVATE USE_WGPU_RENDER)
endif()

# On Apple platforms with Rust event loop, link CoreFoundation for run loop pumping
if(APPLE AND DEFINED USE_RUST_EVENTS)
    target_link_libraries(bridge "-framework CoreFoundation")
endif()