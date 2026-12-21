# RustSpace 0.3.1 发布验证

[三平台源码测试](https://github.com/luo1227/rustspace/actions/runs/50764936585)已通过。Windows、Linux 与 macOS 运行器均完成原生核心测试、命令行构建、流式输出、MCP 和临时项目清理重建。[候选桌面包与正式发布检查](https://github.com/luo1227/rustspace/actions/workflows/release-check.yml)另行验证同一批可执行文件。未在 Windows 和 Linux 上进行手动图形界面验收。

## 桌面端

- 使用 CPUI Harness 在没有扫描结果的窗口进入清理策略，验证保守、均衡、积极、手动微调、自动清理暂停与中英文切换。检查设置页、主题选择、明暗跟随系统、旧版配置兼容，以及 4,000 个项目的搜索和虚拟列表。
- 使用演示项目离屏渲染中文和英文界面，检查常规窗口和 760×560 紧凑窗口。截图不使用真实项目数据。首次启动沿用旧配置，忽略旧版的渲染密度与动效设置。
- 在隔离目录中验证签名失败、下载被截断、文件损坏、错误平台、同版本和低版本等情况。更新器只接受内置公钥签署的最新正式版清单。
- 从 Apple Silicon Mac 交叉构建 Windows GNU 和 Linux GNU 版本。检查产物为 Mach-O、PE、ELF 直接可执行文件。macOS 应用为本地 ad hoc 签名，未公证。Windows 应用未签名。
- [发布验证工作流](https://github.com/luo1227/rustspace/actions/workflows/release-check.yml) 在对应平台下载到临时目录，检查单文件的 SHA-256，运行版本查询、内置更新通道校验和临时 Cargo 项目清理重建。自动化检查不替代原生桌面交互及系统任务注册验收。

## 核心与命令行

覆盖分级阈值、旧配置与白名单、语言选择、操作记录、锁占用、路径归一、符号链接、标记校验、独立缓存和临时 Rustup 副本。真实 Cargo 测试先编译 Debug 和 Release，演练受保护、解除保护、执行、重复运行和重新构建，核对源码和自定义顶层文件仍在。

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python3 scripts/cargo-smoke.py target/release/rustspace
target/release/rustspace --lang zh --scan .
target/release/rustspace --lang en --plan .
```

默认不运行需要 APFS、stable 工具链及额外编译目标的 Rustup 副本测试。在满足条件的 Mac 上可使用 `cargo test --locked -- --include-ignored`。请为临时副本预留足够空间。

## Agent 验证

`python3 scripts/agent-smoke.py target/release/rustspace` 在临时目录验证 JSON 和 MCP。覆盖只读访问、单项目清理与单文件删除的独立权限、目录范围、保护项目、过期编号、分页、重复请求和原有配置保留。通过本机 Codex 验证默认只读工具列表和按项目查询视频、图片与构建文件。桌面包另做版本一致性检查。

## 更新与发布

桌面端需要私有组件库，详见[贡献指南](CONTRIBUTING.md)。使用 `scripts/desktop-cargo.sh test --locked` 运行本地测试。桌面程序支持以下诊断命令，均不执行替换。

```sh
./RustSpace-macOS-arm64 --check-update
./RustSpace-macOS-arm64 --verify-release
```

第一条检查 GitHub 更新清单和版本，第二条还会下载本平台文件，在临时目录核对大小与摘要。更多内容见[更新通道说明](docs/releasing.md)。

<a id="footprint"></a>

## 宣传片中的体积与内存

三个桌面版程序按文件字节数除以 1,048,576 换算。可用对应版本的 `SHA256SUMS` 核验下载文件。

| 可执行文件 | 字节 | MiB |
| --- | ---: | ---: |
| RustSpace-macOS-arm64 | 6,734,272 | 6.42 |
| RustSpace-Windows-x64.exe | 7,032,832 | 6.71 |
| RustSpace-Linux-x64 | 10,623,016 | 10.13 |

### 62 个真实项目的 CLI 对照测试

在 Apple M5 Mac 上对同一目录交替运行流式改动前后的 Release CLI。扫描覆盖 46,417 个目录。每种方式各运行四轮，预热一轮后取其余三轮中位数。首行延迟计入进程启动，旧版首行为最终摘要，流式首行为首个已完成项目。每 5 毫秒使用 `proc_pid_rusage` 采样一次扫描进程，取每轮峰值后计算中位数。结果不含 GUI 和子进程。

| 模式 | 首行延迟 | 总耗时 | 峰值物理内存 | 峰值 RSS |
| --- | ---: | ---: | ---: | ---: |
| 优化前 `--scan` | 2,899.09 ms | 2,899.72 ms | 6.38 MiB | 11.33 MiB |
| 新版 `--scan` | 966.93 ms | 967.60 ms | 6.62 MiB | 11.61 MiB |
| 新版 `--stream` | 7.86 ms | 1,064.79 ms | 6.36 MiB | 11.33 MiB |

预热时有一个构建目录的占用波动约 1 MiB。稳定后按页比对新旧程序的项目记录，62 条全部一致，合计 51,591,168,000 字节，读取错误为零。不同文件系统、磁盘、系统缓存和并发编译会影响结果。

### 历史记录 · v0.3.0 桌面窗口

在 Apple M5、macOS 27.2.1 上运行 macOS arm64 正式版，窗口为 1024 × 704 逻辑点。脚本在临时目录创建 4,000 个模拟项目，每个项目含 Cargo 清单、缓存标记和一个 4 KiB 模拟构建文件。配置目录、Cargo 和 Rustup 目录均与项目隔离。预检确认识别 4,000 个项目，读取错误为 0。测试窗口每 0.5 秒切换一页，在 8 页间循环 36 秒。

| 启动后秒数 | 2 | 6 | 10 | 14 | 18 | 22 | 26 | 30 | 34 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 物理内存占用（MiB） | 57.14 | 47.13 | 53.14 | 53.36 | 53.27 | 53.28 | 53.24 | 53.22 | 53.27 |
| RSS（MiB） | 134.97 | 137.84 | 146.77 | 147.14 | 147.02 | 147.03 | 146.98 | 146.94 | 146.98 |

旧版界面的 **53.27 MiB** 为 macOS `proc_pid_rusage` 返回的 `ri_phys_footprint` 中位数。同期驻留集大小（RSS）中位数为 146.98 MiB。采样反映本次界面轮换，无法推断扫描峰值、其他操作系统的内存占用或每个项目的固定成本。窗口尺寸、显示缩放和系统缓存均可能影响结果。

同一份二进制在相同设置下第二次测试，物理内存占用中位数为 58.63 MiB。旧版宣传片显示首次运行的读数。

在 macOS 上运行以下命令复测。省略 `--projects` 会使用空目录。

```sh
python3 scripts/soak-mac.py dist/v0.3.0/RustSpace-macOS-arm64 --projects 4000
```
