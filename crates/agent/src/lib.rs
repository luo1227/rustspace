//! Scoped, project-only operations shared by JSON CLI and the stdio MCP server.
mod files;
mod mcp;
use rustspace_cleanup::{clean::clean_eligible, global::lock};
use rustspace_domain::{i18n::Language, model::*};
use rustspace_inventory::scan::{Progress, projects_only};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Error, Result},
    path::{Path, PathBuf},
};

const PAGE: usize = 20;

fn root(path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    if !path.is_dir() || path.parent().is_none() {
        return Err(Error::other(
            "Choose a project folder, not a filesystem root",
        ));
    }
    Ok(path)
}

fn snapshot(dir: &Path) -> Result<(Config, Report)> {
    if root(dir)? != dir {
        return Err(Error::other("Root changed"));
    }
    let mut c = Config::read()?;
    let original_roots = std::mem::replace(&mut c.roots, vec![dir.to_owned()]);
    let r = projects_only(&c, &Progress::default())?;
    if r.projects.iter().any(|p| !p.root.starts_with(dir)) {
        return Err(Error::other("Project outside configured scope"));
    }
    c.roots = original_roots;
    Ok((c, r))
}

fn tier(level: Level) -> &'static str {
    match level {
        Level::Incremental => "incremental",
        Level::Debug => "debug",
        Level::All => "all",
    }
}

// A change detector, not an authorization credential. No caller-supplied path
// or tier is passed to the deletion routine.
fn plan_id(dir: &Path, c: &Config, p: &Project, level: Level) -> String {
    let mut hash = DefaultHasher::new();
    (dir, c.days, &p.root, p.updated, p.parts, tier(level)).hash(&mut hash);
    format!("{:016x}", hash.finish())
}

fn list(dir: &Path, plan: bool, offset: usize) -> Result<Value> {
    let (c, r) = snapshot(dir)?;
    let at = now();
    let mut projects = Vec::new();
    let mut count = 0;
    let mut eligible = 0;
    let mut estimate = 0;
    for p in &r.projects {
        let level = c.rule(p, at);
        let bytes = level.map_or(0, |l| p.reclaim(l));
        if level.is_some() {
            estimate += bytes;
            eligible += 1;
        } else if plan {
            continue;
        }
        count += 1;
        if count <= offset || projects.len() == PAGE {
            continue;
        }
        let mut row = json!({
            "project":p.root.strip_prefix(dir).unwrap().to_string_lossy(),
            "bytes":p.total(),"idle_days":(p.updated!=0).then(||at.saturating_sub(p.updated)/DAY),
            "protected":c.protected(&p.root),"blocked":p.blocked.map(rustspace_domain::i18n::status),
            "tier":level.map(tier),"estimated_bytes":bytes
        });
        if row["project"] == "" {
            row["project"] = json!(".")
        }
        if plan && let Some(level) = level {
            row["plan_id"] = json!(plan_id(dir, &c, p, level));
        }
        projects.push(row);
    }
    let next = offset.saturating_add(projects.len());
    Ok(
        json!({"projects":projects,"project_count":r.projects.len(),"build_bytes":r.totals()[0],
        "eligible_count":eligible,"estimated_bytes":estimate,"threshold_days":c.days,
        "read_errors":r.errors,"next_offset":(next<count).then_some(next)}),
    )
}

fn clean(dir: &Path, id: &str) -> Result<Value> {
    fs::create_dir_all(data())?;
    let _lock = lock(&data().join("instance.lock"))?;
    let (mut c, r) = snapshot(dir)?;
    let at = now();
    let mut matches = r.projects.iter().filter_map(|p| {
        let level = c.rule(p, at)?;
        (plan_id(dir, &c, p, level) == id).then_some((p, level))
    });
    let (p, level) = matches
        .next()
        .ok_or_else(|| Error::other("Stale or ineligible plan. Preview again."))?;
    if matches.next().is_some() {
        return Err(Error::other("Ambiguous plan"));
    }
    clean_eligible(&c, p, level)?;
    let bytes = p.reclaim(level);
    c.record(format!(
        "Manual cleanup · projects 1 · estimated {} · skipped 0",
        size(bytes)
    ));
    let saved = c.save().is_ok();
    Ok(
        json!({"cleaned":true, "plan_id":id, "tier":tier(level),"estimated_bytes":bytes,"history_saved":saved}),
    )
}

