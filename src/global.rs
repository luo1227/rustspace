use crate::i18n::tr;
use crate::{model::*, scan::*};
use std::{
    collections::HashSet,
    fs::{self, File},
    io,
    path::Path,
    process::Command,
};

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
pub fn lock(path: &Path) -> io::Result<File> {
    if path.symlink_metadata().is_ok() && !file(path) {
        return Err(io::Error::other(tr("锁文件异常", "Invalid lock file")));
    }
    let f = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    f.try_lock()
        .map_err(|_| io::Error::other(tr("目录正在使用，已跳过", "Folder in use. Skipped.")))?;
    Ok(f)
}
fn rustup(args: &[&str]) -> io::Result<String> {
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
        return Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
fn state(
    name: &str,
    flags: &str,
    overrides: Option<&str>,
    pins: &HashSet<String>,
    linked: bool,
) -> (&'static str, bool) {
    if linked {
        return ("链接工具链", true);
    }
    if flags.contains("default") {
        return ("默认工具链", true);
    }
    if flags.contains("active") {
        return ("正在使用", true);
    }
    if !flags.trim().is_empty() || overrides.is_none() {
        return ("状态未知", true);
    }
    if overrides
        .unwrap_or("")
        .lines()
        .any(|s| s.split_whitespace().last() == Some(name))
    {
        return ("目录覆盖", true);
    }
    if pins
        .iter()
        .any(|p| name == p || name.strip_prefix(p).is_some_and(|ext| ext.starts_with('-')))
    {
        return ("项目指定", true);
    }
    ("可卸载", false)
}
fn tools(report: &mut Report, pins: &HashSet<String>, progress: &Progress) -> io::Result<()> {
    let path = rust_home().join("toolchains");
    if !path.is_dir() {
        report.issue = tr(
            "未发现 Rustup 工具链目录",
            "Rustup toolchains folder not found",
        )
        .into();
        return Ok(());
    }
    let list = rustup(&["toolchain", "list"]);
    let overrides = rustup(&["override", "list"]).ok();
    if list.is_err() || overrides.is_none() {
        report.issue = tr(
            "无法确认 Rustup 状态，已禁用卸载",
            "Rustup status unavailable. Uninstall disabled.",
        )
        .into()
    }
    for e in fs::read_dir(&path)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        let flags = list
            .as_ref()
            .ok()
            .and_then(|list| {
                list.lines()
                    .find(|s| s.split_whitespace().next() == Some(&name))
            })
            .and_then(|s| s.strip_prefix(&name))
            .unwrap_or("unknown");
        let (label, locked) = state(
            &name,
            flags,
            overrides.as_deref(),
            pins,
            !real_dir(&e.path()),
        );
        let mut meter = Meter::default();
        let bytes = meter.bytes(&e.path(), progress)?;
        report.errors += meter.errors;
        let mut targets = Vec::new();
        if matches!(
            label,
            "默认工具链" | "正在使用" | "可卸载" | "项目指定" | "目录覆盖"
        ) && !name.starts_with('-')
            && let Ok(list) = rustup(&["target", "list", "--installed", "--toolchain", &name])
        {
            for triple in list.lines().map(str::trim) {
                if triple.is_empty()
                    || triple.starts_with('-')
                    || !triple
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                    || triple.contains("..")
                {
                    continue;
                }
                let dir = e.path().join("lib/rustlib").join(triple);
                let mut sub = Meter::default();
                let bytes = sub.bytes(&dir, progress)?;
                let protected = sub.errors > 0
                    || !real_dir(&dir)
                    || name.ends_with(triple)
                    || pins.contains(&format!("target:{triple}"));
                targets.push(Target {
                    triple: triple.to_owned(),
                    bytes,
                    protected,
                });
            }
        }
        report.tools.push(Tool {
            targets,
            name,
            label: label.into(),
            locked: locked || meter.errors > 0,
            bytes,
        });
    }
    report.tools.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(())
}
pub fn inspect(report: &mut Report, pins: &HashSet<String>, progress: &Progress) -> io::Result<()> {
    for (dir, _, _) in CACHES {
        let p = cargo_home().join(dir);
        let mut meter = Meter::default();
        let n = if real_dir(p.parent().unwrap()) && real_dir(&p) {
            meter.bytes(&p, progress)?
        } else {
            0
        };
        report.caches.push(n);
        report.errors += meter.errors;
    }
    if let Err(e) = tools(report, pins, progress) {
        progress.check()?;
        report.issue = e.to_string();
        report.errors += 1
    }
    Ok(())
}
pub fn clean_cache(index: usize, expected: u64) -> io::Result<()> {
    let base = cargo_home();
    let dir = base.join(CACHES[index].0);
    if expected == 0
        || !base.is_absolute()
        || !real_dir(&base)
        || !real_dir(dir.parent().unwrap())
        || !real_dir(&dir)
    {
        return Err(io::Error::other(tr(
            "缓存路径异常或包含链接",
            "Invalid cache path or link",
        )));
    }
    let _read = lock(&base.join(".package-cache"))?;
    let _write = lock(&base.join(".package-cache-mutate"))?;
    let mut meter = Meter::default();
    if meter.bytes(&dir, &Progress::default())? != expected || meter.errors > 0 {
        return Err(io::Error::other(tr(
            "缓存已变化，请重新扫描",
            "Cache changed. Scan again.",
        )));
    }
    fs::remove_dir_all(dir)
}
pub fn remove_target(name: &str, triple: &str, report: &Report) -> io::Result<()> {
    if !report.tools.iter().any(|t| {
        t.name == name
            && t.targets
                .iter()
                .any(|target| target.triple == triple && !target.protected)
    }) {
        return Err(io::Error::other(tr(
            "无法移除主机或受保护的目标平台",
            "Cannot remove a host or protected target",
        )));
    }
    rustup(&["target", "remove", "--toolchain", name, triple]).map(|_| ())
}
pub fn uninstall(name: &str, report: &Report) -> io::Result<()> {
    if name.starts_with('-') || !report.tools.iter().any(|t| t.name == name && !t.locked) {
        return Err(io::Error::other(tr(
            "受保护或状态未知的工具链",
            "Protected or unknown toolchain",
        )));
    }
    rustup(&["toolchain", "uninstall", name]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safeguards() {
        let pins = HashSet::from(["nightly".into()]);
        for (n, f, o, link) in [
            ("stable", "(active, default)", Some(""), false),
            ("beta", "(active)", Some(""), false),
            ("nightly-x86", "", Some(""), false),
            ("test", "", Some("my folder test"), false),
            ("test", "", None, false),
            ("test", "", Some(""), true),
        ] {
            assert!(state(n, f, o, &pins, link).1)
        }
        assert!(!state("beta-x86", "", Some(""), &pins, false).1);
    }
}
