#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
dest=dist/RustSpace.app/Contents
mkdir -p "$dest/MacOS" "$dest/Resources"
tmp="$(mktemp -d)"
trap 'rm -r -- "$tmp"' EXIT
swift scripts/icon.swift "$tmp/RustSpace.iconset"
iconutil --convert icns "$tmp/RustSpace.iconset" -o "$dest/Resources/RustSpace.icns"
scripts/desktop-cargo.sh build --locked --release
cp desktop/target/release/rustspace "$dest/MacOS/RustSpace"
cat > "$dest/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>RustSpace</string>
<key>CFBundleDisplayName</key><string>RustSpace</string>
<key>CFBundleIdentifier</key><string>app.rustspace.desktop</string>
<key>CFBundleExecutable</key><string>RustSpace</string>
<key>CFBundleIconFile</key><string>RustSpace</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
plutil -lint "$dest/Info.plist"
codesign --force -s - dist/RustSpace.app
codesign --verify --deep --strict dist/RustSpace.app
ditto -c -k --keepParent dist/RustSpace.app "dist/RustSpace-macOS-$(uname -m).zip"
