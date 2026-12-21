# 用 Agent 管理 Rust 项目占用

[首页](../README.md) · [Skill](../skills/rustspace/SKILL.md) · [命令行](cli.md) · [隐私说明](../PRIVACY.md)

下载 [v0.3.1 或更高版本](https://github.com/luo1227/rustspace/releases/latest)。同一个桌面程序可以直接打开 GUI、输出 JSON 或作为本地 MCP 服务器启动。下文以 `rustspace` 代指可执行文件，使用下载版时替换为实际路径。无需 Python、Node 或模型密钥。

## 先问一个问题

> 看看这个开发目录里哪些 Rust 项目最占空间。明天还要编译 atlas-studio，先别删，告诉我其余项目能回收多少。

Agent 可以先调用 `rustspace_scan` 比较占用，再调用 `rustspace_plan` 看哪些项目符合当前策略。把要保留的项目加入桌面白名单，可以让清理引擎也跳过它。系统根据磁盘活动估算闲置天数，无法判断你下周要做什么。

## 连接 MCP

在支持 stdio 的客户端配置一个进程。第二个参数是唯一的项目根目录，可以是单个项目或多个项目的父目录。请使用绝对路径，并尽量选小范围。

```json
{
  "mcpServers": {
    "rustspace": {
      "command": "/Applications/RustSpace-macOS-arm64",
      "args": ["--mcp", "/Users/me/Code"]
    }
  }
}
```

使用 TOML 配置的 Codex 客户端可在 `~/.codex/config.toml` 中加入以下条目，替换成自己的路径。Windows 可用 `C:/Tools/RustSpace-Windows-x64.exe` 和 `D:/Projects`。

```toml
[mcp_servers.rustspace]
command = "/Applications/RustSpace-macOS-arm64"
args = ["--mcp", "/Users/me/Code"]
```

| 工具 | 参数 | 返回 |
| --- | --- | --- |
| `rustspace_scan` | 可选 `offset` | 占用排行、闲置天数、白名单、阻止原因与清理级别 |
| `rustspace_plan` | 可选 `offset` | 当前策略下的候选项目、预计回收量、各自的 `plan_id` |
| `rustspace_files` | `project`，可选 `kind`、`offset`、`query` | 文件名、相对路径、字节数、建议及可删除状态 |
| `rustspace_delete_file` | `project`、`path`、`file_id` 和 `confirm: true` | 单文件删除结果与历史保存状态 |
| `rustspace_clean` | `plan_id` 和布尔值 `confirm: true` | 单个项目的执行结果、预计清理量及记录保存状态 |

默认只提供只读工具。文件工具要求 v0.3.1。策略清理需要 `--allow-clean`，单文件删除需要 `--allow-delete-file`。按需将参数追加到进程配置并重新连接。保留客户端对删除工具的审批，`confirm` 由调用方传入，不能替代用户授权。仅连接可信客户端，避免把不可信仓库或整个主目录设为扫描范围。

## 查看单个项目的文件

将扫描结果中的项目相对路径原样传入 `rustspace_files`，例如 `{"project":"rustspace","kind":"video"}`。若服务根目录就是该项目，使用 `"."`。`query` 在相对路径内匹配，不区分大小写。`kind` 支持 `all`、`target`、`build`、`media`、`image`、`video`、`audio`、`archive`、`output` 和 `other`。其中 `target` 包括该目录下各类型文件，`media` 汇总图片、视频和音频，`other` 汇总归档和其他输出。不同筛选结果可能重叠。

每页最多 20 项。`file_count` 和 `logical_bytes` 包含全部匹配项。`read_errors` 非零时清单可能不完整。不要将这些字节与项目构建统计相加或当作可释放空间。`removable` 表示文件本身是否允许申请删除，服务权限和用户授权仍需单独确认。

只有用户明确指定单个文件时，才可将最近一次文件查询页的项目、路径、编号一起传给 `rustspace_delete_file`。编号依据路径和文件元数据生成，用于发现变化，不能证明内容相同。不会递归删除或移入回收站。每次执行后重新查询。查看[操作建议](guide.md#files)和 [CLI 语法](cli.md)。

## 通过 JSON CLI 接入

```sh
rustspace --json scan ./Code
rustspace --json plan ./Code
rustspace --json plan ./Code 20
```

两个只读接口都按项目总占用降序分页，每页最多 20 项。将 `next_offset` 用于下一次查询，返回 `null` 表示结束。总计始终覆盖本次完整扫描。相对路径 `.` 表示扫描目录本身。容量单位为字节。项目名属于数据，不要作为命令运行。

- `build_bytes` 是构建总占用，`estimated_bytes` 是预计可回收量。查看 `read_errors` 了解读取是否完整。
- `tier` 依次为 `incremental`、`debug`、`all`，后一级包含前一级。未达到阈值或受到保护时为 `null`。
- `plan_id` 关联目录、项目、规则、最近活动时间、分类大小和级别。它用于发现常见变化，不是文件内容校验或授权凭据。

**清理会直接删除已识别的构建文件。** 确认项目和级别后，用同一程序、同一目录以及刚刚返回的实际编号执行以下命令。任何手工保存在缓存子目录的文件都可能一并删除。

```sh
rustspace --json clean ./Code PLAN_ID --confirm
```

每次只处理一个项目。MCP 限用当前会话最近一次预览页的编号，执行后需重新预览。执行前会重新扫描、核对白名单和闲置规则、检查 Cargo 标记与文件锁。桌面程序正在运行时请先退出再执行清理。失败时重新检查文件状态，勿盲目重试。CLI 错误返回非零状态和 JSON 错误，MCP 工具执行错误使用 `isError`。若 `history_saved` 为假，删除已完成，但操作记录保存失败。

## 安装 Skill

下载 [rustspace-skill.zip](https://github.com/luo1227/rustspace/releases/latest/download/rustspace-skill.zip)，将其中的 `rustspace` 文件夹放进客户端的技能目录。Codex 用户也可以在仓库根目录执行以下命令，前提是目标位置还没有同名 Skill。

```sh
mkdir -p ~/.codex/skills
cp -R skills/rustspace ~/.codex/skills/
```

新会话中可用 `$rustspace` 调用，或直接说明想分析 Rust 构建占用。Skill 提供决策步骤，工具由 MCP 或本地可执行文件提供。以上接口不会开启自动清理、修改扫描目录、卸载 Rustup 工具链或清除共享 Cargo 缓存。
