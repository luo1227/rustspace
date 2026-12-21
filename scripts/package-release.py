"""Sign the single-file desktop update feed. Requires OpenSSL 3+, Python 3.11+."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "desktop/Cargo.toml").read_text())["package"]["version"]
if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", version):
    raise SystemExit("Only stable versions can be signed")
if tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"] != version:
    raise SystemExit("Core and desktop versions differ")
out = root / "dist" / ("v" + version)
key = Path(os.environ.get("RUSTSPACE_SIGNING_KEY", Path.home()/".config/rustspace/release-ed25519.pem")).resolve()
if key.is_relative_to(root) or (os.name == "posix" and key.stat().st_mode & 0o077):
    raise SystemExit("Keep the private key outside the repository, readable only by the owner")
public = subprocess.check_output(["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"])
if public != bytes.fromhex("302a300506032b6570032100") + (root/"crates/update/src/release.pub").read_bytes():
    raise SystemExit("Wrong signing key")
assets = {}
for name, magic in [
    ("RustSpace-macOS-arm64", b"\xcf\xfa\xed\xfe"),
    ("RustSpace-Windows-x64.exe", b"MZ"),
    ("RustSpace-Linux-x64", b"\x7fELF"),
]:
    data = (out / name).read_bytes()
    if not data.startswith(magic) or len(data) > 64 * 1024 * 1024:
        raise SystemExit("Invalid executable: " + name)
    if any(token in data for token in [str(Path.home()).encode(), str(root).encode(), b"/private/var/folders/"]):
        raise SystemExit("Unmapped build path: " + name)
    assets[name] = {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()}
payload = json.dumps(dict(project="luo1227/rustspace", channel="stable", version=version, files=assets),
                     sort_keys=True, separators=(",", ":"))
with tempfile.TemporaryDirectory() as work:
    message = Path(work) / "manifest.json"
    message.write_bytes(payload.encode())
    sig = subprocess.check_output(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", key, "-in", message])
    if len(sig) != 64:
        raise SystemExit("Unexpected Ed25519 signature length")
    pub = Path(work) / "public.der"
    pub.write_bytes(public)
    signed = Path(work) / "manifest.sig"
    signed.write_bytes(sig)
    subprocess.run(["openssl","pkeyutl","-verify","-rawin","-pubin","-keyform","DER",
                    "-inkey",pub,"-sigfile",signed,"-in",message],check=True)
(out/"update.json").write_bytes(json.dumps(dict(payload=payload, signature=sig.hex()), indent=2).encode()+b"\n")
with (out / "SHA256SUMS").open("w", encoding="ascii", newline="\n") as checks:
    for name in [*assets, "update.json"]:
        digest = hashlib.sha256((out / name).read_bytes()).hexdigest()
        print(f"{digest}  {name}", file=checks)
        print(name, (out / name).stat().st_size)
