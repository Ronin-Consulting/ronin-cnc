# Phase 1: Rust Platform Layer - Incremental Implementation Plan

## Goal
Replace the SDL2 platform layer with a modern Rust implementation while keeping all C++ game logic intact. The game should remain playable after each sub-phase.

## Architecture Target (Option C)

```
┌─────────────────────────────────────────────────────────────┐
│                    Rust Platform Layer                       │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐          │
│  │   winit     │  │    wgpu     │  │    cpal     │          │
│  │  (window)   │  │  (graphics) │  │   (audio)   │          │
│  └─────────────┘  └─────────────┘  └─────────────┘          │
│         │                │                │                  │
│         └────────────────┴────────────────┘                  │
│                          │                                   │
│                    FFI Boundary                              │
│                          │                                   │
└──────────────────────────┼───────────────────────────────────┘
                           │
┌──────────────────────────┼───────────────────────────────────┐
│                    C++ Game Code                             │
│  ┌─────────────────────────────────────────────────────┐    │
│  │  RA (Red Alert)                                     │    │
│  │  - Game logic, AI, pathfinding                      │    │
│  │  - Sprite rendering (to 8-bit buffer)               │    │
│  │  - MIX file handling                                │    │
│  │  - Networking                                       │    │
│  └─────────────────────────────────────────────────────┘    │
└──────────────────────────────────────────────────────────────┘
```

## Sub-Phases Overview

| Sub-Phase | Description | Testable Outcome |
|-----------|-------------|------------------|
| [1.1](PHASE1.1-RUST-PROJECT-SETUP.md) | Rust project setup alongside C++ | `cargo build` works |
| [1.2](PHASE1.2-RUST-ENTRY-POINT.md) | Rust main() calls C++ game | Game launches from Rust |
| [1.3](PHASE1.3-RUST-WINDOW.md) | Rust window (winit) with SDL rendering | Native macOS window |
| [1.4](PHASE1.4-RUST-EVENT-LOOP.md) | Rust event loop, events to C++ | Input still works |
| [1.5](PHASE1.5-RUST-GRAPHICS.md) | Rust graphics (wgpu/Metal) | Game renders via Metal |
| [1.6](PHASE1.6-RUST-AUDIO.md) | Rust audio (cpal) | Sound/music works |
| [1.7](PHASE1.7-INTEGRATION.md) | Full integration, remove SDL | Clean Rust platform |

## Dependency Graph

```
1.1 Rust Project Setup
 │
 ▼
1.2 Rust Entry Point
 │
 ▼
1.3 Rust Window (winit)
 │
 ├─────────────────┐
 ▼                 ▼
1.4 Event Loop    1.5 Graphics (wgpu)
 │                 │
 │                 │
 └────────┬────────┘
          │
          ▼
       1.6 Audio (cpal)
          │
          ▼
       1.7 Integration
```

## Key Principles

1. **Always Testable**: Game must work after each sub-phase
2. **Incremental**: Each phase builds on the previous
3. **Reversible**: Can stop at any phase with a working game
4. **No Game Logic Changes**: Only platform layer changes

## Estimated Timeline

| Sub-Phase | Effort | Cumulative |
|-----------|--------|------------|
| 1.1 | 2-3 days | 2-3 days |
| 1.2 | 3-5 days | 1-1.5 weeks |
| 1.3 | 1-2 weeks | 2-3 weeks |
| 1.4 | 1 week | 3-4 weeks |
| 1.5 | 2-3 weeks | 6-7 weeks |
| 1.6 | 1-2 weeks | 7-9 weeks |
| 1.7 | 1 week | 8-10 weeks |

**Total: ~2-3 months** (working part-time)

## Success Criteria

After all sub-phases complete:
- [ ] Game builds with `cargo build`
- [ ] No SDL2 dependency
- [ ] Native macOS window with proper lifecycle
- [ ] Metal rendering backend
- [ ] Modern audio via cpal
- [ ] RA works
- [ ] Performance equal or better than SDL version

## Files That Will Change

### New Rust Files (to create)
```
src/
├── lib.rs              # Rust library root
├── main.rs             # Entry point
├── platform/
│   ├── mod.rs
│   ├── window.rs       # winit wrapper
│   ├── graphics.rs     # wgpu wrapper
│   ├── audio.rs        # cpal wrapper
│   └── input.rs        # Input handling
├── ffi/
│   ├── mod.rs
│   └── game.rs         # C++ FFI bindings
└── util/
    ├── mod.rs
    └── logging.rs      # tracing setup
```

### C++ Files to Modify
```
BRIDGE/
├── window.cpp          # Replace SDL calls with Rust FFI
├── drawbuff.cpp        # Replace SDL rendering with Rust FFI
├── audio.cpp           # Replace SDL audio with Rust FFI
└── keyboard.cpp        # Replace SDL input with Rust FFI

CODE/
└── compatstubs.cpp     # Update to use Rust platform
```

### Build System Changes
```
Cargo.toml              # New: Rust build config
build.rs                # New: C++ compilation from Cargo
CMakeLists.txt          # Modify: build as library, not executable
```

## Getting Started

Begin with [Phase 1.1: Rust Project Setup](PHASE1.1-RUST-PROJECT-SETUP.md)
