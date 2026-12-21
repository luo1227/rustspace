# RustSpace

[简体中文](README.md) · [Download](https://github.com/luo1227/rustspace/releases/latest) · [72-second demo](docs/media/RustSpace.mp4)

RustSpace finds Cargo projects, ranks their build directories by size and previews what a cleanup would remove. It runs on Apple Silicon Macs, Windows x64 and Linux x64. The app and CLI support English and Simplified Chinese. Select **Settings → Language** to override the system language.

[![72-second RustSpace demonstration, click for HD with music](docs/media/RustSpace.webp)](docs/media/RustSpace.mp4)

[Download the 1080p video](https://github.com/luo1227/rustspace/releases/download/v0.3.1/RustSpace.mp4) · [English interface](docs/images/overview-en.png)

## See projects as they finish scanning

Search completed projects while the list grows. Open **Projects → Details → Files** to inspect names, relative paths, sizes and cleanup advice. Search for `mp4` to distinguish temporary previews from published videos. Confirming permanent deletion removes only the selected file. Media discovery leaves the automatic cleanup policy unchanged.

Use `rustspace --stream ./Code` to read one JSON line per completed project, followed by a summary. Use `rustspace --json files ./Code/my-project video` for a list of videos.

## A single executable

RustSpace uses Rust for scanning and cleanup, with CPUI and CPUI Material for the desktop interface. The v0.3.1 executables are 6.42 MiB on macOS arm64, 6.71 MiB on Windows x64 and 10.13 MiB on Linux x64. The project list renders rows on demand. In a 62-project scan on an Apple M5 Mac, the streaming CLI returned its first row in **7.86 ms** and finished in **1.06 s**. Median peak physical footprint was **6.36 MiB** for the CLI process alone. [Test conditions and readings](VALIDATION.md#footprint)

## Agent tools

Run the same executable with `--json scan DIR` for a ranked report or `--json plan DIR` for eligible projects. Start a local stdio MCP server with this client configuration, replacing both paths.

```json
{
  "mcpServers": {
    "rustspace": {
      "command": "/absolute/path/to/rustspace",
      "args": ["--mcp", "/absolute/path/to/projects"]
    }
  }
}
```

The default tools are read-only. Alongside `rustspace_scan` and `rustspace_plan`, v0.3.1 provides `rustspace_files`. Use **Projects → Details → Files** or `rustspace --json files PROJECT video` to inspect individual outputs. Listed sizes are logical bytes. Check references and backups before deleting media. Single-file removal requires a separate `--allow-delete-file` grant and confirmation of one exact row from the latest file page. Use `next_offset` as the next page's `offset`. Totals cover all pages. Paths and usage data go to your client. Choose a trusted directory.

To permit permanent cleanup, append `"--allow-clean"` to the server arguments. Keep client approval enabled. After authorization, call `rustspace_clean` with one `plan_id` from the latest preview and `confirm: true`. With the JSON CLI use `--json clean DIR PLAN_ID --confirm`. Both recheck eligibility and protected paths. Preview again after each execution. Shared Cargo caches and Rustup are excluded.

[Download the Skill](https://github.com/luo1227/rustspace/releases/latest/download/rustspace-skill.zip) and extract its `rustspace` directory into your client's skills directory, such as `~/.codex/skills/`. The [Skill](skills/rustspace/SKILL.md) uses MCP or the executable on your PATH.

## Start with a preview

1. Download one executable for [Apple Silicon](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-macOS-arm64), [Windows x64](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-Windows-x64.exe) or [Linux x64](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-Linux-x64). Check its SHA-256 against the release checksums. On macOS or Linux, run `chmod +x` on the downloaded file before launching. The Mac build is ad hoc signed and not notarized. Windows builds are unsigned. Linux requires glibc and a graphical session.
2. Open **Folders & safety** to set scan roots and protect active projects. The default is your home directory. **All drives** scans accessible volumes.
3. In **Projects**, use the arrow to inspect a project or the shield to protect it.
4. Open **Cleanup policy → Details** to preview the candidates. Automatic cleanup is off by default. Enabling it checks immediately and then every 24 hours. Register a separate user-level task for checks while the app is closed.

Choose **Gentle** (14/30/60 days), **Balanced** (7/15/30 days) or **Aggressive** (3/7/14 days). Editing a policy pauses automatic cleanup until you re-enable it.

![Cleanup policy](docs/images/policy-en.png)

The default policy removes incremental artifacts after 7 days, adds debug artifacts after 15 days and includes other recognized builds after 30 days. Activity is estimated from modification times. Reading a project may not update them. Protect projects you want to keep warm.

**Deletion is permanent.** Move personal files out of build caches first. Recognized cache subtrees are deleted in full. Cargo caches and Rustup toolchains require separate manual confirmation. Back up any edits inside Git checkouts before clearing them.

[Illustrated guide in Chinese](docs/guide.md) · [CLI guide](docs/cli.md) · [Privacy](PRIVACY.md)

## Updates

Users of v0.1.0 need to download this version once. If you registered a scheduled task, remove it before moving the executable and register it again afterwards. **Settings → Check now** checks the latest stable GitHub release. Optional automatic updates check when enabled, at startup and every 24 hours while open. Updates verify a signed manifest, file length and SHA-256 before replacing the executable. Reopen the app to use the new version. Use a writable folder. No extra updater, language files or Rust runtime is needed.

![Language and updates](docs/images/settings-en.png)

## Build

The [Cargo workspace](CONTRIBUTING.md#workspace) separates data and policy, inventory, cleanup, command handling and updates. The root package keeps the public API and standalone CLI. Default builds exclude the updater and private GUI dependencies. Use stable Rust 1.89 or later.

```sh
cargo build --release --locked
cargo run --release --locked -- --lang en --scan .
cargo run --release --locked -- --plan .
cargo test --locked
```

Both preview commands are read-only. The desktop application source lives in [desktop](desktop/). Building the GUI requires separate access to CPUI and CPUI Material. Their private source is not included. Prebuilt desktop executables are available from [Releases](https://github.com/luo1227/rustspace/releases/latest).

RustSpace is [MIT licensed](LICENSE). [Dependency notices](THIRD_PARTY_NOTICES.txt) · [Contributing](CONTRIBUTING.md) · [Report a security concern](SECURITY.md).
