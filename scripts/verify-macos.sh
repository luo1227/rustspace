#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' desktop/Cargo.toml | head -1)
dir="dist/v$version"
app="$dir/RustSpace-macOS-arm64"
codesign --verify --strict "$app"
test "$("$app" --version)" = "RustSpace $version"
(cd "$dir" && shasum -a 256 -c SHA256SUMS)
python3 scripts/cargo-smoke.py "$app"
file "$app" "$dir/RustSpace-Linux-x64" "$dir/RustSpace-Windows-x64.exe"
otool -L "$app"
xcrun llvm-objdump -p "$dir/RustSpace-Windows-x64.exe" | grep -E 'Windows GUI|DLL Name'
xcrun llvm-objdump -p "$dir/RustSpace-Linux-x64" | grep NEEDED
