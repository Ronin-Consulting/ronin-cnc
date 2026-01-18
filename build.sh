#!/bin/bash
#
# Clean, build, and bundle Ronin Red Alert for macOS
#

set -e  # Exit on error

echo "=== Cleaning build artifacts ==="
cargo clean

echo ""
echo "=== Building release ==="
cargo build --release

echo ""
echo "=== Creating macOS app bundle ==="
cargo bundle --release

BUNDLE_PATH="target/release/bundle/osx/Ronin Red Alert.app"

echo ""
echo "=== Ad-hoc code signing ==="
codesign --deep --force --sign - "$BUNDLE_PATH"

echo ""
echo "=== Verifying code signature ==="
codesign --verify --verbose "$BUNDLE_PATH"

echo ""
echo "=== Build complete! ==="
echo ""
echo "App bundle location:"
echo "  $BUNDLE_PATH"
echo ""
echo "To run locally:"
echo "  open \"$BUNDLE_PATH\""
echo ""
echo "To share with another developer:"
echo "  1. Zip:  ditto -c -k --keepParent \"$BUNDLE_PATH\" RoninRedAlert.zip"
echo "  2. Send the zip file"
echo "  3. Tell them to run: xattr -cr \"Ronin Red Alert.app\" before launching"
