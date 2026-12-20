# 安全反馈

如遇可能造成意外删除、越过白名单、非预期路径访问或隐私泄露的问题，请停止自动清理，保留脱敏后的操作记录，使用 [GitHub 私密报告](https://github.com/luo1227/rustspace/security/advisories/new) 联系维护者。请勿在公开 Issue 中上传私人配置、凭据或未经脱敏的路径。

请说明版本、系统、预期与实际行为，以及能在临时空目录中重现问题的最小步骤。无需提供真实项目的内容，也不要在现有项目上重复危险操作。

当前维护范围是最新公开版本。优先使用 [GitHub Releases](https://github.com/luo1227/rustspace/releases) 中的对应平台可执行文件，并对照同一版本的 SHA256SUMS 核验文件。校验失败时请勿运行。

桌面版通过内置公钥验证 GitHub Releases 清单的 Ed25519 签名，并按平台核对下载大小与 SHA-256。签名异常请停止更新并通过上方私密渠道报告。详见[更新通道说明](docs/releasing.md)。
