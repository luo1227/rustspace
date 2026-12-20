<div align="center">
  <img src="assets/icon.png" width="64" alt="">
  <h1>RustSpace</h1>
  <p>查看每个 Rust 项目的构建占用，按闲置时间清理，把常用项目留在白名单里。</p>
  <p><a href="https://github.com/luo1227/rustspace/releases/latest"><b>下载桌面版</b></a> · <a href="docs/media/RustSpace.mp4">观看 48 秒宣传片</a> · <a href="docs/guide.md">图文教程</a> · <a href="README.en.md">English</a></p>
</div>

[![RustSpace 空间概览，展示项目构建、Cargo 缓存、Rustup 工具链及按项目排序的磁盘占用](docs/images/overview.png)](docs/guide.md)

有的项目几个月没动，有的明天还要接着编译。RustSpace 可以列出每个项目用了多少空间、最近何时修改、按当前策略能回收多少。**首次启动只扫描，自动清理默认关闭。**

## 下载安装

| 平台 | 桌面版 | 启动方式 |
| --- | --- | --- |
| macOS · Apple Silicon | [下载 ZIP](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-macOS-arm64.zip) | 解压后将 RustSpace.app 放到「应用程序」目录 |
| Windows · x64 | [下载 ZIP](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-Windows-x64.zip) | 解压后运行 RustSpace.exe |
| Linux · x64 | [下载 tar.gz](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace-Linux-x64.tar.gz) | 解压后运行 `./rustspace`，需要 glibc、图形桌面和中文字体 |

桌面版使用中文界面。macOS 包为本地 ad hoc 签名，未经 Apple 公证。Windows 包未做发行商签名。请从 [Releases](https://github.com/luo1227/rustspace/releases/latest) 获取压缩包和 `SHA256SUMS`。[安装与校验步骤](docs/guide.md#install)

## 第一次清理

1. 在「目录与白名单」选择开发目录。也可以切换到「所有磁盘」扫描当前账户能读取的目录。
2. 在「项目管理」搜索或排序，点击项目右侧箭头查看增量、调试和发布产物。点击盾牌保护需要保留的项目。
3. 打开「清理策略 → 查看明细」，检查候选项目。确认后再执行。也可以在单个项目的详情页只清除增量缓存。

| 闲置时间（默认） | 处理范围 |
| --- | --- |
| 少于 7 天 | 保留 |
| 7–14 天 | 增量编译缓存 |
| 15–29 天 | 加上 Debug 构建产物 |
| 30 天及以上 | 再加上 Release、交叉编译等可识别产物 |

闲置时间按源码、清单和构建产物的最近修改时间估算。三个阈值都可以调整。自动清理开启后立即检查一次，之后每隔 24 小时检查。希望退出后继续检查时，可单独注册系统任务。

> [!WARNING]
> 清理会直接删除文件，不经过回收站。RustSpace 保留未识别的顶层目录，但已识别的缓存子目录会整体删除。请先移走手工保存的文件。下次编译可能需要重新构建或下载依赖。

## 一个例子

下面的演示数据里，`atlas-studio` 的构建目录占 **15.60 GiB**。它已闲置 19 天，按默认规则会清理增量和调试产物，预计回收 **12.27 GiB**。如果明天还要接着开发，把它加入白名单，整个清理计划就从 4 项、17.56 GiB 变为 3 项、5.30 GiB。

| 查看单个项目 | 检查最终清单 |
| --- | --- |
| [![项目构建组成及分级清理按钮](docs/images/detail.png)](docs/images/detail.png) | [![白名单生效后的三个候选项目](docs/images/plan.png)](docs/images/plan.png) |

- **全局缓存**按压缩包、源码、索引、Git 检出和仓库分别管理。默认工具链和主机编译目标受到保护。两类全局操作只接受手动确认。
- **外观**支持 15 种预设、自定义颜色、跟随系统明暗与强调色。桌面端按显示器原生清晰度绘制。
- **隐私**扫描与配置保存在本机。截图和视频使用同一组虚构项目，数值仅用于演示。

[![点击观看 RustSpace 宣传片](docs/images/cover.png)](docs/media/RustSpace.mp4)

[在 GitHub 观看](docs/media/RustSpace.mp4) · [下载 MP4](https://github.com/luo1227/rustspace/releases/latest/download/RustSpace.mp4) · [查看文字版](docs/video.md)

## 从源码运行

本仓库包含 RustSpace 的扫描引擎、命令行和桌面应用源码。**核心与 CLI 可以直接编译**。桌面端依赖另行维护的私有 CPUI 和 CPUI Material，未随本仓库公开。没有组件库访问权限也可以直接下载桌面版。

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
