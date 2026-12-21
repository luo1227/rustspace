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
            assert names == ["rustspace_scan", "rustspace_plan"] + (
                ["rustspace_clean"] if write else []
            )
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
