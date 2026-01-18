# Phase 2: macOS Application Packaging

## Overview
Package Ronin Red Alert as a proper macOS application bundle (.app) that users can simply drag to their Applications folder and play.

## Goals
1. Single .app bundle containing everything needed to play
2. Proper macOS integration (dock icon, menu bar, etc.)
3. Easy distribution via DMG or direct download
4. Optional: Mac App Store distribution

## Current State

### Completed ✅
- **cargo-bundle integration**: `[package.metadata.bundle]` configured in Cargo.toml
- **App icon**: `resources/AppIcon.icns` generated (Red/black RA themed)
- **Bundle path resolution**: `src/platform/bundle.rs` with FFI exports
- **User data path**: `~/Library/Application Support/RoninRedAlert/` via `dirs` crate
- **C++ fallback**: `RA/startup.cpp` updated with FFI call to Rust path resolution
- **Working bundle**: Builds successfully via `cargo bundle --release --features wgpu-render,rust-audio`

### Bundle Location
```
target/release/bundle/osx/Ronin Red Alert.app  (~1.8GB with game data)
```

### Files Created/Modified
| File | Status | Description |
|------|--------|-------------|
| `Cargo.toml` | ✅ Modified | Added `dirs = "5.0"` and bundle config |
| `resources/AppIcon.icns` | ✅ Created | 33KB app icon |
| `src/platform/bundle.rs` | ✅ Created | Path resolution + FFI exports |
| `src/platform/mod.rs` | ✅ Modified | Added `pub mod bundle;` |
| `src/bin/ra.rs` | ✅ Modified | Calls `init_resource_path()` |
| `RA/startup.cpp` | ✅ Modified | FFI fallback for resource path |

## macOS App Bundle Structure

```
Ronin Red Alert.app/
├── Contents/
│   ├── Info.plist              # App metadata (auto-generated)
│   ├── MacOS/
│   │   └── ra                  # Main executable (~8MB)
│   └── Resources/
│       ├── AppIcon.icns        # Application icon (33KB)
│       └── gamedata/
│           └── ra/
│               ├── *.MIX       # MIX archives (~1.8GB)
│               └── REDALERT.INI
```

Note: No Frameworks directory needed - the binary links only to system frameworks (Metal, CoreAudio, Cocoa, etc.) which are pre-installed on all Macs.

## Implementation Tasks

### Stage 1: Basic App Bundle ✅ COMPLETE

- [x] Create Info.plist with proper keys
  ```xml
  CFBundleIdentifier: com.ronin.redalert
  CFBundleName: Ronin Red Alert
  CFBundleVersion: 1.0.0
  LSMinimumSystemVersion: 11.0
  CFBundleIconFile: AppIcon
  NSHighResolutionCapable: true
  ```

- [x] Create app icon (AppIcon.icns)
  - Generated programmatically (no redalert.ico in repo)
  - Red/black gradient with "RA" lettering
  - All required sizes: 16x16 through 1024x1024

- [x] Implement resource path resolution in Rust
  - `src/platform/bundle.rs` with `get_resource_path()` and `get_user_data_path()`
  - FFI exports: `rust_get_resource_path()` and `rust_get_user_data_path()`
  - `init_resource_path()` called from `main()` before C++ code runs

- [x] Configure cargo-bundle in Cargo.toml
  ```toml
  [package.metadata.bundle]
  name = "Ronin Red Alert"
  identifier = "com.ronin.redalert"
  icon = ["resources/AppIcon.icns"]
  version = "1.0.0"
  copyright = "Copyright 2025"
  category = "Game"
  short_description = "Command & Conquer Red Alert reimplementation"
  osx_minimum_system_version = "11.0"
  resources = ["gamedata/ra"]
  ```

- [x] Add `dirs` crate for user data path resolution

### Stage 2: Code Signing (Future)

- [ ] Obtain Apple Developer ID (if distributing outside App Store)
- [ ] Sign the application
  ```bash
  codesign --deep --force --verify --verbose \
    --sign "Developer ID Application: Your Name" \
    "Ronin Red Alert.app"
  ```
- [ ] Notarize for Gatekeeper
  ```bash
  xcrun notarytool submit RoninRedAlert.zip \
    --apple-id "your@email.com" \
    --team-id "TEAMID" \
    --password "app-specific-password"
  ```
- [ ] Staple the notarization ticket
  ```bash
  xcrun stapler staple "Ronin Red Alert.app"
  ```

### Stage 3: DMG Creation (Future)

- [ ] Create DMG disk image
  ```bash
  hdiutil create -volname "Ronin Red Alert" \
    -srcfolder "Ronin Red Alert.app" \
    -ov -format UDZO \
    RoninRedAlert.dmg
  ```
- [ ] Add background image and Applications symlink
- [ ] Sign the DMG

### Stage 4: Polish (Future)

- [ ] Add proper macOS menu bar
  - File menu (New Game, Load, Save, Quit)
  - Edit menu (standard shortcuts)
  - Window menu
  - Help menu

