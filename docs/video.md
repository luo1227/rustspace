# RustSpace v0.3.1 · 72 秒产品演示

<video controls preload="none" poster="images/cover.png" src="media/RustSpace.mp4" width="100%"></video>

[![点击观看带配乐的 RustSpace 宣传片](media/RustSpace.webp)](media/RustSpace.mp4)

[观看或下载 1080p MP4](media/RustSpace.mp4) · [图文教程](guide.md) · [体积与内存测试](../VALIDATION.md#footprint)

界面使用虚构项目和隔离的临时文件，扫描结果分批送入桌面应用。演示中实际删除了临时样本，并校验其余文件仍然存在。为便于观看，画面放慢了结果出现的节奏。MP4 只配原创轻音乐，没有转场音效。

| 时间 | 画面 |
| --- | --- |
| 00:00 | RustSpace v0.3.1 开场。 |
| 00:04 | 项目逐个加入，已完成数量和占用排行同步更新。 |
| 00:11 | 打开 atlas-studio 的项目详情。 |
| 00:16 | 进入文件明细，对照相对路径、大小和保留建议。 |
| 00:21 | 搜索 `mp4`，定位三个用途不同的视频。 |
| 00:26 | 核对 `.work/preview.mp4` 的完整路径及大小。 |
| 00:32 | 仅删除 4.50 MiB 的临时预览，确认成片和文档素材仍然保留。 |
| 00:36 | 保护明天要用的项目。 |
| 00:40 | 查看按闲置时间分级清理的预计回收量。 |
| 00:44 | Rust、CPUI 和 CPUI Material 各自负责的功能。 |
| 00:50 | [Agent 调用示例](agent.md)，查询项目中的视频，保持只读。 |
| 00:58 | 三平台桌面文件体积与 [CLI 流式扫描进程内存实测](../VALIDATION.md#footprint)。 |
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
