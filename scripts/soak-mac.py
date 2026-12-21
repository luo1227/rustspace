"""Cycle eight native pages for 36 seconds with an isolated synthetic project list."""

import argparse
import json
import os
import pathlib
import statistics
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("app", type=pathlib.Path)
parser.add_argument("--projects", type=int, default=0)
args = parser.parse_args()
if args.projects < 0:
    parser.error("Project count must be non-negative")

with tempfile.TemporaryDirectory() as tmp:
    root = pathlib.Path(tmp)
    projects = root / "projects"
    projects.mkdir()
    env = dict(
        os.environ,
        RUSTSPACE_HOME=str(root / "prefs"),
        CARGO_HOME=str(root / "cargo"),
        RUSTUP_HOME=str(root / "rustup"),
    )
    prefs = {
        "roots": [str(projects)],
        "auto": False,
        "visual": {"follow": True, "accent": True},
    }
    (root / "prefs").mkdir()
    (root / "prefs/settings.json").write_text(json.dumps(prefs))
    for i in range(args.projects):
        project = projects / f"demo-{i:04}"
        debug = project / "target/debug"
        debug.mkdir(parents=True)
        (project / "Cargo.toml").write_text(
            f"[package]\nname='demo-{i:04}'\nversion='0.1.0'\n"
        )
        (debug.parent / "CACHEDIR.TAG").write_text(
            "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo"
        )
        (debug / "demo").write_bytes(b"x" * 4096)
    report = subprocess.check_output(
        [args.app, "--lang", "en", "--scan", projects], env=env, text=True
    )
    print(report.splitlines()[0], flush=True)
    assert report.startswith(f"Projects {args.projects} ")
    helper = root / "footprint"
    subprocess.run(
        ["cc", "-O2", pathlib.Path(__file__).with_name("footprint.c"), "-o", helper],
        check=True,
    )
    samples = []
    start = time.monotonic()
    with subprocess.Popen(
        [args.app, "--bench-refresh", projects, "36"],
        env=env,
        stdout=subprocess.PIPE,
        text=True,
    ) as proc:
        for second in range(2, 36, 4):
            time.sleep(max(0, second - (time.monotonic() - start)))
            sample = subprocess.check_output([helper, str(proc.pid)], text=True)
            print(second, "s", sample.strip(), flush=True)
            samples.append(float(sample.split("=")[1].split()[0]))
        output, _ = proc.communicate(timeout=12)
        assert proc.returncode == 0 and "native frames=" in output
        print(output.strip())
    print(f"Physical footprint median {statistics.median(samples):.2f} MiB")
