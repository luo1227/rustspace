# RustSpace

[简体中文](README.md) · [Download](https://github.com/luo1227/rustspace/releases/latest) · [48-second demo](docs/media/RustSpace.mp4)

RustSpace finds Cargo projects, ranks their build directories by size and previews what a cleanup would remove. It runs on Apple Silicon Macs, Windows x64 and Linux x64. The app and CLI support English and Simplified Chinese. Select **Settings → Language** to override the system language.

![RustSpace disk usage overview with sample projects](docs/images/overview-en.png)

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

The root package is the standalone CLI and library. It builds with public dependencies. Use stable Rust 1.89 or later.

```sh
cargo build --release --locked
cargo run --release --locked -- --lang en --scan .
cargo run --release --locked -- --plan .
cargo test --locked
```

Both preview commands are read-only. The desktop application source lives in [desktop](desktop/). Building the GUI requires separate access to CPUI and CPUI Material. Their private source is not included. Prebuilt desktop archives are available from [Releases](https://github.com/luo1227/rustspace/releases/latest).

RustSpace is [MIT licensed](LICENSE). [Dependency notices](THIRD_PARTY_NOTICES.txt) · [Contributing](CONTRIBUTING.md) · [Report a security concern](SECURITY.md).
