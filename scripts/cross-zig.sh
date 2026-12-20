#!/bin/sh
# Cross-build the two x86_64 desktop binaries on an Apple Silicon host.
set -eu
cd "$(dirname "$0")/.."
rustup target add x86_64-unknown-linux-gnu x86_64-pc-windows-gnu
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' desktop/Cargo.toml | head -1)
out="dist/v$version"
mkdir -p "$out"
tools="$PWD/.work/cross-tools"
mkdir -p "$tools"
[ -x "$tools/zig-tools/ziglang/zig" ] || uv pip install --target "$tools/zig-tools" ziglang==0.14.1
"$tools/zig-tools/ziglang/zig" dlltool -m i386:x86-64 \
    -d "$tools/zig-tools/ziglang/lib/libc/mingw/lib-common/api-ms-win-core-synch-l1-2-0.def" \
    -l "$tools/libsynch.a"
cat > "$tools/x86_64-w64-mingw32-dlltool" <<'TOOL'
#!/bin/sh
exec "$(dirname "$0")/zig-tools/ziglang/zig" dlltool "$@"
TOOL
cat > "$tools/zig-linux" <<'TOOL'
#!/usr/bin/env python3
import pathlib,sys,os
zig=str(pathlib.Path(__file__).parent/"zig-tools/ziglang/zig")
args=[s for s in sys.argv[1:] if not s.startswith("--target=")]
os.execv(zig,[zig,"cc","-target","x86_64-linux-gnu.2.31","-fno-sanitize=all",*args])
TOOL
cp scripts/zig-win.py "$tools/zig-win"
chmod +x "$tools/x86_64-w64-mingw32-dlltool" "$tools/zig-linux" "$tools/zig-win"
cat > "$tools/zig-ar" <<'TOOL'
#!/bin/sh
exec "$(dirname "$0")/zig-tools/ziglang/zig" ar "$@"
TOOL
cat > "$tools/zig-win-cc" <<'TOOL'
#!/usr/bin/env python3
import pathlib,sys,os
zig=str(pathlib.Path(__file__).parent/"zig-tools/ziglang/zig")
args=[s for s in sys.argv[1:] if not s.startswith("--target=")]
os.execv(zig,[zig,"cc","-target","x86_64-windows-gnu","-fno-sanitize=all",*args])
TOOL
chmod +x "$tools/zig-ar" "$tools/zig-win-cc"
export CC_x86_64_unknown_linux_gnu="$tools/zig-linux" AR_x86_64_unknown_linux_gnu="$tools/zig-ar"
export CC_x86_64_pc_windows_gnu="$tools/zig-win-cc" AR_x86_64_pc_windows_gnu="$tools/zig-ar"
export PATH="$tools:$PATH"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$tools/zig-linux"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$tools/zig-win"
scripts/desktop-cargo.sh build --locked --release --target x86_64-unknown-linux-gnu --target x86_64-pc-windows-gnu
cp desktop/target/x86_64-unknown-linux-gnu/release/rustspace "$out/RustSpace-Linux-x64"
cp desktop/target/x86_64-pc-windows-gnu/release/rustspace.exe "$out/RustSpace-Windows-x64.exe"
