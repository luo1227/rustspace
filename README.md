<div align="center">
  <img src="assets/icon.png" width="64" alt="">
  <h1>RustSpace</h1>
  <p>查看每个 Rust 项目的构建占用，按闲置时间清理，把常用项目留在白名单里。</p>
  <p><a href="https://github.com/luo1227/rustspace/releases/latest"><b>下载桌面版</b></a> · <a href="docs/media/RustSpace.mp4">观看 72 秒宣传片</a> · <a href="docs/guide.md">图文教程</a> · <a href="docs/agent.md">Agent 接入</a> · <a href="README.en.md">English</a></p>
</div>

[![RustSpace v0.3.1 完整演示，点击播放带轻音乐的高清版](docs/media/RustSpace.webp)](docs/media/RustSpace.mp4)

[带轻音乐的 1080p 版](docs/media/RustSpace.mp4) · [下载 MP4](https://github.com/luo1227/rustspace/releases/download/v0.3.1/RustSpace.mp4) · [分段说明](docs/video.md)

有的项目几个月没动，有的明天还要接着编译。RustSpace 可以列出每个项目用了多少空间、最近何时修改、按当前策略能回收多少。**首次启动只扫描，自动清理默认关闭。**

## 边扫描，边查看项目

每统计完一个项目，它就会出现在列表中。扫描过程中可搜索、打开详情，后续结果到达时会自动调整排行。停止扫描会恢复上一次完整结果。

打开 **项目管理 → 详情 → 文件明细**，可以按名称和路径搜索构建文件、图片、视频、音频和发布包。比如输入 `mp4`，就能对照路径、大小和保留建议，区分临时预览和文档引用的成片。

![筛选文件前的项目明细，包含相对路径、大小和保留建议](docs/images/project-files.png)

**单文件删除需要单独确认，无法撤销。** 删除前会再次检查文件状态、白名单和相关构建锁。新增的媒体明细不会扩大自动清理范围。[查看分步演示和扫描范围](docs/guide.md#files)

## 小工具，一个文件就够了

Rust 负责扫描和清理，CPUI 与 CPUI Material 绘制桌面界面。列表只绘制可见行。在一台 Apple M5 Mac 上扫描 62 个项目，CLI 流式模式首条结果延迟中位数为 **7.86 毫秒**，完整输出约 **1.06 秒**。扫描进程峰值物理内存中位数为 **6.36 MiB**，不含桌面窗口和子进程。[测试条件和数据](VALIDATION.md#footprint)

## 单文件下载

每个平台只需下载**一个可执行文件**。无需安装 Rust、独立运行时或更新器即可启动。程序会在用户目录保存偏好和历史，运行时不需要旁边放置配置文件或语言包。

| 平台 | 文件 | v0.3.1 体积 | 启动 |
| --- | --- | ---: | --- |
| macOS · Apple Silicon | [RustSpace-macOS-arm64](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-macOS-arm64) | 6.42 MiB | 授予执行权限后运行 |
| Windows · x64 | [RustSpace-Windows-x64.exe](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-Windows-x64.exe) | 6.71 MiB | 双击运行 |
| Linux · x64 | [RustSpace-Linux-x64](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-Linux-x64) | 10.13 MiB | 授予执行权限后运行，需要 glibc 和桌面环境 |

[安装与校验](docs/guide.md#install) · [所有版本](https://github.com/luo1227/rustspace/releases) · [校验值](https://github.com/luo1227/rustspace/releases/latest/download/SHA256SUMS)

**从 v0.1.0 升级**请先手动下载本版。旧版如有系统任务，先移除，再在新程序中重新注册。配置与白名单沿用。

## 给 AI 助手和脚本使用

直接打开是桌面应用。同一个文件也能输出 JSON 或启动本地 MCP 服务。把下面的 `rustspace` 换成实际程序路径。

```sh
rustspace --stream ./Code
rustspace --json scan ./Code
rustspace --json files ./Code/my-project video
rustspace --json plan ./Code
rustspace --mcp ./Code
```

试着问「哪些 Rust 项目最占空间？明天还要用 atlas-studio，先帮我列出其他项目能回收多少。」

MCP 默认只读。除 `rustspace_scan` 和 `rustspace_plan` 外，v0.3.1 新增 `rustspace_files`。策略清理使用 `--allow-clean`，单文件删除需要单独开启 `--allow-delete-file`。两项权限彼此独立。

[配置 MCP 和 JSON CLI](docs/agent.md) · [查看 Skill](skills/rustspace/SKILL.md) · [下载 Skill](https://github.com/luo1227/rustspace/releases/latest/download/rustspace-skill.zip)

## 语言和更新

「设置 → 界面语言」可选系统语言、简体中文或 English。非中文系统默认使用英文。GitHub Releases 正式版支持手动检查，也可以打开「自动更新」。该开关默认关闭。开启后会立即检查、每次启动时检查，并在运行期间每隔 24 小时检查一次。下载通过签名和文件摘要校验后替换程序，重新打开生效。

[![语言和更新设置](docs/images/settings.png)](docs/guide.md#updates)

## 第一次清理

[![RustSpace 空间概览，展示项目构建、Cargo 缓存、Rustup 工具链及按项目排序的磁盘占用](docs/images/overview.png)](docs/guide.md)

1. 在「目录与白名单」选择开发目录。也可以切换到「所有磁盘」扫描当前账户能读取的目录。
2. 在「项目管理」搜索或排序，点击项目右侧箭头查看增量、调试和发布产物。点击盾牌保护需要保留的项目。
3. 打开「清理策略 → 查看明细」，检查候选项目。确认后再执行。也可以在单个项目的详情页只清除增量缓存。

### 三套预设策略

天数表示距最近一次活动的时间。每个项目只执行达到的最高一级，后一级包含前一级。

| 预设 | 增量缓存 | 加上 Debug | 全部可识别构建 |
| --- | ---: | ---: | ---: |
| 保守 | 14 天 | 30 天 | 60 天 |
| **均衡（默认）** | **7 天** | **15 天** | **30 天** |
| 积极 | 3 天 | 7 天 | 14 天 |

[![预设与闲置阈值](docs/images/policy.png)](docs/guide.md#policy)

可用加减按钮微调，已有自定义阈值会保留。调整规则时自动清理暂停，核对预览后可重新开启。预览为 0 时仍可查看预设。自动清理开启后立即检查一次，之后每隔 24 小时检查。希望退出后继续检查时，可单独注册系统任务。

> [!WARNING]
> 清理会直接删除文件，不经过回收站。RustSpace 保留未识别的顶层目录，但已识别的缓存子目录会整体删除。请先移走手工保存的文件。下次编译可能需要重新构建或下载依赖。

## 一个例子

下面的演示数据里，`atlas-studio` 的构建目录占 **15.60 GiB**。它已闲置 19 天，按默认规则会清理增量和调试产物，预计回收 **12.27 GiB**。如果明天还要接着开发，把它加入白名单，整个清理计划就从 4 项、17.56 GiB 变为 3 项、5.30 GiB。

| 查看单个项目 | 检查最终清单 |
| --- | --- |
| [![项目构建组成及分级清理按钮](docs/images/detail.png)](docs/images/detail.png) | [![白名单生效后的三个候选项目](docs/images/plan.png)](docs/images/plan.png) |

- **全局缓存**按压缩包、源码、索引、Git 检出和仓库分别管理。默认工具链和主机编译目标受到保护。两类全局操作只接受手动确认。
- **外观**支持 15 种预设、自定义颜色、跟随系统明暗与强调色。桌面端按显示器原生清晰度绘制。
- **隐私**扫描与配置保存在本机。截图和视频使用虚构项目。

## 从源码运行

扫描、清理、配置、命令行、Agent 接口和更新器各有独立的 crate，详见[工作区结构](CONTRIBUTING.md#workspace)。**核心与 CLI 可以直接编译**。桌面端依赖另行维护的私有 CPUI 和 CPUI Material，未随本仓库公开。没有组件库访问权限也可以直接下载桌面版。

```sh
git clone https://github.com/luo1227/rustspace.git
cd rustspace
cargo build --release --locked
cargo run --release --locked -- --scan .
cargo run --release --locked -- --plan .
```

以上两个扫描命令均不删除文件。CLI 和桌面版共享配置。[命令行使用说明](docs/cli.md) · [开发与测试](CONTRIBUTING.md) · [验证记录](VALIDATION.md)

## 参与项目

[提交问题或建议](https://github.com/luo1227/rustspace/issues/new/choose) · [安全反馈](SECURITY.md) · [更新日志](CHANGELOG.md) · [隐私说明](PRIVACY.md)

RustSpace 采用 [MIT 许可证](LICENSE)。依赖及其许可见 [第三方声明](THIRD_PARTY_NOTICES.txt)。
