# 命令行与自动化

[首页](../README.md) · [桌面图文教程](guide.md)

仓库根目录是独立的 Rust 库和命令行程序，只使用公开依赖。安装稳定版 Rust 后，在仓库根目录运行以下命令。

```sh
cargo build --release --locked
cargo run --release --locked -- --scan .
cargo run --release --locked -- --plan .
```

macOS 和 Linux 的可执行文件位于 `target/release/rustspace`。Windows 为 `target\release\rustspace.exe`。如果需要在任意目录使用命令，可以运行 `cargo install --locked --path .`。

## Agent 接口

`rustspace --json scan DIR` 和 `rustspace --json plan DIR` 提供只读分页 JSON，`rustspace --mcp DIR` 启动只读 stdio 服务。单项目授权执行、MCP 客户端示例与 Skill 安装见 [Agent 指南](agent.md)。

## 流式扫描（v0.3.1）

```sh
rustspace --stream ./Code
```

每完成一个项目就输出一行 JSON 并刷新，`type` 为 `project`。各项目并发统计，顺序可能变化，`project` 字段是绝对路径。只有最后一行 `type` 为 `complete`，包含项目数、各类占用、读取错误及总耗时。没有结束行时请按未完成处理。此命令与 `--scan` 一样会统计共享缓存和工具链，只读取数据。原有 JSON 分页、MCP 和清理计划仍以完整扫描结果为准。

## 文件明细（v0.3.1）

```sh
rustspace --json files ./my-project
rustspace --json files ./my-project video
rustspace --json files ./my-project image 0 docs
rustspace --json files ./my-project target 20
rustspace --json files ./my-project all all > files.json
```

语法为 `files PROJECT [KIND] [OFFSET|all] [QUERY]`。目录应直接包含 Cargo.toml。默认每页 20 项。第二个 `all` 表示一次输出全部匹配项，大项目建议分页。范围和建议见[图文教程](guide.md#files)。

仅在确认要永久删除该文件后，使用同一版本程序执行 `rustspace --json delete-file PROJECT PATH FILE_ID --confirm`。传入本次明细返回的完整相对路径和编号。命令只处理一个文件，若路径、编号或保护状态不符会拒绝执行。

## 命令

输出语言的优先顺序为 `--lang zh|en`、`RUSTSPACE_LANG` 环境变量、已保存的语言、系统语言。命令行指定语言只影响本次运行。

```sh
rustspace --lang en --scan .
rustspace --lang zh --plan .
```

桌面可执行文件另支持 `--check-update`（查询 GitHub 正式版）和 `--verify-release`（将程序下载到临时目录校验后删除）。这两个诊断命令都不替换当前程序。独立构建的 CLI 不带更新模块。

| 命令 | 行为 |
| --- | --- |
| `rustspace --version` | 打印版本号 |
| `rustspace --scan [目录…]` | 只读。列出所有发现的项目、全局缓存和工具链 |
| `rustspace --plan [目录…]` | 只读。只列出符合当前分级规则的项目，仍显示全局资源的统计 |
| `rustspace --auto` | 仅当已启用自动清理且已到检查时间时，按持久化范围执行清理 |

扫描支持多个目录。省略目录时使用保存的配置，首次默认为用户主目录。命令行指定的扫描目录只影响本次查询，不会修改自动清理范围。切勿根据一次局部预览推断其他目录的清理结果。

```sh
rustspace --scan "$HOME/Code" "$HOME/Work"
rustspace --plan "$HOME/Code"
```

```powershell
rustspace --scan "D:\Projects" "E:\Rust"
```

项目行以制表符分隔，从左到右为占用量、最近活动、策略或保护状态、预计可回收量和路径。全局资源的大小只用于查看。没有同时处理全局缓存和项目的自动删除命令。

## 用配置文件保存规则

建议优先使用桌面版「目录与白名单」和「清理策略」。只使用 CLI 时，也可以在退出桌面版后编辑 `~/.rustspace/settings.json`。Windows 下位于 `%USERPROFILE%\.rustspace\settings.json`。

以下是一个**关闭自动清理**的最小示例。请将路径换成本机绝对路径。已有配置请只修改相关字段，保留历史、外观和上次运行时间。

```json
{
  "roots": ["/Projects"],
  "protect": ["/Projects/orbit-engine"],
  "days": [7, 15, 30],
  "auto": false
}
```

Windows 路径在 JSON 中写为 `"D:\\Projects"`。天数必须在 1 到 3650 之间并严格递增。受保护的目录、其子项目和共享构建目录的上级项目都会跳过。先运行不带路径参数的 `rustspace --plan`，核对全部范围。

确认后才将 `auto` 改为 `true`。此时首次执行 `rustspace --auto` 可能立即删除符合条件的缓存，之后每满 24 小时才再次执行。该命令仅运行一次。可由任务调度器定期调用，或在桌面版中注册任务。程序使用实例锁，桌面版开启时由它自行检查。

## 环境与排错

- `CARGO_HOME` 和 `RUSTUP_HOME` 指定要统计的全局目录。桌面快捷方式与登录终端的环境变量可能不同，请核对页面上方的路径。
- `RUSTSPACE_HOME` 指定应用配置目录，适合隔离测试。启用该变量时不注册系统任务。
- 提示目录正在使用时，先检查其他 RustSpace 实例及 Cargo 构建任务。不要强行删除锁文件。
- 使用桌面版移除系统任务后再移动安装位置。详情见[自动清理教程](guide.md#6-需要时开启自动清理)。
