#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_DIR="$ROOT/dist/Block98Studio.app"

mkdir -p "$ROOT/assets"
if [[ ! -f "$ROOT/assets/AppIcon.icns" ]]; then
  echo "==> Generating AppIcon.icns..."
  swift "$ROOT/scripts/generate_icon.swift" "$ROOT/assets"
fi

echo "==> Building Rust release artifacts..."
cargo build --manifest-path "$ROOT/rust/Cargo.toml" --workspace --release

echo "==> Building SwiftUI macOS release binary..."
swift build --package-path "$ROOT/macos" -c release

BIN_PATH="$(swift build --package-path "$ROOT/macos" -c release --show-bin-path)/Block98Studio"
if [[ ! -x "$BIN_PATH" ]]; then
  echo "error: built binary not found at $BIN_PATH" >&2
  exit 1
fi

rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/Block98Studio"
cp "$ROOT/rust/target/release/Block98Driver" "$APP_DIR/Contents/MacOS/Block98Driver"
cp "$ROOT/rust/target/release/block98-cli" "$APP_DIR/Contents/MacOS/block98-cli"
strip "$APP_DIR/Contents/MacOS/Block98Driver"
strip "$APP_DIR/Contents/MacOS/block98-cli"
if [[ -f "$ROOT/assets/AppIcon.icns" ]]; then
  cp "$ROOT/assets/AppIcon.icns" "$APP_DIR/Contents/Resources/AppIcon.icns"
fi

cat > "$APP_DIR/Contents/Info.plist" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>vi</string>
    <key>CFBundleLocalizations</key>
    <array>
        <string>en</string>
        <string>vi</string>
        <string>zh-Hans</string>
    </array>
    <key>CFBundleExecutable</key>
    <string>Block98Studio</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>com.lofree.block98studio</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Block98Studio</string>
    <key>CFBundleDisplayName</key>
    <string>Lofree Block 98 Studio</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>NSBluetoothAlwaysUsageDescription</key>
    <string>Đọc mức pin BLE GATT (0x180F) và thông tin phần cứng bàn phím Lofree Block 98 qua Bluetooth.</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

SIGN_IDENTITY="-"
if VALID_SHA="$(security find-identity -v -p codesigning 2>/dev/null | awk '/Apple Development:/ && !/REVOKED/ {print $2; exit}')"; then
  if [[ -n "$VALID_SHA" ]]; then
    SIGN_IDENTITY="$VALID_SHA"
  fi
fi

echo "==> Signing app bundle (identity: $SIGN_IDENTITY)..."
codesign --force --deep --sign "$SIGN_IDENTITY" "$APP_DIR"

if [[ -x /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister ]]; then
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP_DIR" >/dev/null 2>&1 || true
fi

ARCH="$(uname -m)"
ZIP_PATH="$ROOT/dist/Block98Studio-v0.1.0-macOS-${ARCH}.zip"
rm -f "$ZIP_PATH"
ditto -c -k --sequesterRsrc --keepParent "$APP_DIR" "$ZIP_PATH"

echo "==> Packaged $APP_DIR"
echo "==> Release archive: $ZIP_PATH"
