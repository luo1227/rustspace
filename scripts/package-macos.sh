#!/bin/sh
# Produce a standalone Mach-O executable. No bundle or adjacent resources.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' desktop/Cargo.toml | head -1)
test "$(uname -m)" = arm64
out="dist/v$version"
mkdir -p "$out"
scripts/desktop-cargo.sh build --locked --release
app="$out/RustSpace-macOS-arm64"
cp desktop/target/release/rustspace "$app"
chmod 755 "$app"
codesign --force -s - --identifier app.rustspace.desktop "$app"
codesign --verify --strict "$app"
"$app" --version
