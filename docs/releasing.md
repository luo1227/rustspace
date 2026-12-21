# 单文件发布与更新通道

桌面版需要[已授权的组件库工作区](../CONTRIBUTING.md)。核心库、CLI 和 CI 使用公开依赖。用户只需[下载对应平台的程序](https://github.com/luo1227/rustspace/releases/latest)，无需下载更新清单或安装编译工具。

## 构建与检查

1. 在根清单的 `[workspace.package]` 和 `desktop/Cargo.toml` 的 `[package]` 中使用相同的稳定版本号，更新锁文件和更新日志。运行核心与桌面测试。更新截图时仅使用离屏演示数据。
2. 在 Apple Silicon Mac 上运行 `scripts/package-macos.sh` 生成单独的 Mach-O 文件。它使用本地 ad hoc 签名，不是应用包，未公证。
3. 运行 `scripts/cross-zig.sh` 构建 Windows GNU 和 Linux GNU 桌面程序。构建机需要 Rustup、uv、Python 3 和 Zig 0.14.1。脚本安装两个目标，Zig 只存放在被 Git 忽略的 `.work/cross-tools`。产物为静态链接应用依赖的单个文件，仍使用对应系统的原生库。
4. 检查第三方许可。使用 Python 3.11+ 与支持 Ed25519 的 OpenSSL，运行 `python3 scripts/package-release.py` 签名。构建机的 `RUSTSPACE_SIGNING_KEY` 指向仓库外的受限私钥文件。公钥在 `crates/update/src/release.pub`，只有与它匹配的私钥才可签署应用接受的更新。私钥不上传、不放进打包目录或日志，须单独安全备份。
5. 按[宣传片制作流程](video.md#重新生成)核对数据、更新音视频和嵌入动画。执行 `python3 scripts/package-extras.py` 添加 MP4 和 Skill 压缩包，将其摘要追加到 `SHA256SUMS`。自动更新清单只包含三个可执行文件。
6. 运行 `scripts/verify-macos.sh` 检查本地签名、摘要、文件格式、动态库和临时 Cargo 项目清理重建。运行 `python3 scripts/agent-smoke.py dist/v版本号/RustSpace-macOS-arm64`。
7. 建立 `v版本号` 的 GitHub Release 草稿，上传 `dist/v版本号` 中的七个文件并核对摘要。推送 `candidate/v版本号` 分支触发发布前验证。工作流在单独的任务里使用仓库写权限读取草稿，测试任务只有读取权限。不要上传本地扫描数据、私有组件库或签名私钥。
8. 等待三个系统的核心测试和候选文件验证通过，确认主分支和待发布代码一致后，给最终提交打标签并发布为 Latest。发布后工作流从公开地址再次核对版本、更新签名、文件摘要、MCP 和临时项目重建。自动化测试未覆盖原生窗口的全部交互。

## 运行机制

自动更新默认关闭。手动检查或启用后，应用通过 HTTPS 获取 [GitHub 最新正式版清单](https://github.com/luo1227/rustspace/releases/latest/download/update.json)。清单由序列化的 payload 和 Ed25519 签名组成。payload 固定项目、stable 通道、版本和平台文件映射。每个文件包含字节数与 SHA-256。客户端只从本仓库的固定标签和预定义平台文件名生成下载地址。

- macOS arm64 使用 `RustSpace-macOS-arm64`。
- Windows x64 使用 `RustSpace-Windows-x64.exe`。
- Linux x64 使用 `RustSpace-Linux-x64`。

程序暂存文件并校验，拒绝错误签名、错误大小、错误摘要、预发布版、同版本替换和降级。更新不会自行执行刚下载的程序，用户重开后生效。Windows 在替换运行中的程序时可能短暂产生临时文件。发行应用不需要外部下载器、解压工具、OpenSSL 命令或常驻更新服务。

开发者可运行桌面程序的 `--check-update` 查询版本，或 `--verify-release` 下载到临时目录并核验，二者都不安装。换签名密钥前需要由旧密钥签署能识别新密钥的过渡版本。丢失旧密钥时，旧客户端无法信任直接换签名的新版本。
