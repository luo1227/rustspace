# 发布检查表

维护者应在同一版源码上构建所有平台。构建桌面版需要[已授权的组件库工作区](../CONTRIBUTING.md)。普通用户请直接[下载发行包](https://github.com/luo1227/rustspace/releases/latest)。

1. 核对两个 Cargo 清单、两个锁文件、macOS 应用版本和更新日志。运行核心与桌面测试。
2. 使用离屏演示数据更新截图。逐张确认没有真实用户名、项目名、文件路径、凭据或个人信息。核对宣传片操作和发布页地址。
3. 在 Apple Silicon Mac 上运行 `scripts/package-macos.sh`。Windows 和 Linux 可在原生系统构建，也可运行 `scripts/cross-zig.sh`。交叉构建需要 Rustup、Python 3、uv，安装两个目标并临时使用 Zig 0.14.1。重新测试锁定依赖后再更换 Windows 导入库版本。
4. 核对第三方声明。用 `scripts/verify-macos.sh` 检查本地签名、格式和临时 Cargo 项目的完整清理流程。在对应平台验证应用能启动和扫描。
5. 运行 `python3 scripts/package-release.py` 生成 `dist/release/`。校验文件需与发布包同目录，使用 `shasum -a 256 -c SHA256SUMS` 核验。不要提交本机扫描结果、工具链目录或私有依赖。
6. 从审核过的提交建立版本标签和 Release 草稿，上传三个应用压缩包、宣传片与校验文件。核对资产名称和说明，再发布并复查匿名下载。
