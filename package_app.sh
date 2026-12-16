#!/bin/bash
# Builds Agon.app: one native macOS app containing both `agon` (the game window
# and embedded MCP server on http://127.0.0.1:7878/mcp) and `agon-stdio` (the
# stdio bridge for Claude Desktop and local MCP hosts).
#
# Usage:
#     ./package_app.sh                 # -> ./dist/Agon.app
#     ./package_app.sh /Applications   # -> /Applications/Agon.app
#     PUBLIC=1 ZIP=1 ./package_app.sh  # -> clean public build + zip archives in ./dist

set -euo pipefail
cd "$(dirname "$0")"

DEST="${1:-$PWD/dist}"
mkdir -p "$DEST"
APP="$DEST/Agon.app"
VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
BUILD_NUM="$(date -u +%Y%m%d.%H%M)"
ARCH="$(uname -m)"

# PUBLIC=1 builds in a dedicated target folder and strips local filesystem
# paths from panic strings so no machine-specific paths leak into binaries.
TARGET="target"
if [ "${PUBLIC:-0}" = "1" ]; then
    TARGET="target/public"
    US=$'\x1f'
    export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME/.cargo/registry/src=/cargo${US}--remap-path-prefix=$HOME/.rustup=/rustup${US}--remap-path-prefix=$PWD=/agon"
fi

echo "Building Agon $VERSION ($ARCH)..."
CARGO_TARGET_DIR="$TARGET" cargo build --release -p agon --bin agon --bin agon-stdio

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$TARGET/release/agon" "$APP/Contents/MacOS/agon"
cp "$TARGET/release/agon-stdio" "$APP/Contents/MacOS/agon-stdio"
cp art/icon/Agon.icns "$APP/Contents/Resources/Agon.icns"

chmod +x "$APP/Contents/MacOS/agon" "$APP/Contents/MacOS/agon-stdio"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDisplayName</key>
	<string>Agon</string>
	<key>CFBundleExecutable</key>
	<string>agon</string>
	<key>CFBundleIconFile</key>
	<string>Agon</string>
	<key>CFBundleIdentifier</key>
	<string>io.github.sagistiki.agon</string>
	<key>CFBundleName</key>
	<string>Agon</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$VERSION</string>
	<key>CFBundleVersion</key>
	<string>$BUILD_NUM</string>
	<key>LSMinimumSystemVersion</key>
	<string>13.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
EOF

# Ad-hoc signature so macOS launches cleanly without broken signature metadata.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
touch "$APP"

echo "Built $APP ($(du -sh "$APP" | cut -f1))"

if [ "${ZIP:-0}" = "1" ]; then
    VERSIONED_ZIP="$DEST/Agon-${VERSION}-macos-${ARCH}.zip"
    LATEST_ZIP="$DEST/Agon-macos-${ARCH}.zip"
    rm -f "$VERSIONED_ZIP" "$LATEST_ZIP"
    ditto -c -k --sequesterRsrc --keepParent "$APP" "$VERSIONED_ZIP"
    cp "$VERSIONED_ZIP" "$LATEST_ZIP"
    echo "Archived $VERSIONED_ZIP ($(du -sh "$VERSIONED_ZIP" | cut -f1))"
    echo "Aliased  $LATEST_ZIP"
fi