- [ ] Implement macOS-specific features
  - Dock icon badge for notifications
  - Touch Bar support (optional)
  - Full screen mode via green button

- [ ] Handle app lifecycle
  - Proper quit handling (Cmd+Q)
  - Window close behavior
  - Background/foreground transitions

## Build Commands

```bash
# Install cargo-bundle (one time)
cargo install cargo-bundle

# Build the .app bundle
cargo bundle --release --features wgpu-render,rust-audio

# Output location
target/release/bundle/osx/Ronin Red Alert.app

# Launch the app
open "target/release/bundle/osx/Ronin Red Alert.app"
```

## Resource Path Resolution (Implemented)

The Rust main function owns the entry point and drives the application. Resource path resolution is implemented in Rust and exposed to C++ via FFI:

```rust
// src/platform/bundle.rs (actual implementation)

/// Get the path to bundled resources (game data)
pub fn get_resource_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Ok(exe) = std::env::current_exe() {
            // exe is at: App.app/Contents/MacOS/ra
            // resources at: App.app/Contents/Resources/gamedata/ra
            if let Some(contents) = exe.parent().and_then(|p| p.parent()) {
                let resources = contents.join("Resources/gamedata/ra");
                if resources.exists() {
                    return resources;
                }
            }
        }
    }
    // Fallback to current directory (for development)
    PathBuf::from(".")
}

/// Initialize resource path by setting working directory
/// Called from main() before C++ code runs
pub fn init_resource_path() -> bool {
    let resource_path = get_resource_path();
    if resource_path != PathBuf::from(".") && resource_path.exists() {
        std::env::set_current_dir(&resource_path).is_ok()
    } else {
        false
    }
}
```

## User Data Location (Implemented)

Save games and configuration go to the standard macOS Application Support directory:

```rust
// src/platform/bundle.rs (actual implementation)

/// Get user data path for saves and config
/// ~/Library/Application Support/RoninRedAlert/
pub fn get_user_data_path() -> PathBuf {
    dirs::data_dir()
        .map(|p| p.join("RoninRedAlert"))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[no_mangle]
pub extern "C" fn rust_get_user_data_path(buffer: *mut c_char, buffer_len: usize) -> i32 {
    let path = get_user_data_path();
    std::fs::create_dir_all(&path).ok();
    // ... copy to buffer
}
```

## Testing Checklist

- [x] App bundle creates successfully
- [x] Bundle contains game data in Resources/gamedata/ra/
- [x] App icon is included (AppIcon.icns)
- [x] Info.plist has correct metadata
- [ ] App launches from Finder (requires testing)
- [ ] App launches from Dock
- [ ] App launches from Applications folder
- [x] App works when path contains spaces ("Ronin Red Alert.app")
- [ ] Game data loads correctly from bundle
- [ ] Save/Load works (writes to ~/Library/Application Support/)
- [ ] Audio plays correctly (cpal/CoreAudio)
- [ ] GPU rendering works (wgpu/Metal)
- [ ] Full screen mode works
- [ ] Cmd+Q quits properly
- [ ] App survives sleep/wake
- [ ] Works on macOS 11.0+ (Big Sur and later)
- [ ] Works on Apple Silicon (arm64)

## Distribution Options

### Option 1: Direct Download (Recommended Initially)
- Host DMG on GitHub Releases
- Users download and drag to Applications
- Requires notarization for Gatekeeper

### Option 2: Homebrew Cask
```ruby
cask "ronin-red-alert" do
  version "1.0.0"
  sha256 "..."
  url "https://github.com/.../releases/download/v#{version}/RoninRedAlert.dmg"
  name "Ronin Red Alert"
  homepage "https://github.com/..."
  app "Ronin Red Alert.app"
end
```

### Option 3: Mac App Store
- Requires sandbox compliance
- Game data bundling limitations
- Review process
- 30% revenue cut
- Probably not suitable for this project

## Estimated Timeline

| Task | Duration | Status |
|------|----------|--------|
| cargo-bundle setup | 1 day | ✅ Complete |
| Icon creation | 1 day | ✅ Complete |
| Resource path FFI | 2 days | ✅ Complete |
| Code signing | 2 days | ⏳ Future |
| DMG creation | 1 day | ⏳ Future |
| Testing | 2 days | 🔄 Partial |
| **Total** | **~1.5 weeks** | **Stage 1 Done** |

## Open Questions

1. **Game data licensing for distribution**
   - Users must provide their own MIX files from a legal copy of the game
   - Bundle could include a "drop your game files here" folder
   - Current approach: gamedata/ra/ is bundled if present during build

2. **Code signing costs**
   - Apple Developer Program: $99/year
   - Required for notarization (Gatekeeper approval)
   - Can use ad-hoc signing for development/testing

3. **Custom app icon**
   - Current icon is programmatically generated placeholder
   - A proper artist-designed icon would improve the experience
