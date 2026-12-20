//! RustSpace public inventory engine and policy runner.
pub mod clean;
pub mod global;
pub mod model;
pub mod scan;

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
        Err(e) => format!("未完成 · {e}"),
    });
    c.save()?;
    result
}

pub fn command(mode: &str, args: impl Iterator<Item = std::ffi::OsString>) -> io::Result<bool> {
    if matches!(mode, "--version" | "-V") {
        println!("RustSpace {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    if !matches!(mode, "--scan" | "--plan" | "--auto") {
        return Ok(false);
    }
    let mut c = Config::read()?;
    if mode == "--scan" || mode == "--plan" {
        let paths: Vec<_> = args.map(PathBuf::from).collect();
        if !paths.is_empty() {
            c.roots = paths
        }
        let r = scan(&c, &Progress::default())?;
        let totals = r.totals();
        println!(
            "{} 项 · {} 目录 · {:.2} 秒 · {} 处无法读取",
            r.projects.len(),
            r.scanned,
            r.elapsed,
            r.errors
        );
        println!(
            "项目 {}   Cargo {}   Rustup {}",
            size(totals[0]),
            size(totals[1]),
            size(totals[2])
        );
        for p in &r.projects {
            let l = c.rule(p, now());
            if mode == "--plan" && l.is_none() {
                continue;
            }
            let status = if c.protected(&p.root) {
                "白名单"
            } else {
                p.blocked.unwrap_or_else(|| l.map_or("保留", Level::name))
            };
            println!(
                "{}\t{}\t{}\t{}\t{}",
                size(p.total()),
                p.idle(),
                status,
                size(l.map_or(0, |l| p.reclaim(l))),
                p.root.display()
            )
        }
        for (i, n) in r.caches.iter().enumerate() {
            println!("{}  {}", size(*n), global::CACHES[i].0)
        }
        for t in r.tools {
            println!("{}  {}  {}", size(t.bytes), t.label, t.name);
            for target in t.targets {
                println!(
                    "  {}  {}  {}",
                    size(target.bytes),
                    if target.protected {
                        "已保护"
                    } else {
                        "扩展目标"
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
        println!("自动清理未开启或未到检查时间")
    }
    Ok(true)
}
#[cfg(test)]
mod tests;
