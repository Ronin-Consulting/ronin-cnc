# Phase 3: WebAssembly Browser Port

## Overview
Investigate and potentially implement a WebAssembly (WASM) version of Ronin Red Alert that can run in modern web browsers.

## Goals
1. Playable in modern browsers (Chrome, Firefox, Safari, Edge)
2. No installation required
3. Reasonable performance (playable frame rate)
4. Support for audio and input

## Feasibility Assessment

### Pros
- Wide accessibility (any device with a browser)
- No installation friction
- Easy updates (just refresh)
- Cross-platform by default

### Cons
- Performance overhead (~50-70% of native)
- Browser security restrictions
- Audio API limitations
- File system challenges
- Memory constraints

### Technical Viability: **MEDIUM-HIGH**

Similar games have been successfully ported:
- [OpenRA Web](https://github.com/nickmass/openra-web) - Proof of concept exists
- [DOSBox in browser](https://js-dos.com/) - Full DOS emulation works
- [Quake in WebAssembly](https://nickmass.github.io/nickmass/quake) - 3D game runs well

## Approach Options

### Option A: Emscripten (C++ → WASM)
**Recommended for initial investigation**

Compile existing C++ code directly to WebAssembly using Emscripten.

```bash
# Install Emscripten
git clone https://github.com/emscripten-core/emsdk.git
cd emsdk
./emsdk install latest
./emsdk activate latest
source ./emsdk_env.sh

# Compile
emcc main.cpp -o game.html \
  -s USE_SDL=2 \
  -s ALLOW_MEMORY_GROWTH=1 \
  --preload-file gamedata
```

**Pros:**
- Reuse existing C++ code
- SDL2 has Emscripten support built-in
- Faster path to working prototype

**Cons:**
- Debugging is harder
- Some C++ patterns don't translate well
- Emscripten quirks to work around

### Option B: Rust → WASM
If Phase 1 (Rust conversion) is complete, compile Rust directly to WASM.

```bash
# Add wasm target
rustup target add wasm32-unknown-unknown

# Build
cargo build --target wasm32-unknown-unknown --release

# Use wasm-bindgen for JS interop
wasm-bindgen target/wasm32-unknown-unknown/release/ronin_ra.wasm \
  --out-dir web --target web
```

**Pros:**
- Better WASM support in Rust ecosystem
- Smaller binary sizes
- Better tooling (wasm-pack, trunk)

**Cons:**
- Requires Phase 1 completion
- Longer timeline

### Option C: Hybrid Approach
Port critical game logic to Rust/WASM, use JS for browser integration.

## Technical Challenges

### 1. File System Access

**Problem:** Browsers don't have direct filesystem access.

**Solutions:**
- Preload game data into virtual filesystem (Emscripten MEMFS/IDBFS)
- Use IndexedDB for save games
- Fetch game data from server

```javascript
// Emscripten preload
Module.preRun.push(function() {
    FS.createPreloadedFile('/', 'REDALERT.MIX', 'data/REDALERT.MIX', true, false);
});
```

### 2. Audio

**Problem:** Web Audio API has restrictions (user interaction required).

**Solutions:**
- Wait for user click before initializing audio
- Use SDL2's Emscripten audio backend
- Consider Howler.js for audio management

```javascript
// Require user interaction
document.addEventListener('click', function() {
    if (audioContext.state === 'suspended') {
        audioContext.resume();
    }
}, { once: true });
```

### 3. Main Loop

**Problem:** Browsers use requestAnimationFrame, not infinite loops.

**Solutions:**
- Use Emscripten's `emscripten_set_main_loop()`
- Restructure game loop for async execution

```c
// Instead of: while(1) { game_loop(); }
// Use:
void main_loop() {
    // One frame of game logic
}

int main() {
    emscripten_set_main_loop(main_loop, 0, 1);
}
```

### 4. Memory

**Problem:** WASM has memory limits (initial 256MB, can grow).

**Solutions:**
- Enable memory growth: `-s ALLOW_MEMORY_GROWTH=1`
- Optimize asset loading
- Stream large assets

### 5. Input

**Problem:** Keyboard/mouse events work differently in browsers.

**Solutions:**
- SDL2 handles this via Emscripten backend
- May need custom handling for mobile touch
- Capture pointer for mouse lock

### 6. Networking (Multiplayer)

**Problem:** Raw sockets not available in browsers.

**Solutions:**
- WebSockets for multiplayer
- WebRTC for peer-to-peer
- May need to skip multiplayer for web version

## Implementation Plan

### Stage 1: Proof of Concept (Week 1-2)

- [ ] Set up Emscripten toolchain
- [ ] Create minimal CMakeLists.txt for Emscripten
- [ ] Compile SDL2 test program to WASM
- [ ] Verify basic rendering works
- [ ] Test audio playback

### Stage 2: Game Compilation (Week 3-4)

- [ ] Identify and fix Emscripten-incompatible code
- [ ] Replace filesystem calls with Emscripten FS
- [ ] Convert main loop to async model
- [ ] Bundle minimal game data

### Stage 3: Asset Pipeline (Week 5-6)

- [ ] Create asset packaging for web
- [ ] Implement progressive loading
- [ ] Add loading progress UI
- [ ] Optimize asset sizes (compress, convert)

### Stage 4: Browser Integration (Week 7-8)

- [ ] Create HTML shell template
- [ ] Add responsive canvas scaling
- [ ] Implement save/load via IndexedDB
- [ ] Add fullscreen support
- [ ] Handle browser resize events

### Stage 5: Polish & Optimization (Week 9-10)

- [ ] Profile and optimize performance
- [ ] Reduce WASM binary size
- [ ] Add mobile touch controls (optional)
- [ ] Test across browsers
- [ ] Create deployment pipeline

## Build Configuration

### CMakeLists.txt (Emscripten)
```cmake
if(EMSCRIPTEN)
    set(CMAKE_EXECUTABLE_SUFFIX ".html")

    set(EMSCRIPTEN_FLAGS
        "-s USE_SDL=2"
        "-s USE_SDL_MIXER=2"
        "-s ALLOW_MEMORY_GROWTH=1"
        "-s TOTAL_MEMORY=268435456"  # 256MB initial
        "-s WASM=1"
        "-s ASYNCIFY"
        "--preload-file ${CMAKE_SOURCE_DIR}/gamedata@/gamedata"
        "--shell-file ${CMAKE_SOURCE_DIR}/web/shell.html"
    )

    string(REPLACE ";" " " EMSCRIPTEN_FLAGS_STR "${EMSCRIPTEN_FLAGS}")
    set(CMAKE_EXE_LINKER_FLAGS "${CMAKE_EXE_LINKER_FLAGS} ${EMSCRIPTEN_FLAGS_STR}")
endif()
```

### HTML Shell Template
```html
<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>Ronin Red Alert</title>
    <style>
        body { margin: 0; background: #000; }
        #canvas {
            display: block;
            margin: auto;
            image-rendering: pixelated;
        }
        #loading {
            position: absolute;
            top: 50%; left: 50%;
            transform: translate(-50%, -50%);
            color: white;
            font-family: monospace;
        }
    </style>
</head>
<body>
    <div id="loading">Loading... <span id="progress">0%</span></div>
    <canvas id="canvas" oncontextmenu="event.preventDefault()"></canvas>
    <script>
        var Module = {
            canvas: document.getElementById('canvas'),
            setStatus: function(text) {
                document.getElementById('loading').textContent = text;
            },
            onRuntimeInitialized: function() {
                document.getElementById('loading').style.display = 'none';
            }
        };
    </script>
    {{{ SCRIPT }}}
</body>
</html>
```

## Performance Expectations

| Metric | Native | WebAssembly (Expected) |
|--------|--------|------------------------|
| CPU Performance | 100% | 50-80% |
| Memory Usage | ~100MB | ~150MB |
| Load Time | <1s | 5-15s (first load) |
| Frame Rate | 60 FPS | 30-60 FPS |

## Browser Compatibility

| Browser | Support | Notes |
|---------|---------|-------|
| Chrome 57+ | Full | Best performance |
| Firefox 52+ | Full | Good performance |
| Safari 11+ | Full | Some audio quirks |
| Edge 16+ | Full | Uses Chromium |
| Mobile Chrome | Partial | Touch controls needed |
| Mobile Safari | Partial | Memory constraints |

## Hosting Options

### Option 1: GitHub Pages (Free)
```bash
# Deploy to gh-pages branch
git subtree push --prefix web origin gh-pages
```

### Option 2: Static File Host
- Netlify
- Vercel
- Cloudflare Pages
- AWS S3 + CloudFront

### Option 3: Self-Hosted
- Any web server (nginx, Apache)
- Requires CORS headers for SharedArrayBuffer

## Required Headers for Threading
```
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

## Size Estimates

| Component | Size |
|-----------|------|
| WASM Binary | ~2-5 MB |
| Game Data | ~60 MB |
| JavaScript glue | ~100 KB |
| **Total** | **~65 MB** |

## Open Questions

1. Is 60 MB acceptable for initial load?
2. Should we support mobile browsers?
3. Do we need multiplayer in web version?
4. How do we handle game data licensing for web hosting?
5. Can we implement streaming asset loading?

## References

- [Emscripten Documentation](https://emscripten.org/docs/)
- [SDL2 Emscripten](https://wiki.libsdl.org/SDL2/README/emscripten)
- [WebAssembly.org](https://webassembly.org/)
- [DOSBox WASM Source](https://github.com/nickmass/nickmass)
- [Asyncify](https://emscripten.org/docs/porting/asyncify.html)

## Decision Point

**Recommended Initial Action:**
1. Spend 1-2 days on proof of concept with Emscripten
2. Get basic SDL2 window + audio working in browser
3. If successful, proceed with full port
4. If blocked, document issues and revisit after Phase 1 (Rust)

The web version should be considered a "nice to have" rather than a blocker for the project.
