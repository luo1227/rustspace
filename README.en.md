# RustSpace

[简体中文](README.md) · [Download](https://github.com/luo1227/rustspace/releases/latest) · [48-second demo](docs/media/RustSpace.mp4)

RustSpace finds Cargo projects, ranks their build directories by size and previews what a cleanup would remove. It runs on Apple Silicon Macs, Windows x64 and Linux x64. The current UI and CLI output are in Simplified Chinese.

![RustSpace disk usage overview with sample projects](docs/images/overview.png)

## Start with a preview

1. Download the archive for your system and compare its SHA-256 digest with the release checksums. The macOS app is ad hoc signed and not notarized. The Windows executable is unsigned. Linux requires glibc, a graphical session and CJK fonts.
2. Open **目录与白名单** to set scan roots and protect active projects. The default is your home directory. **所有磁盘** scans accessible volumes.
3. In **项目管理**, use the arrow to inspect a project or the shield to protect it.
4. In **清理策略**, choose **查看明细** to preview the candidates. Automatic cleanup is off by default. Enabling it checks immediately and then every 24 hours. Register a separate user-level task for checks while the app is closed.

The default policy removes incremental artifacts after 7 days, adds debug artifacts after 15 days and includes other recognized builds after 30 days. Activity is estimated from modification times. Reading a project may not update them. Protect projects you want to keep warm.

**Deletion is permanent.** Move personal files out of build caches first. Recognized cache subtrees are deleted in full. Cargo caches and Rustup toolchains require separate manual confirmation. Back up any edits inside Git checkouts before clearing them.

[Illustrated guide in Chinese](docs/guide.md) · [CLI guide](docs/cli.md) · [Privacy](PRIVACY.md)

## Build

The root package is the standalone CLI and library. It builds with public dependencies. Use stable Rust 1.89 or later.

```sh
cargo build --release --locked
cargo run --release --locked -- --scan .
cargo run --release --locked -- --plan .
cargo test --locked
```

Both preview commands are read-only. The desktop application source lives in [desktop](desktop/). Building the GUI requires separate access to CPUI and CPUI Material. Their private source is not included. Prebuilt desktop archives are available from [Releases](https://github.com/luo1227/rustspace/releases/latest).

RustSpace is [MIT licensed](LICENSE). [Dependency notices](THIRD_PARTY_NOTICES.txt) · [Contributing](CONTRIBUTING.md) · [Report a security concern](SECURITY.md).
