"""End-to-end JSON and stdio MCP tests. Only synthetic, disposable builds."""

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

app = Path(sys.argv[1]).resolve()


def cli(*args, ok=True):
    proc = subprocess.run(
        [app, "--json", *args], env=env, capture_output=True, check=False, timeout=20
    )
    assert (proc.returncode == 0) == ok, (args, proc.stderr, proc.stdout)
    return json.loads(proc.stdout)


def rpc(method, params=None, notify=False):
    msg = {"jsonrpc": "2.0", "method": method, "params": params or {}}
    if not notify:
        msg["id"] = 7
    server.stdin.write(json.dumps(msg) + "\n")
    server.stdin.flush()
    if notify:
        return None
    obj = json.loads(server.stdout.readline())
    assert obj["id"] == 7 and obj["jsonrpc"] == "2.0", obj
    return obj


def call(name, **args):
    return rpc("tools/call", {"name": "rustspace_" + name, "arguments": args})


def fixture(name):
    repo = folder / name
    inc = repo / "target/debug/incremental"
    inc.mkdir(parents=True)
    (repo / "Cargo.toml").write_text("[package]\nname='demo'\nversion='0.1.0'")
    (repo / "target/CACHEDIR.TAG").write_text(
        "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo"
    )
    (inc.parent / ".cargo-lock").touch()
    (inc / "data").write_bytes(b"x" * 16384)
    (repo / "target/keep.txt").write_text("preserve")
    for path in repo.rglob("*"):
        os.utime(path, (age, age))
    return repo


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp).resolve()
    folder = root / "projects"
    prefs = root / "prefs"
    prefs.mkdir()
    env = dict(
        os.environ,
        RUSTSPACE_HOME=str(prefs),
        CARGO_HOME=str(root / "cargo"),
        RUSTUP_HOME=str(root / "rustup"),
    )
    age = time.time() - 10 * 86400
    project = fixture("demo with space")
    protected = fixture("保留")
    config = prefs / "settings.json"
    config.write_text(json.dumps({"roots": [str(root)], "protect": [str(protected)]}))
    original = config.read_bytes()
    scan = cli("scan", folder)
    assert scan["project_count"] == 2 and scan["eligible_count"] == 1, scan
    assert sum(p["protected"] for p in scan["projects"]) == 1
    result = subprocess.run(
        [app, "--stream", folder], env=env, capture_output=True, check=True, timeout=20
    )
    events = [json.loads(line) for line in result.stdout.splitlines()]
    assert [e["type"] for e in events] == ["project", "project", "complete"]
    assert len({e["project"] for e in events[:-1]}) == 2
    assert events[-1]["project_count"] == 2
    assert sum(e["bytes"] for e in events[:-1]) == events[-1]["build_bytes"] == scan["build_bytes"]
    assert not events[-1]["read_errors"]
    rows = cli("plan", folder)["projects"]
    assert len(rows) == 1 and rows[0]["tier"] == "incremental"
    token = rows[0]["plan_id"]
    assert "error" in cli("clean", folder, token, ok=False)
    for write in (False, True):
        opts = ["--allow-clean"] if write else []
        with subprocess.Popen(
            [app, "--mcp", folder, *opts],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            encoding="utf-8",
            env=env,
        ) as server:
            assert "error" in rpc("tools/list")
            init = rpc(
                "initialize",
                {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": {"name": "smoke", "version": "1"},
                },
            )
            assert init["result"]["protocolVersion"] == "2025-11-25"
            rpc("notifications/initialized", notify=True)
            names = [t["name"] for t in rpc("tools/list")["result"]["tools"]]
            assert names == ["rustspace_scan", "rustspace_plan", "rustspace_files"] + (
                ["rustspace_clean"] if write else []
            )
            assert "error" in call("delete_file", confirm=True)
            assert call("files", project="../")["result"]["isError"]
            assert call("files", project=project.name, offset=-1)["result"]["isError"]
            assert call("files", project=project.name, kind="bad")["result"]["isError"]
            page = call("files", project=protected.name)["result"]["structuredContent"]
            assert page["files"] and all(not r["removable"] for r in page["files"])
            assert call("scan", root="..")["result"]["isError"]
            assert call("scan")["result"]["structuredContent"] == scan
            if write:
                assert call("clean", plan_id=token, confirm=True)["result"]["isError"]
            assert call("plan")["result"]["structuredContent"]["projects"] == rows
            if not write:
                assert "error" in call("clean", plan_id=token, confirm=True)
                assert original == config.read_bytes()
            else:
                assert call("clean", plan_id=token, confirm=False)["result"]["isError"]
                changed = project / "target/debug/incremental/changed"
                changed.write_bytes(b"x" * 8192)
                assert call("clean", plan_id=token, confirm=True)["result"]["isError"]
                assert changed.exists()
                os.utime(changed, (age, age))
                new = call("plan")["result"]["structuredContent"]["projects"][0]
                assert new["plan_id"] != token
                assert call("clean", plan_id=new["plan_id"], confirm=True)["result"][
                    "structuredContent"
                ]["cleaned"]
                assert call("clean", plan_id=new["plan_id"], confirm=True)["result"][
                    "isError"
                ]
            server.stdin.close()
            assert server.wait(timeout=10) == 0
    assert not (project / "target/debug/incremental").exists()
    assert (protected / "target/debug/incremental/data").exists()
    assert (project / "target/keep.txt").exists()
    assert cli("plan", folder)["eligible_count"] == 0
    other = fixture("cli")
    token = cli("plan", folder)["projects"][0]["plan_id"]
    assert "error" in cli("clean", other, token, "--confirm", ok=False)
    assert cli("clean", folder, token, "--confirm")["cleaned"]
    assert not (other / "target/debug/incremental").exists()
    assert json.loads(config.read_bytes())["roots"] == [str(root)]
    for n in range(21):
        fixture(f"page{n}")
    assert cli("plan", folder)["next_offset"] == 20
    assert len(cli("plan", folder, "20")["projects"]) == 1
    print(
        "PASS: JSON CLI and MCP scope, policy, protection, stale plans, authorization, cleanup and pagination"
    )

    # File permissions are independent of policy cleanup.
    media = project / "docs" / "demo.MP4"
    media.parent.mkdir()
    media.write_bytes(b"demo")
    twin = project / "demo.MP4"
    twin.write_bytes(b"demo")
    for n in range(22):
        (project / f"{n}.png").write_bytes(b"pic")
    assert cli("files", project, "image")["next_offset"] == 20
    assert len(cli("files", project, "image", "20")["files"]) == 2
    assert len(cli("files", project, "image", "all")["files"]) == 22
    row = cli("files", project, "video", "0", "DOCS")["files"][0]
    assert row["bytes"] == 4 and row["path"] == str(media.relative_to(project))
    args = ("delete-file", project, row["path"], row["file_id"])
    assert "error" in cli(*args, ok=False)
    media.write_bytes(b"new demo")
    assert "error" in cli(*args, "--confirm", ok=False)
    assert media.exists() and twin.exists()
    with subprocess.Popen([app, "--mcp", folder, "--allow-delete-file"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding="utf-8", env=env) as server:
        rpc("initialize", {"protocolVersion": "2025-11-25"})
        names = [t["name"] for t in rpc("tools/list")["result"]["tools"]]
        assert "rustspace_delete_file" in names and "rustspace_clean" not in names
        def preview():
            return call("files", project=project.name, kind="video", query="docs")["result"]["structuredContent"]["files"][0]
        row = preview()
        params = dict(project=project.name, path=row["path"], file_id=row["file_id"], confirm=True)
        for change in [dict(confirm=False), dict(project=other.name), dict(path=twin.name), dict(file_id="stale")]:
            assert call("delete_file", **(params | change))["result"]["isError"]
        call("files", project=project.name, kind="image")
        assert call("delete_file", **params)["result"]["isError"]
        assert preview() == row
        assert call("delete_file", **params)["result"]["structuredContent"]["deleted"]
        assert call("delete_file", **params)["result"]["isError"]
        assert not media.exists() and twin.is_file() and media.parent.is_dir()
        server.stdin.close()
        assert server.wait(timeout=10) == 0
    row = cli("files", project, "video")["files"][0]
    assert cli("delete-file", project, row["path"], row["file_id"], "--confirm")["deleted"]
    assert not twin.exists() and (project / "0.png").is_file()
    print("PASS: file inspection, pagination, independent grants, stale previews and single-file deletion")

    # Time to first completed project and full read with an isolated cache.
    batch = root / "stream"
    for i in range(96):
        repo = batch / f"project-{i:03}"
        files = repo / "target" / "build"
        files.mkdir(parents=True)
        (repo / "Cargo.toml").touch()
        for n in range(24):
            (files / f"item-{n}").write_bytes(b"x" * 4096)
    timings = []
    for _ in range(4):
        start = time.perf_counter()
        with subprocess.Popen(
            [app, "--stream", batch], env=env, stdout=subprocess.PIPE
        ) as child:
            first = json.loads(child.stdout.readline())
            latency = time.perf_counter() - start
            events = [first] + [json.loads(line) for line in child.stdout]
            assert child.wait(timeout=15) == 0
            timings.append((latency, time.perf_counter() - start))
        assert events[-1]["type"] == "complete" and not events[-1]["read_errors"]
        assert len(events) == 97 and events[-1]["project_count"] == 96
        assert all(row["type"] == "project" for row in events[:-1])
        assert len({row["project"] for row in events[:-1]}) == 96
        assert sum(row["bytes"] for row in events[:-1]) == events[-1]["build_bytes"]
    first_ms, total_ms = (sorted(col)[1] * 1000 for col in zip(*timings[1:]))
    print(f"PASS: 96 projects, 2304 files, median first {first_ms:.2f} ms, total {total_ms:.2f} ms")
