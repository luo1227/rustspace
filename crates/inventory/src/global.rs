use crate::scan::*;
use rustspace_domain::{CACHES, i18n::tr, model::*, rustup};
use std::{collections::HashSet, fs, io};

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
    let (caches, errors) = cache_sizes(progress)?;
    report.caches = caches;
    report.errors += errors;
    inspect_tools(report, pins, progress)
}

pub(crate) fn cache_sizes(progress: &Progress) -> io::Result<(Vec<u64>, usize)> {
    let mut caches = Vec::with_capacity(CACHES.len());
    let mut errors = 0;
    for (dir, _, _) in CACHES {
        let p = cargo_home().join(dir);
        let mut meter = Meter::default();
        let n = if real_dir(p.parent().unwrap()) && real_dir(&p) {
            meter.bytes(&p, progress)?
        } else {
            0
        };
        caches.push(n);
        errors += meter.errors;
    }
    Ok((caches, errors))
}

pub(crate) fn inspect_tools(
    report: &mut Report,
    pins: &HashSet<String>,
    progress: &Progress,
) -> io::Result<()> {
    if let Err(e) = tools(report, pins, progress) {
        progress.check()?;
        report.issue = e.to_string();
        report.errors += 1
    }
    Ok(())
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
