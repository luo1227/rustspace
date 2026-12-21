use crate::global;
use rustspace_domain::{
    CACHES,
    i18n::{status, tr},
    model::*,
    tf,
};
use rustspace_inventory::scan::*;
use std::{fs, io, path::PathBuf};

pub type Plan = Vec<(PathBuf, Level, u64)>;
#[derive(Clone)]
pub enum Task {
    File(PathBuf, rustspace_inventory::files::Entry),
    Projects(Plan),
    Policy(Plan),
    Cache(usize, u64),
    Tool(String),
    Target(String, String),
    Schedule(bool),
    Auto,
}
impl Task {
    pub fn description(&self) -> String {
        match self {
            Self::File(root,e)=>tf!("{}\n{} 字节 · {}。仅删除此文件，无法撤销。","{}\n{} bytes · {}. Only this file will be deleted. This cannot be undone.",root.join(&e.path).display(),e.bytes,e.advice.message()),
            Self::Projects(v)|Self::Policy(v)=>tf!("将清理 {} 个项目，预计可回收 {}。仅删除所选级别的构建产物。删除无法撤销，下次构建需要重新编译。","Clean {} project(s) and reclaim an estimated {}? Only the selected build tiers will be deleted. This cannot be undone. Rebuilding will take longer.",v.len(),size(v.iter().map(|p|p.2).sum())),
            Self::Cache(i,_) if *i >= CACHES.len() => tr("未知缓存类型", "Unknown cache category").into(),
            Self::Cache(i,n)=>tf!("移除 {} 中的全部内容（{}）。{}。删除无法撤销。","Delete everything in {} ({})? {}. This cannot be undone.",cargo_home().join(CACHES[*i].0).display(),size(*n),status(CACHES[*i].2)),
            Self::Target(name,triple)=>tf!("移除 {name} 的 {triple} 标准库。之后为该平台构建需重新安装目标。","Remove the {triple} standard library from {name}? Reinstall it to build for that target again."),
            Self::Tool(name)=>tf!("调用 rustup 卸载 {name} 及其组件。扫描范围之外的项目可能依赖此版本。","Uninstall {name} and its components with rustup? Unscanned projects might depend on this version."),
            Self::Schedule(true)=>tr("在当前账户注册每小时检查一次的系统任务。仅在开启自动清理且距上次执行已满 24 小时时清理。请将应用留在当前安装位置。","Register an hourly check for this account. Cleanup only runs when enabled and at least 24 hours after the previous run. Keep this app in its current location.").into(),
            Self::Schedule(false)=>tr("移除 RustSpace 的系统定时任务。应用内的自动清理开关保持不变。","Remove the scheduled task? In-app automatic cleanup will keep its current setting.").into(),
            Self::Auto=>tr("每隔 24 小时按当前规则删除闲置项目的构建产物。仅处理扫描范围内且不在白名单的项目。开启后立即检查一次。","Check now and every 24 hours. Remove eligible build artifacts in your scan folders. Protected projects are skipped.").into(),
        }
    }
}

/// Execute one policy-selected project, preserving the error if verification fails.
pub fn clean_eligible(c: &Config, p: &Project, level: Level) -> io::Result<()> {
    project(c, p, level, p.reclaim(level), true)
}

fn project(c: &Config, p: &Project, l: Level, n: u64, automatic: bool) -> io::Result<()> {
    let invalid = || {
        io::Error::other(tr(
            "目录受保护、正在变化或未通过校验",
            "Folder protected, modified or not verified",
        ))
    };
    if c.protected(&p.root)
        || p.blocked.is_some()
        || p.root.canonicalize()? != p.root
        || p.target != p.root.join("target")
        || !file(&p.root.join("Cargo.toml"))
        || !real_dir(&p.target)
        || !tagged(&p.target)
        || p.reclaim(l) != n
        || n == 0
    {
        return Err(invalid());
    }
    if automatic && c.rule(p, now()) != Some(l) {
        return Err(invalid());
    }
    let progress = Progress::default();
    let first = inventory(&p.root, &p.target, p.updated, &progress)?;
    if first.project.blocked.is_some() || first.project.parts != p.parts {
        return Err(invalid());
    }
    let mut guards = Vec::new();
    for profile in &first.profiles {
        if profile.canonicalize()? != *profile {
            return Err(invalid());
        }
        for lock in LOCKS {
            guards.push(global::lock(&profile.join(lock))?)
        }
    }
    let mut inv = inventory(&p.root, &p.target, p.updated, &progress)?;
    inv.profiles.sort();
    let mut old = first.profiles;
    old.sort();
    if inv.profiles != old
        || inv.project.blocked.is_some()
        || inv.project.parts != p.parts
        || inv.project.updated != p.updated
    {
        return Err(invalid());
    }
    for (stage, path) in inv.units {
        if stage as usize > l as usize {
            continue;
        }
        if path.canonicalize()? != path || !path.starts_with(&p.target) || c.protected(&path) {
            return Err(invalid());
        }
        if real_dir(&path) {
            fs::remove_dir_all(path)?
        } else if file(&path) {
            fs::remove_file(path)?
        } else {
            return Err(invalid());
        }
    }
    Ok(())
}
pub fn apply(c: &Config, r: &Report, task: &Task) -> io::Result<String> {
    match task {
        Task::File(root, row) => {
            let bytes = crate::single::delete(c, root, &row.path, &row.id())?;
            Ok(tf!(
                "已删除单个文件 · {} · {}",
                "Deleted one file · {} · {}",
                row.path.display(),
                size(bytes)
            ))
        }
        Task::Schedule(_) => Err(io::Error::other(tr(
            "请在策略页面设置后台任务",
            "Configure the schedule in Cleanup policy",
        ))),
        Task::Cache(i, n) => {
            global::clean_cache(*i, *n)?;
            Ok(tf!(
                "已清理 {} · {}",
                "Cleaned {} · {}",
                status(CACHES[*i].1),
                size(*n)
            ))
        }
        Task::Target(name, triple) => {
            global::remove_target(name, triple, r)?;
            Ok(tf!(
                "已移除 {name} 的 {triple}",
                "Removed {triple} from {name}"
            ))
        }
        Task::Tool(name) => {
            global::uninstall(name, r)?;
            Ok(tf!("已卸载 {name}", "Uninstalled {name}"))
        }
        Task::Projects(_) | Task::Policy(_) | Task::Auto => {
            let auto = matches!(task, Task::Auto);
            let candidates = if let Task::Projects(v) | Task::Policy(v) = task {
                v
            } else {
                &r.plans(c)
            };
            let mut total = 0;
            let mut count = 0;
            let mut skipped = 0;
            let mut last = String::new();
            for (path, level, n) in candidates {
                let result = r
                    .projects
                    .iter()
                    .find(|p| p.root == *path)
                    .ok_or_else(|| io::Error::other(tr("找不到项目", "Project not found")))
                    .and_then(|p| {
                        project(c, p, *level, *n, auto || matches!(task, Task::Policy(_)))
                    });
                match result {
                    Ok(()) => {
                        count += 1;
                        total += n
                    }
                    Err(e) => {
                        skipped += 1;
                        last = format!(" · {} {e}", path.display());
                    }
                }
            }
            Ok(tf!(
                "{}清理 {} 个项目 · 预计 {} · 跳过 {}{}",
                "{} cleanup · projects {} · estimated {} · skipped {}{}",
                if auto {
                    tr("自动", "Automatic")
                } else {
                    tr("手动", "Manual")
                },
                count,
                size(total),
                skipped,
                last
            ))
        }
    }
}
