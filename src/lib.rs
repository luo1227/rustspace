//! RustSpace public inventory engine and policy runner.
pub mod clean;
pub mod global;
pub mod i18n;
pub mod model;
pub mod scan;

use crate::i18n::{status, tr};
use crate::{clean::*, model::*, scan::*};
use std::{fs, io, path::PathBuf};

pub fn execute(c: &mut Config, task: Task, progress: &Progress) -> io::Result<String> {
    let old = scan(c, progress)?;
    let auto = matches!(task, Task::Auto);
    let result = apply(c, &old, &task);
    if auto {
        c.last_run = now()
    }
    c.record(match &result {
        Ok(s) => s.clone(),
        Err(e) => tf!("未完成 · {e}", "Incomplete · {e}"),
    });
    c.save()?;
    result
}

pub fn command(mode: &str, mut args: impl Iterator<Item = std::ffi::OsString>) -> io::Result<bool> {
    let requested = if mode == "--lang" {
        match args.next().as_deref().and_then(|x| x.to_str()) {
            Some("zh") => Some(i18n::Language::Zh),
            Some("en") => Some(i18n::Language::En),
            _ => return Err(io::Error::other("--lang zh | --lang en")),
        }
    } else {
        None
    };
    let subcommand = requested.and_then(|_| args.next());
    let mode = subcommand
        .as_deref()
        .and_then(|x| x.to_str())
        .unwrap_or(mode);

    if matches!(mode, "--version" | "-V") {
        println!("RustSpace {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    if !matches!(mode, "--scan" | "--plan" | "--auto") {
        return Ok(false);
    }
    i18n::Language::System.activate();
    let mut c = Config::read()?;
    let language = match std::env::var("RUSTSPACE_LANG").as_deref() {
        Ok("en") => i18n::Language::En,
        Ok("zh") => i18n::Language::Zh,
        _ => c.language,
    };
    requested.unwrap_or(language).activate();
    if mode == "--scan" || mode == "--plan" {
        let paths: Vec<_> = args.map(PathBuf::from).collect();
        if !paths.is_empty() {
            c.roots = paths
        }
        let r = scan(&c, &Progress::default())?;
        let totals = r.totals();
        println!(
            "{}",
            tf!(
                "{} 项 · {} 目录 · {:.2} 秒 · {} 处无法读取",
                "Projects {} · Folders {} · {:.2} s · Read errors {}",
                r.projects.len(),
                r.scanned,
                r.elapsed,
                r.errors
            )
        );
        println!(
            "{}",
            tf!(
                "项目 {}   Cargo {}   Rustup {}",
                "Builds {}   Cargo {}   Rustup {}",
                size(totals[0]),
                size(totals[1]),
                size(totals[2])
            )
        );
        for p in &r.projects {
            let l = c.rule(p, now());
            if mode == "--plan" && l.is_none() {
                continue;
            }
            let state = if c.protected(&p.root) {
                tr("白名单", "Protected")
            } else {
                p.blocked
                    .unwrap_or_else(|| l.map_or(tr("保留", "Keep"), Level::name))
            };
            println!(
                "{}\t{}\t{}\t{}\t{}",
                size(p.total()),
                p.idle(),
                status(state),
                size(l.map_or(0, |l| p.reclaim(l))),
                p.root.display()
            )
        }
        for (i, n) in r.caches.iter().enumerate() {
            println!("{}  {}", size(*n), global::CACHES[i].0)
        }
        for t in r.tools {
            println!("{}  {}  {}", size(t.bytes), status(&t.label), t.name);
            for target in t.targets {
                println!(
                    "  {}  {}  {}",
                    size(target.bytes),
                    if target.protected {
                        tr("已保护", "Protected")
                    } else {
                        tr("扩展目标", "Extra target")
                    },
                    target.triple
                )
            }
        }
        if !r.issue.is_empty() {
            eprintln!("{}", r.issue)
        }
        return Ok(true);
    }

    fs::create_dir_all(data())?;
    let _guard = global::lock(&data().join("instance.lock"))?;
    c = Config::read()?;
    if c.due() {
        println!("{}", execute(&mut c, Task::Auto, &Progress::default())?)
    } else {
        println!(
            "{}",
            tr(
                "自动清理未开启或未到检查时间",
                "Auto cleanup is disabled or not due"
            )
        )
    }
    Ok(true)
}
#[cfg(test)]
mod tests;
