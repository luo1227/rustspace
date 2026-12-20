# RustSpace 0.1.0 发布验证

## 应用行为

| 验证 | 范围 |
| --- | --- |
| 公开核心 | 6 项测试通过，覆盖分级阈值、白名单、读取锁、路径归一、标记校验、独立缓存目录和 Rustup 临时副本。 |
| 桌面应用 | 8 项测试通过，覆盖 4,000 项虚拟列表、筛选、白名单、取消确认、主题、配置迁移、定时任务模板及演示数据渲染。 |
| 真实 Cargo 项目 | 在临时目录编译 Debug 和 Release，演练受保护、解除保护、执行、重复运行和重新构建，核对源码和自定义顶层文件仍在。 |
| 外观 | 移除分辨率和动效开关。使用显示器原生绘制密度，读取旧配置时忽略相关字段。逐项校验 15 个预设、跟随系统明暗、自定义 RGB 和柔和风格。 |
| 媒体 | 13 张应用截图来自合成演示项目。宣传片为 48 秒、1920×1080、30 fps、H.264 视频与 AAC 立体声音轨。片尾二维码指向最新发布页。 |

本地测试在 Apple Silicon Mac 上进行。macOS 应用检查本地签名及 ZIP 完整性。Windows x64 和 Linux x64 桌面程序从 macOS 交叉构建，检查二进制格式和压缩包内容，尚未在对应桌面系统上完成原生交互验收。未在测试账户注册长期定时任务。

## 可重复执行的检查

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/cargo-smoke.py target/release/rustspace
```

默认不运行需要 APFS、stable 工具链及额外编译目标的 Rustup 副本测试。在满足条件的 Mac 上可使用 `cargo test --locked -- --include-ignored`。该测试会临时复制工具链，需要足够的可用空间。桌面端需要私有组件库，详见[贡献指南](CONTRIBUTING.md)。

桌面程序提供 `--bench-frames 2 3` 测试 2× 密度、3 个轮转缓冲下的离屏绘制，以及 `--bench-120 2 3` 按时钟定时提交离屏帧。两者都不改变正常窗口的绘制密度。实际可见帧率取决于系统负载与硬件，离屏结果不等同于显示器输出。
