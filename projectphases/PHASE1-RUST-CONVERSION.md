# Phase 1: Rust Conversion

## Overview
Convert the existing C++ codebase to Rust where it makes sense, prioritizing safety, maintainability, and modern tooling.

## Current State Assessment

### Codebase Size
- ~900,000+ lines of C++ code
- Game target: Red Alert (RA)
- Shared libraries: VQ video, WIN32LIB

### Key Components
| Component | Location | Complexity | Priority |
|-----------|----------|------------|----------|
| Game Logic | CODE/ | High | Medium |
| MIX File Handling | CODE/mixfile.cpp | Medium | High |
| Network/Multiplayer | CODE/ipx*, CODE/null* | High | Low |
| Video Playback | WINVQ/ | Medium | Medium |

## Conversion Strategy

### Option A: Incremental FFI Approach (Recommended)
1. Keep C++ core running
2. Create Rust wrapper libraries via FFI
3. Gradually replace C++ modules with Rust implementations
4. Allows continuous testing throughout conversion

### Option B: Full Rewrite
1. Rewrite entire engine in Rust
2. Higher risk, longer timeline
3. Cleaner final architecture

### Option C: Hybrid Approach
1. Rewrite critical/complex systems in Rust
2. Keep stable C++ code via FFI bindings
3. Balance between safety and effort

## Recommended Conversion Order

### Stage 1: Foundation (Weeks 1-4)
- [ ] Set up Rust project structure alongside C++
- [ ] Create build system integration (Cargo + CMake)
- [ ] Implement MIX file reader in Rust (isolated, testable)
- [ ] Create FFI bindings for Rust MIX reader

### Stage 2: Data Layer (Weeks 5-8)
- [ ] INI file parser in Rust
- [ ] Game data structures (units, buildings, terrain)
- [ ] String table handling
- [ ] Save/Load game format

### Stage 3: Core Systems (Weeks 9-16)
- [ ] Game state management
- [ ] Map/terrain handling
- [ ] Pathfinding algorithms
- [ ] Unit AI logic

### Stage 4: Platform Layer (Weeks 17-24)
- [ ] SDL2 abstraction layer in Rust
- [ ] Audio system (consider rodio or cpal)
- [ ] Input handling
- [ ] Rendering pipeline

### Stage 5: Game Logic (Weeks 25-40)
- [ ] Combat system
- [ ] Building/production
- [ ] Resource harvesting
- [ ] Campaign/mission logic

## Rust Crate Dependencies (Proposed)

```toml
[dependencies]
# Core
thiserror = "1.0"       # Error handling
anyhow = "1.0"          # Error propagation
log = "0.4"             # Logging facade
env_logger = "0.10"     # Logger implementation

# Data formats
serde = { version = "1.0", features = ["derive"] }
bincode = "1.3"         # Binary serialization
nom = "7.0"             # Parser combinators (for MIX files)

# Graphics/Audio
sdl2 = "0.35"           # SDL2 bindings
rodio = "0.17"          # Audio playback

# Utilities
bitflags = "2.0"        # Bit flags (house types, etc.)
arrayvec = "0.7"        # Stack-allocated vectors
```

## Technical Challenges

### 1. Global State
- C++ code uses many global variables
- Rust prefers explicit state passing
- Solution: Create GameState struct, pass references

### 2. Raw Pointers
- C++ uses raw pointers extensively
- Need careful conversion to Rust ownership model
- Consider using `Rc<RefCell<T>>` for shared mutable state

### 3. C++ Inheritance
- Heavy use of class hierarchies (ObjectClass, TechnoClass, etc.)
- Rust uses composition over inheritance
- Solution: Use traits and enums

### 4. Memory Layout
- Some code depends on specific memory layouts
- Use `#[repr(C)]` for FFI compatibility
- Validate with tests

## Testing Strategy

### Unit Tests
- Each Rust module should have comprehensive tests
- Test data parsing independently
- Mock game state for logic tests

### Integration Tests
- FFI boundary tests
- Save/load round-trip tests
- Compare Rust output with C++ output

### Regression Tests
- Record game replays
- Verify deterministic behavior
- Compare frame-by-frame state

## Success Metrics

1. **Code Coverage**: >80% for new Rust code
2. **Performance**: No regression from C++ version
3. **Memory Safety**: Zero unsafe blocks outside FFI
4. **Compatibility**: Existing save games work

## Risks and Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Scope creep | High | Strict phase gates |
| Performance regression | Medium | Continuous benchmarking |
| FFI complexity | Medium | Minimize boundary crossings |
| Loss of contributors | Low | Good documentation |

## Open Questions

1. What's the minimum viable Rust percentage for Phase 1 completion?
2. Do we maintain C++ compatibility or break it?
3. License considerations for Rust dependencies?

## References

- [Rust FFI Guide](https://doc.rust-lang.org/nomicon/ffi.html)
- [cbindgen](https://github.com/eqrion/cbindgen) - Generate C headers from Rust
- [cxx](https://github.com/dtolnay/cxx) - Safe C++/Rust interop
- [OpenRA](https://github.com/OpenRA/OpenRA) - C# reimplementation (architecture reference)
