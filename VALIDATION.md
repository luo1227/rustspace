# RustSpace 0.2.0 发布验证

## 桌面端

- 使用 CPUI Harness 在没有扫描结果的窗口进入清理策略，验证保守、均衡、积极、手动微调、自动清理暂停与中英文切换。检查设置页、主题选择、明暗跟随系统、旧版配置兼容，以及 4,000 个项目的搜索和虚拟列表。
- 使用演示项目离屏渲染中文和英文界面，检查常规窗口和 760×560 紧凑窗口。截图不使用真实项目数据。首次启动沿用旧配置，忽略旧版的渲染密度与动效设置。
- 在隔离目录中验证签名失败、下载被截断、文件损坏、错误平台、同版本和低版本等情况。更新器只接受内置公钥签署的最新正式版清单。
- 从 Apple Silicon Mac 交叉构建 Windows GNU 和 Linux GNU 版本。检查产物为 Mach-O、PE、ELF 直接可执行文件。macOS 应用为本地 ad hoc 签名，未公证。Windows 应用未签名。
- [发布验证工作流](https://github.com/luo1227/rustspace/actions/workflows/release-check.yml) 在对应平台下载到临时目录，检查单文件的 SHA-256，运行版本查询、内置更新通道校验和临时 Cargo 项目清理重建。自动化检查不替代原生桌面交互及系统任务注册验收。

## 核心与命令行

覆盖分级阈值、旧配置与白名单、语言选择、操作记录、锁占用、路径归一、符号链接、标记校验、独立缓存和临时 Rustup 副本。真实 Cargo 测试先编译 Debug 和 Release，演练受保护、解除保护、执行、重复运行和重新构建，核对源码和自定义顶层文件仍在。

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/cargo-smoke.py target/release/rustspace
target/release/rustspace --lang zh --scan .
target/release/rustspace --lang en --plan .
```

默认不运行需要 APFS、stable 工具链及额外编译目标的 Rustup 副本测试。在满足条件的 Mac 上可使用 `cargo test --locked -- --include-ignored`。请为临时副本预留足够空间。

## 更新与发布

桌面端需要私有组件库，详见[贡献指南](CONTRIBUTING.md)。使用 `scripts/desktop-cargo.sh test --locked` 运行本地测试。桌面程序支持以下诊断命令，均不执行替换。

```sh
./RustSpace-macOS-arm64 --check-update
./RustSpace-macOS-arm64 --verify-release
```

第一条检查 GitHub 更新清单和版本，第二条还会下载本平台文件，在临时目录核对大小与摘要。更多内容见[更新通道说明](docs/releasing.md)。