fn cli(args: &[OsString]) -> Result<Value> {
    let arg = |s: &OsString| {
        s.to_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::other("Invalid UTF-8"))
    };
    match args {
        [op, dir, extra @ ..] if op == "files" && extra.len() <= 3 => {
            let args = extra.iter().map(arg).collect::<Result<Vec<_>>>()?;
            let offset = match args.get(1).map(String::as_str) {
                Some("all") => None,
                Some(n) => Some(n.parse().map_err(|_| Error::other("Invalid offset"))?),
                None => Some(0),
            };
            files::list(
                &root(Path::new(dir))?,
                ".",
                args.first().map_or("all", String::as_str),
                offset,
                args.get(2).map_or("", String::as_str),
            )
        }
        [op, dir, path, id, flag] if op == "delete-file" && flag == "--confirm" => {
            files::delete(&root(Path::new(dir))?, ".", &arg(path)?, &arg(id)?)
        }
        [op, dir, extra @ ..] if (op == "scan" || op == "plan") && extra.len() <= 1 => {
            let offset = match extra.first() {
                Some(s) => s
                    .to_str()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| Error::other("Invalid offset"))?,
                None => 0,
            };
            list(&root(Path::new(dir))?, op == "plan", offset)
        }
        [op, dir, id, flag] if op == "clean" && flag == "--confirm" => {
            clean(&root(Path::new(dir))?, &id.to_string_lossy())
        }
        _ => Err(Error::other(
            "Expected --json scan|plan|files|clean|delete-file. See --help",
        )),
    }
}

/// One JSON object per line, preserving the existing paginated JSON protocol.
pub fn stream(c: &Config) -> io::Result<()> {
    use std::io::Write;
    let progress = Progress::default();
    let report = rustspace_inventory::scan::scan_stream(c, &progress, |p| {
        let row = json!({"type":"project","project":p.root.to_string_lossy(),"bytes":p.total(),"protected":c.protected(&p.root),"blocked":p.blocked.map(rustspace_domain::i18n::status)});
        let mut out = io::stdout().lock();
        if writeln!(out, "{row}").and_then(|_| out.flush()).is_err() {
            progress
                .stopped
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })?;
    let [build, cargo, rustup] = report.totals();
    writeln!(
        io::stdout().lock(),
        "{}",
        json!({"type":"complete","project_count":report.projects.len(),"build_bytes":build,"cargo_bytes":cargo,"rustup_bytes":rustup,"read_errors":report.errors,"elapsed_seconds":report.elapsed})
    )
}

pub fn run(mode: &str, args: Vec<OsString>) -> io::Result<()> {
    Language::En.activate();
    if mode == "--mcp" {
        let Some((dir, flags)) = args.split_first() else {
            return Err(Error::other("Expected --mcp DIR"));
        };
        let (mut write, mut delete) = (false, false);
        for flag in flags {
            match flag.to_str() {
                Some("--allow-clean") if !write => write = true,
                Some("--allow-delete-file") if !delete => delete = true,
                _ => {
                    return Err(Error::other(
                        "Expected --mcp DIR [--allow-clean] [--allow-delete-file]",
                    ));
                }
            }
        }
        return mcp::serve(root(Path::new(dir))?, write, delete);
    }
    match cli(&args) {
        Ok(value) => {
            println!("{value}");
            Ok(())
        }
        Err(e) => {
            println!("{}", json!({"error":e.to_string()}));
            Err(e)
        }
    }
}
