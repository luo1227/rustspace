"""Add the optional Skill and film to an already signed desktop release."""

import hashlib
import shutil
import tomllib
import zipfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"][
    "version"
]
out = root / "dist" / f"v{version}"
checks = out / "SHA256SUMS"
lines = checks.read_text().splitlines()
for line in lines:
    digest, name = line.split()
    if name.startswith("RustSpace-") or name == "update.json":
        assert hashlib.sha256((out / name).read_bytes()).hexdigest() == digest, name
movie = out / "RustSpace.mp4"
skill = out / "rustspace-skill.zip"
shutil.copyfile(root / "docs/media" / movie.name, movie)
with zipfile.ZipFile(skill, "w", zipfile.ZIP_DEFLATED) as archive:
    archive.write(root / "skills/rustspace/SKILL.md", "rustspace/SKILL.md")
for path in (movie, skill):
    lines = [s for s in lines if s.split()[1] != path.name]
    lines.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")
checks.write_text("\n".join(lines) + "\n", encoding="ascii", newline="\n")
