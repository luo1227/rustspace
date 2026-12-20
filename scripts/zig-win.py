#!/usr/bin/env python3
"""Translate rustc's MinGW linker options to the Zig 0.14.1 toolchain."""
import os
import pathlib
import subprocess
import sys

base = pathlib.Path(__file__).resolve().parent
cargo = pathlib.Path(os.getenv("CARGO_HOME", pathlib.Path.home() / ".cargo"))
lib = next((cargo / "registry/src").glob("*/windows_x86_64_gnu-0.52.6/lib/libwindows.0.52.0.a"))
# Zig supplies the CRT, compiler builtins and libunwind. Keep import libraries static.
skip = {
    "-lmsvcrt", "-lgcc", "-lgcc_eh", "-l:libpthread.a", "-lmingwex", "-lmingw32",
    "-nodefaultlibs", "-Wl,--disable-auto-image-base", "-Wl,-Bdynamic", "-Wl,-Bstatic",
}
rewrite = {"-lwindows.0.52.0": str(lib), "-lsynchronization": str(base / "libsynch.a")}
args = [rewrite.get(arg, arg) for arg in sys.argv[1:] if arg not in skip]
sys.exit(subprocess.call([
    str(base / "zig-tools/ziglang/zig"), "cc", "-target", "x86_64-windows-gnu",
    "-fno-sanitize=all", "-lunwind", *args,
]))
