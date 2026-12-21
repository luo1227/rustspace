//! Shared data, preferences, cleanup policy and translations.
pub mod i18n;
pub mod model;

pub const CACHES: [(&str, &str, &str); 5] = [
    (
        "registry/cache",
        "下载的包",
        "压缩包 · 下次构建可能重新下载",
    ),
    (
        "registry/src",
        "依赖源码",
        "已解包的 crate · 可从本地压缩包重新解压",
    ),
    (
        "registry/index",
        "注册表索引",
        "版本元数据 · 再次解析依赖需要联网",
    ),
    (
        "git/checkouts",
        "Git 检出副本",
        "可能包含本地编辑 · 清理前请备份",
    ),
    ("git/db", "Git 仓库", "裸仓库 · 使用 Git 依赖时需重新拉取"),
];

/// Run rustup with the same home and working directory for queries and changes.
pub fn rustup(args: &[&str]) -> std::io::Result<String> {
    use model::{cargo_home, home};
    use std::process::Command;
    let bin = cargo_home().join("bin").join(if cfg!(windows) {
        "rustup.exe"
    } else {
        "rustup"
    });
    let mut cmd = if bin.is_file() {
        Command::new(bin)
    } else {
        Command::new("rustup")
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.current_dir(home()).args(args).output()?;
    if !out.status.success() {
        return Err(std::io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
