#!/bin/sh
# Cross-build the two x86_64 desktop binaries on an Apple Silicon host.
set -eu
cd "$(dirname "$0")/.."
rustup target add x86_64-unknown-linux-gnu x86_64-pc-windows-gnu
mkdir -p dist
tools="$(mktemp -d)"
trap 'rm -r -- "$tools"' EXIT
uv pip install --target "$tools/zig-tools" ziglang==0.14.1
"$tools/zig-tools/ziglang/zig" dlltool -m i386:x86-64 \
    -d "$tools/zig-tools/ziglang/lib/libc/mingw/lib-common/api-ms-win-core-synch-l1-2-0.def" \
    -l "$tools/libsynch.a"
cat > "$tools/x86_64-w64-mingw32-dlltool" <<'TOOL'
#!/bin/sh
exec "$(dirname "$0")/zig-tools/ziglang/zig" dlltool "$@"
TOOL
cat > "$tools/zig-linux" <<'TOOL'
#!/bin/sh
exec "$(dirname "$0")/zig-tools/ziglang/zig" cc -target x86_64-linux-gnu.2.31 -fno-sanitize=all "$@"
TOOL
cp scripts/zig-win.py "$tools/zig-win"
chmod +x "$tools/x86_64-w64-mingw32-dlltool" "$tools/zig-linux" "$tools/zig-win"
export PATH="$tools:$PATH"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$tools/zig-linux"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$tools/zig-win"
scripts/desktop-cargo.sh build --locked --release --target x86_64-unknown-linux-gnu --target x86_64-pc-windows-gnu
cp desktop/target/x86_64-unknown-linux-gnu/release/rustspace dist/RustSpace-linux-x86_64
cp desktop/target/x86_64-pc-windows-gnu/release/rustspace.exe dist/RustSpace-windows-x86_64.exe
