"""Assemble desktop release archives, check paths and compute SHA-256 digests."""
import hashlib
import io
from pathlib import Path
import shutil
import tarfile
import zipfile

root = Path(__file__).resolve().parents[1]
dist = root / "dist"
out = dist / "release"
out.mkdir(parents=True, exist_ok=True)
names = ["LICENSE", "THIRD_PARTY_NOTICES.txt", "README.md"]
mac = "RustSpace-macOS-arm64.zip"
windows = "RustSpace-Windows-x64.zip"
linux = "RustSpace-Linux-x64.tar.gz"
movie = "RustSpace.mp4"
macbin = dist / "RustSpace.app/Contents/MacOS/RustSpace"
winbin = dist / "RustSpace-windows-x86_64.exe"
linbin = dist / "RustSpace-linux-x86_64"
for path in [macbin, winbin, linbin]:
    data = path.read_bytes()
    if any(value in data for value in (str(Path.home()).encode(), str(root).encode(), b"/private/var/folders/")):
        raise SystemExit(f"Unmapped build path in {path.name}")
shutil.copyfile(dist / mac, out / mac)
with zipfile.ZipFile(out / mac, "a", zipfile.ZIP_DEFLATED) as f:
    if f.read("RustSpace.app/Contents/MacOS/RustSpace") != macbin.read_bytes():
        raise SystemExit("Stale macOS archive")
    for name in names:
        f.write(root / name, name)
with zipfile.ZipFile(out / windows, "w", zipfile.ZIP_DEFLATED) as f:
    f.write(winbin, "RustSpace/RustSpace.exe")
    for name in names:
        f.write(root / name, "RustSpace/" + name)
with tarfile.open(out / linux, "w:gz") as f:
    for name in ["rustspace", *names]:
        data = (linbin if name == "rustspace" else root / name).read_bytes()
        info = tarfile.TarInfo("RustSpace/" + name)
        info.size = len(data)
        info.mode = 0o755 if name == "rustspace" else 0o644
        f.addfile(info, io.BytesIO(data))
shutil.copyfile(root / "docs/media" / movie, out / movie)
with (out / "SHA256SUMS").open("w", encoding="ascii", newline="\n") as checks:
    for name in [mac, windows, linux, movie]:
        digest = hashlib.sha256((out / name).read_bytes()).hexdigest()
        print(f"{digest}  {name}", file=checks)
        print(name, (out / name).stat().st_size)
