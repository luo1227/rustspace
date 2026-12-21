# RustSpace v0.3.0 · 72 秒产品演示

<video controls preload="none" poster="images/cover.png" src="media/RustSpace.mp4" width="100%"></video>

[![点击观看带配乐的 RustSpace 宣传片](media/RustSpace.webp)](media/RustSpace.mp4)

[观看或下载 1080p MP4](media/RustSpace.mp4) · [图文教程](guide.md) · [体积与内存测试](../VALIDATION.md#footprint)

先找出最大的构建目录，保护明天要用的项目，再看剩下的项目能回收多少空间。界面由桌面程序离屏渲染，使用虚构项目。本页动画展示完整流程。MP4 使用原创轻音乐，没有转场音效。

| 时间 | 画面 |
| --- | --- |
| 00:00 | 哪个项目最占空间？ |
| 00:04 | 分开统计构建产物、Cargo 缓存和 Rustup 工具链。 |
| 00:09 | 展开 atlas-studio，比较三级清理的预计回收量。 |
| 00:14 | 加入白名单，保留明天编译要用的文件。 |
| 00:19 | 从保守切换到均衡，查看 7、15、30 天三个阈值。 |
| 00:25 | 核对剩余 3 个候选项目，示例预计回收 5.30 GiB。 |
| 00:29 | 分别管理全局缓存、工具链与编译目标。 |
| 00:34 | 在设置页切换中英文，查看更新校验说明和自动更新开关。 |
| 00:40 | 切换紫罗兰配色和深色模式。 |
| 00:44 | Rust 负责扫描和清理，CPUI 绘制桌面界面，CPUI Material 提供主题和交互组件。 |
| 00:50 | [Agent 调用示例](agent.md)，从项目排行和预览到授权清理。 |
| 00:58 | 三个平台的单文件体积，以及 4,000 个模拟项目下的 macOS 内存实测。 |
| 01:06 | 扫码前往 [GitHub Releases](https://github.com/luo1227/rustspace/releases/latest)。 |

## 重新生成

在有私有组件库的 macOS 工作区中，从仓库根目录运行。脚本使用系统字体 Avenir Next、Hiragino Sans GB 和 SF Mono。动画帧、预览和临时音轨位于 `.work/`。

```sh
RUSTSPACE_MOTION=1 scripts/desktop-cargo.sh test --locked publication -- --ignored
uv run --no-project --with numpy scripts/video/score.py
uv run --no-project --with numpy --with pillow --with qrcode --with imageio-ffmpeg scripts/video/film.py preview
uv run --no-project --with numpy --with pillow --with qrcode --with imageio-ffmpeg scripts/video/film.py
```

最后一步写入 `docs/media/RustSpace.mp4`、`docs/media/RustSpace.webp` 和 `docs/images/cover.png`。制作后续版本时，先核对界面和发布文件，再更新脚本中的版本号、实测数据和分镜时间。
