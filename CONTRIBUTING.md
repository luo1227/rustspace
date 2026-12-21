# 参与 RustSpace

欢迎通过 Issue 提交需求、复现步骤或文档改进。提交较大的行为变化前，请先讨论预期效果。反馈时请使用合成数据和临时目录。与意外删除或隐私有关的问题请走[私密反馈渠道](SECURITY.md)。

<a id="workspace"></a>

## 仓库结构

| 位置 | 内容 |
| --- | --- |
| `crates/domain` | 配置、项目模型、分级规则、语言、缓存分类及 Rustup 调用约定 |
| `crates/inventory` | 查找项目，统计构建、缓存和工具链占用，识别受保护项 |
| `crates/cleanup` | 重新核对候选项、加锁、执行删除和记录结果 |
| `crates/agent` | 指定目录的 JSON 操作与 stdio MCP 服务，共用扫描和清理校验 |
| `skills/rustspace` | Agent 使用的决策与执行说明 |
| `crates/cli` | 解析命令参数、选择语言、输出扫描与预览结果，供两个程序共用 |
| `crates/update` | HTTPS 下载、清单与文件校验、自替换，独立于扫描与清理 |
| `src/` | `rustspace-core` 兼容接口、`rustspace` 二进制入口与跨模块测试 |
| `desktop/` | 独立的桌面包、系统任务、按页面拆分的界面和离屏交互测试 |
| `docs/` | 图文教程、截图和产品视频 |
| `scripts/` | 隔离测试、桌面构建和发布工具 |

依赖从命令行到清理、扫描、数据模型单向流动。只读工具可以直接使用 `rustspace-inventory`，无需链接清理或更新代码。普通扫描只保留统计结果，清理前才按相同规则收集待处理文件路径。根包继续导出原有模块和函数，已有调用方可以沿用 `rustspace_core`。

根工作区统一维护版本、依赖和锁文件。默认构建排除更新器，CI 使用 `--workspace` 单独覆盖含更新器的完整公开工作区。桌面包使用自己的锁文件和构建配置，避免 Cargo 解析公开工作区时查找私有组件库。

### 公开核心

使用 Rust 1.89 或更新的稳定版本。根目录执行以下命令，无需私有组件库。

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked --release
python3 scripts/cargo-smoke.py target/release/rustspace
python3 scripts/agent-smoke.py target/release/rustspace
```

Windows 最后两条命令使用 `python` 和 `target/release/rustspace.exe`。`cargo-smoke.py`创建临时项目，编译 Debug 和 Release，先验证保护，再清理并重建。不要将测试目录改成现有项目。涉及清理逻辑的贡献请补充覆盖边界值、路径重叠、目录链接、文件锁或白名单的回归测试。

按需运行 `cargo test -p rustspace-inventory --locked` 或 `cargo test -p rustspace-update --locked` 等单包测试。执行 `cargo tree -p rustspace-core --locked` 可检查 CLI 的依赖范围。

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

最后一条命令只使用测试数据，重新生成 `docs/images` 中的应用截图。视频制作见[重新生成](docs/video.md#重新生成)。桌面程序在 `desktop/target/release` 下。可用 `--check-update` 和 `--verify-release` 验证已发布的正式通道。应用自更新只接受使用对应发布密钥签署的清单。发布流程见[发布检查表](docs/releasing.md)。

## 提交前

1. 在单独分支完成改动，说明影响范围和验证结果。涉及界面请展示相关窗口，避免全屏截图。
2. 如果调整默认删除范围，请明确列出新增候选与保留项，并更新中英文说明。
3. PR 中只包含可以按本项目 [MIT 许可证](LICENSE) 发布的内容。请保持讨论尊重、具体，围绕代码和用户场景。
