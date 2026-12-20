# 参与 RustSpace

欢迎通过 Issue 提交需求、复现步骤或文档改进。提交较大的行为变化前，请先讨论预期效果。反馈时请使用合成数据和临时目录。与意外删除或隐私有关的问题请走[私密反馈渠道](SECURITY.md)。

## 仓库结构

| 位置 | 内容 |
| --- | --- |
| `src/` | 扫描、清理规则、配置、Cargo 和 Rustup 管理、独立 CLI |
| `desktop/` | RustSpace 桌面应用源代码、外观、系统任务及离屏交互测试 |
| `docs/` | 图文教程、截图和产品视频 |
| `scripts/` | 隔离测试、桌面构建和发布工具 |

### 公开核心

使用 Rust 1.89 或更新的稳定版本。根目录执行以下命令，无需私有组件库。

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --locked --release
python3 scripts/cargo-smoke.py target/release/rustspace
```

Windows 最后一条命令使用 `python scripts/cargo-smoke.py target/release/rustspace.exe`。该脚本创建临时项目，编译 Debug 和 Release，先验证保护，再清理并重建。不要将测试目录改成现有项目。涉及清理逻辑的贡献请补充覆盖边界值、路径重叠、目录链接、文件锁或白名单的回归测试。

### 桌面端

桌面应用属于本仓库。它使用的 CPUI 与 CPUI Material 由独立的私有仓库提供。没有访问权限时可使用 [Releases](https://github.com/luo1227/rustspace/releases/latest) 成品，不需要为了参与核心开发而取得组件库权限。

已获得读取授权的维护者可按以下相对目录组织工作区。不要把依赖复制或提交到 RustSpace。

```text
workspace/
├── rustspace/
└── cpui-projects/
    ├── cpui/
    └── cpui-material/
```

在 macOS 或 POSIX shell 中，从 RustSpace 根目录运行下列命令。包装脚本让应用与组件库使用同一个 CPUI 工作副本。

```sh
cargo fmt --manifest-path desktop/Cargo.toml --check
scripts/desktop-cargo.sh test --locked
scripts/desktop-cargo.sh clippy --locked --all-targets -- -D warnings
scripts/desktop-cargo.sh build --locked --release
scripts/desktop-cargo.sh test --locked publication -- --ignored
```

最后一条命令只使用测试数据，重新生成 `docs/images` 中的应用截图。桌面程序在 `desktop/target/release` 下。可用 `--check-update` 和 `--verify-release` 验证已发布的正式通道。应用自更新只接受使用对应发布密钥签署的清单。发布流程见[发布检查表](docs/releasing.md)。

## 提交前

1. 在单独分支完成改动，说明影响范围和验证结果。涉及界面请展示相关窗口，避免全屏截图。
2. 如果调整默认删除范围，请明确列出新增候选与保留项，并更新中英文说明。
3. PR 中只包含可以按本项目 [MIT 许可证](LICENSE) 发布的内容。请保持讨论尊重、具体，围绕代码和用户场景。
