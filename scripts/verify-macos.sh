#!/bin/sh
# Read-only benchmark plus smoke tests on a temporary Cargo package.
set -eu
cd "$(dirname "$0")/.."
app=dist/RustSpace.app/Contents/MacOS/RustSpace
out=dist/checks
mkdir -p "$out"
export RUSTSPACE_HOME="$(mktemp -d)"
trap 'rm -f "$RUSTSPACE_HOME/instance.lock"; rmdir "$RUSTSPACE_HOME"' EXIT
codesign --verify --deep --strict dist/RustSpace.app
plutil -lint dist/RustSpace.app/Contents/Info.plist
unzip -tq "dist/RustSpace-macOS-$(uname -m).zip"
python3 scripts/cargo-smoke.py "$app" >"$out/smoke.log" 2>&1
grep 'PASS:' "$out/smoke.log"
for mode in scan bench-ui bench-window; do
    /usr/bin/time -l "$app" "--$mode" .. >"$out/$mode.out" 2>"$out/$mode.time"
    echo "$mode"
    grep -E 'real |resident set size|peak memory footprint' "$out/$mode.time"
done
head -2 "$out/scan.out"
file "$app" dist/RustSpace-linux-x86_64 dist/RustSpace-windows-x86_64.exe
xcrun llvm-objdump -p dist/RustSpace-windows-x86_64.exe > "$out/pe.txt"
grep 'Windows GUI' "$out/pe.txt"
xcrun llvm-objdump -p dist/RustSpace-linux-x86_64 > "$out/elf.txt"
grep NEEDED "$out/elf.txt"
