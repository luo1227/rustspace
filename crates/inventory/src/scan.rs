#[cfg(target_os = "macos")]
mod bulk;
use crate::global;
use rustspace_domain::{i18n::tr, model::*, tf};
use std::{
    collections::HashSet,
    fs::{self, Metadata},
    io,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
    time::{Instant, UNIX_EPOCH},
};

#[derive(Default)]
pub struct Progress {
    pub stopped: AtomicBool,
    pub dirs: AtomicUsize,
    pub found: AtomicUsize,
}
impl Progress {
    pub fn check(&self) -> io::Result<()> {
        if self.stopped.load(Relaxed) {
            Err(io::Error::other(tr("扫描已取消", "Scan canceled")))
        } else {
            Ok(())
        }
    }
}
pub fn link(m: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    m.is_symlink()
}
pub fn real_dir(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.is_dir() && !link(&m))
}
pub fn file(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.is_file() && !link(&m))
}
pub fn modified(m: &Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}
#[derive(Default)]
pub struct Meter {
    #[cfg(target_os = "macos")]
    buffer: Vec<u8>,
    #[cfg(unix)]
    seen: HashSet<(u64, u64)>,
    pub updated: u64,
    pub errors: usize,
}
impl Meter {
    fn count(&mut self, m: &Metadata) -> u64 {
        self.updated = self.updated.max(modified(m));
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if m.nlink() > 1 && !self.seen.insert((m.dev(), m.ino())) {
                return 0;
            }
            m.blocks() * 512
        }
        #[cfg(not(unix))]
        {
            m.len()
        }
    }
    // Keep the directory open and stat names relative to its descriptor. This
    // avoids allocating and resolving the full project path for each artifact.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn bytes(&mut self, path: &Path, progress: &Progress) -> io::Result<u64> {
        use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, open, statat};
        use std::os::unix::ffi::OsStrExt;
        progress.check()?;
        let Ok(meta) = path.symlink_metadata() else {
            self.errors += 1;
            return Ok(0);
        };
        if meta.is_file() {
            return Ok(self.count(&meta));
        }
        if !meta.is_dir() {
            return Ok(0);
        }
        let mut pending = vec![path.to_owned()];
        let mut total = 0;
        while let Some(path) = pending.pop() {
            progress.check()?;
            progress.dirs.fetch_add(1, Relaxed);
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let Ok(fd) = open(&path, flags, Mode::empty()) else {
                self.errors += 1;
                continue;
            };
            #[cfg(target_os = "macos")]
            let fd = match bulk::read(self, &fd, &path, &mut pending, progress)? {
                Some(bytes) => {
                    total += bytes;
                    continue;
                }
                None => match open(&path, flags, Mode::empty()) {
                    Ok(reopened) => reopened,
                    Err(_) => {
                        self.errors += 1;
                        continue;
                    }
                },
            };
            let Ok(mut dir) = Dir::new(fd) else {
                self.errors += 1;
                continue;
            };
            while let Some(item) = dir.read() {
                progress.check()?;
                let Ok(item) = item else {
                    self.errors += 1;
                    continue;
                };
                let name = item.file_name();
                if matches!(name.to_bytes(), b"." | b"..") {
                    continue;
                }
                let Ok(m) = statat(dir.fd()?, name, AtFlags::SYMLINK_NOFOLLOW) else {
                    self.errors += 1;
                    continue;
                };
                match FileType::from_raw_mode(m.st_mode) {
                    FileType::Directory => {
                        pending.push(path.join(std::ffi::OsStr::from_bytes(name.to_bytes())))
                    }
                    FileType::RegularFile => {
                        self.updated = self.updated.max(m.st_mtime.max(0) as u64);
                        #[allow(clippy::unnecessary_cast)]
                        let key = (m.st_dev as u64, m.st_ino as u64);
                        if m.st_nlink <= 1 || self.seen.insert(key) {
                            total += m.st_blocks as u64 * 512
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(total)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    pub fn bytes(&mut self, path: &Path, progress: &Progress) -> io::Result<u64> {
        let mut total = 0;
        let mut pending = vec![path.to_owned()];
        while let Some(dir) = pending.pop() {
            progress.check()?;
            let Ok(m) = dir.symlink_metadata() else {
                self.errors += 1;
                continue;
            };
            if link(&m) {
                continue;
            }
            if m.is_file() {
                total += self.count(&m);
                continue;
            }
            if !m.is_dir() {
                continue;
            }
            progress.dirs.fetch_add(1, Relaxed);
            let Ok(entries) = fs::read_dir(&dir) else {
                self.errors += 1;
                continue;
            };
            for entry in entries {
                progress.check()?;
                let Ok(entry) = entry else {
                    self.errors += 1;
                    continue;
                };
                let Ok(meta) = entry.metadata() else {
                    self.errors += 1;
                    continue;
                };
                if link(&meta) {
                    continue;
                }
                if meta.is_dir() {
                    pending.push(entry.path())
                } else if meta.is_file() {
                    total += self.count(&meta)
                }
            }
        }
        Ok(total)
    }
}
pub fn tagged(dir: &Path) -> bool {
    let tag = dir.join("CACHEDIR.TAG");
    file(&tag)
        && tag.metadata().is_ok_and(|m| m.len() < 4096)
        && fs::read_to_string(tag).is_ok_and(|s| {
            s.starts_with("Signature: 8a477f597d28d172789f06886806bc55") && s.contains("cargo")
        })
}
pub const LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];
pub struct Inventory {
    pub project: Project,
    pub units: Vec<(Level, PathBuf)>,
    pub profiles: Vec<PathBuf>,
}
impl Inventory {
    fn add<const COLLECT: bool>(
        &mut self,
        path: PathBuf,
        level: Option<Level>,
        m: &mut Meter,
        progress: &Progress,
    ) -> io::Result<()> {
        let n = m.bytes(&path, progress)?;
        self.project.parts[level.map_or(3, |v| v as usize)] += n;
        if COLLECT && let Some(l) = level {
            self.units.push((l, path))
        }
        Ok(())
    }
    fn visit<const COLLECT: bool>(
        &mut self,
        dir: &Path,
        cross: bool,
        m: &mut Meter,
        progress: &Progress,
    ) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            let name = path.file_name().unwrap().to_string_lossy();
            if real_dir(&path) && LOCKS.iter().any(|lock| file(&path.join(lock))) {
                self.profiles.push(path.clone());
                for item in fs::read_dir(&path)? {
                    let p = item?.path();
                    let key = p.file_name().unwrap().to_string_lossy();
                    if LOCKS.contains(&key.as_ref()) {
                        continue;
                    }
                    let stage = if real_dir(&p) && key == "incremental" {
                        Some(Level::Incremental)
                    } else if (real_dir(&p)
                        && matches!(
                            key.as_ref(),
                            "build" | "deps" | "examples" | ".fingerprint" | "native"
                        ))
                        || (file(&p)
                            && (key.ends_with(".d")
                                || (matches!(
                                    p.extension().and_then(|s| s.to_str()),
                                    None | Some(
                                        "rlib"
                                            | "so"
                                            | "exe"
                                            | "dll"
                                            | "dylib"
                                            | "a"
                                            | "lib"
                                            | "wasm"
                                            | "pdb"
                                    )
                                ) && file(&p.with_extension("d")))))
                    {
                        Some(if name == "debug" {
                            Level::Debug
                        } else {
                            Level::All
                        })
                    } else {
                        None
                    };
                    self.add::<COLLECT>(p, stage, m, progress)?;
                }
            } else if !cross
                && name.matches('-').count() >= 2
                && real_dir(&path)
                && ["debug", "release"]
                    .iter()
                    .any(|profile| real_dir(&path.join(profile)))
            {
                self.visit::<COLLECT>(&path, true, m, progress)?;
            } else {
                let stage = if name == "doc"
                    && real_dir(&path)
                    && file(&dir.join(".rustdoc_fingerprint.json"))
                    && real_dir(&path.join("static.files"))
                {
                    Some(Level::All)
                } else {
                    None
                };
                self.add::<COLLECT>(path, stage, m, progress)?;
            }
        }
        Ok(())
    }
}
pub fn inventory(
    root: &Path,
    target: &Path,
    source: u64,
    progress: &Progress,
) -> io::Result<Inventory> {
    inspect_project::<true>(root, target, source, progress)
}

// Normal scans only need totals. Keep paths to individual artifacts exclusively
// for the cleanup rechecks, using the very same classification and size logic.
fn inspect_project<const COLLECT: bool>(
    root: &Path,
    target: &Path,
    source: u64,
    progress: &Progress,
) -> io::Result<Inventory> {
    let mut inv = Inventory {
        project: Project {
            root: root.to_owned(),
            target: target.to_owned(),
            updated: source,
            ..Default::default()
        },
        units: vec![],
        profiles: vec![],
    };
    let mut m = Meter::default();
    if !real_dir(target) {
        inv.project.blocked = Some(if target.symlink_metadata().is_ok() {
            "链接或非目录"
        } else {
            "无独立构建"
        });
    } else {
        inv.visit::<COLLECT>(target, false, &mut m, progress)?;
        inv.project.updated = source.max(m.updated);
        inv.project.blocked = if m.errors > 0 {
            Some("读取不完整")
        } else if target != root.join("target") {
            Some("自定义构建目录")
        } else if std::env::current_exe().is_ok_and(|exe| exe.starts_with(target)) {
            Some("本程序运行中")
        } else if !tagged(target) {
            Some("缺少 Cargo 标记")
        } else if inv.profiles.is_empty() {
            Some("无构建配置")
        } else {
            None
        };
    }
    Ok(inv)
}

fn source(name: &str) -> bool {
    matches!(
        name,
        "Cargo.toml" | "Cargo.lock" | "rust-toolchain" | "rust-toolchain.toml" | "config.toml"
    ) || name.ends_with(".rs")
}
fn ignore(path: &Path) -> bool {
    matches!(
        path.to_str(),
        Some(
            "/proc"
                | "/sys"
                | "/dev"
                | "/run"
                | "/System/Volumes/Data"
                | "/System/Volumes/Preboot"
                | "/System/Volumes/VM"
                | "/System/Volumes/Update"
        )
    ) || matches!(
        path.file_name().and_then(|s| s.to_str()),
        Some(
            ".git"
                | ".hg"
                | ".svn"
                | ".Trash"
                | ".Trashes"
                | "$Recycle.Bin"
                | "System Volume Information"
        )
    )
}
type Candidate = (PathBuf, PathBuf, u64, bool);
struct Discover<'a> {
    progress: &'a Progress,
    report: Report,
    skip: Vec<PathBuf>,
    pins: HashSet<String>,
    seen: HashSet<PathBuf>,
    queue: mpsc::SyncSender<Candidate>,
}
impl Discover<'_> {
    fn pin(&mut self, p: &Path) {
        if !file(p) || !p.metadata().is_ok_and(|m| m.len() < 65536) {
            return;
        }
        if let Ok(s) = fs::read_to_string(p) {
            if let Ok(t) = s.parse::<toml::Table>() {
                if let Some(targets) = t
                    .get("toolchain")
                    .and_then(|v| v.get("targets"))
                    .and_then(|v| v.as_array())
                {
                    for triple in targets.iter().filter_map(|v| v.as_str()) {
                        self.pins.insert(format!("target:{triple}"));
                    }
                }
                if let Some(channel) = t
                    .get("toolchain")
                    .and_then(|v| v.get("channel"))
                    .and_then(|v| v.as_str())
                {
                    self.pins.insert(channel.into());
                }
            } else if !s.trim().is_empty() {
                self.pins.insert(s.trim().into());
            }
        }
    }
    // Postorder propagates the most recent member edit to the workspace root.
    fn walk(&mut self, path: &Path, depth: usize) -> io::Result<u64> {
        self.progress.check()?;
        if depth > 256 {
            self.report.errors += 1;
            return Ok(0);
        }
        self.progress.dirs.fetch_add(1, Relaxed);
        let start_errors = self.report.errors;
        let Ok(entries) = fs::read_dir(path) else {
            self.report.errors += 1;
            return Ok(0);
        };
        let mut children = vec![];
        let mut manifest = false;
        let mut marker = false;
        let mut updated = 0;
        for e in entries {
            self.progress.check()?;
            let Ok(e) = e else {
                self.report.errors += 1;
                continue;
            };
            let Ok(t) = e.file_type() else {
                self.report.errors += 1;
                continue;
            };
            if t.is_symlink() {
                continue;
            }
            if t.is_dir() {
                let p = e.path();
                if !ignore(&p) && !self.skip.contains(&p) && (!cfg!(windows) || real_dir(&p)) {
                    children.push(p)
                }
            } else if t.is_file() {
                let name = e.file_name();
                let name = name.to_string_lossy();
                if name == "CACHEDIR.TAG" {
                    marker = true
                }
                if name == "Cargo.toml" {
                    manifest = true
                }
                if source(&name) {
                    if let Ok(m) = e.metadata() {
                        updated = updated.max(modified(&m))
                    } else {
                        self.report.errors += 1
                    }
                    if name.starts_with("rust-toolchain") {
                        self.pin(&e.path())
                    }
                }
            }
        }
        if !manifest && marker && tagged(path) {
            self.push(path, path, 0, false)?;
            return Ok(0);
        }
        for child in children {
            if manifest && child.file_name().is_some_and(|s| s == "target") {
                continue;
            }
            updated = updated.max(self.walk(&child, depth + 1)?);
        }
        if manifest {
            self.push(
                path,
                &path.join("target"),
                updated,
                self.report.errors > start_errors,
            )?
        }
        Ok(updated)
    }
    fn push(
        &mut self,
        root: &Path,
        target: &Path,
        updated: u64,
        incomplete: bool,
    ) -> io::Result<()> {
        if !self.seen.insert(target.to_owned()) {
            return Ok(());
        }
        self.progress.found.fetch_add(1, Relaxed);
        self.queue
            .send((root.to_owned(), target.to_owned(), updated, incomplete))
            .map_err(|_| io::Error::other(tr("扫描已取消", "Scan canceled")))?;
        Ok(())
    }
}
pub fn scan(c: &Config, progress: &Progress) -> io::Result<Report> {
    scan_stream(c, progress, |_| {})
}

/// Restrict discovery to project builds and skip global caches and rustup processes.
pub fn projects_only(c: &Config, progress: &Progress) -> io::Result<Report> {
    scan_inner(c, progress, false, &|_| {})
}

/// Reports completed projects in discovery/measurement order. Callbacks may run
/// concurrently. Only the final report includes global resources and is sorted.
pub fn scan_stream(
    c: &Config,
    progress: &Progress,
    emit: impl Fn(&Project) + Sync,
) -> io::Result<Report> {
    scan_inner(c, progress, true, &emit)
}

fn scan_inner(
    c: &Config,
    progress: &Progress,
    globals: bool,
    emit: &(impl Fn(&Project) + Sync),
) -> io::Result<Report> {
    let start = Instant::now();
    let skip = [
        cargo_home().join("registry"),
        cargo_home().join("git"),
        rust_home().join("toolchains"),
        data(),
    ]
    .into_iter()
    .filter_map(|p| p.canonicalize().ok())
    .collect();
    let (queue, rx) = mpsc::sync_channel(64);
    let rx = Mutex::new(rx);
    let mut d = Discover {
        progress,
        queue,
        skip,
        pins: HashSet::new(),
        seen: HashSet::new(),
        report: Report::default(),
    };
    let mut roots = Vec::<PathBuf>::new();
    for root in &c.roots {
        match root.canonicalize() {
            Ok(p) if p.is_dir() => {
                if !roots.iter().any(|v| p.starts_with(v)) {
                    roots.retain(|v| !v.starts_with(&p));
                    roots.push(p)
                }
            }
            _ => {
                d.report.errors += 1;
                d.report.issue = tf!("无法访问 {}", "Cannot access {}", root.display());
            }
        }
    }
    // One bounded producer, with the existing four-way I/O budget shared
    // between project measurement and the independent Cargo cache walk.
    let workers = std::thread::available_parallelism()
        .map_or(2, usize::from)
        .clamp(2, 4)
        - usize::from(globals);
    let projects = Mutex::new(Vec::new());
    let mut report = std::thread::scope(|scope| -> io::Result<Report> {
        let cache = globals.then(|| scope.spawn(|| global::cache_sizes(progress)));
        let rx = &rx;
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let Ok((root, target, updated, incomplete)) = rx.lock().unwrap().recv() else {
                        break;
                    };
                    // Drain the channel on cancellation so a blocked producer can exit.
                    if progress.stopped.load(Relaxed) {
                        continue;
                    }
                    let mut project = inspect_project::<false>(&root, &target, updated, progress)
                        .map(|inv| inv.project)
                        .unwrap_or_else(|_| Project {
                            root,
                            target,
                            updated,
                            blocked: Some("读取不完整"),
                            ..Default::default()
                        });
                    if incomplete {
                        project.blocked = Some("读取不完整")
                    }
                    if !progress.stopped.load(Relaxed) {
                        emit(&project);
                        projects.lock().unwrap().push(project);
                    }
                }
            });
        }
        let discovered = roots.into_iter().try_for_each(|root| {
            if !d.skip.iter().any(|s| root.starts_with(s)) {
                d.walk(&root, 0)?;
            }
            Ok::<_, io::Error>(())
        });
        // Close even on scan error, before waiting on scoped workers.
        drop(d.queue);
        drop(d.seen);
        discovered?;
        progress.check()?;
        if let Some(cache) = cache {
            global::inspect_tools(&mut d.report, &d.pins, progress)?;
            let (sizes, errors) = cache
                .join()
                .map_err(|_| io::Error::other("Cache scan interrupted"))??;
            d.report.caches = sizes;
            d.report.errors += errors;
        }
        Ok(d.report)
    })?;
    report.projects = projects.into_inner().unwrap();
    report.errors += report
        .projects
        .iter()
        .filter(|p| p.blocked == Some("读取不完整"))
        .count();
    sort_projects(&mut report.projects);
    progress.check()?;
    report.scanned = progress.dirs.load(Relaxed);
    report.elapsed = start.elapsed().as_secs_f32();
    Ok(report)
}

pub fn sort_projects(projects: &mut [Project]) {
    projects.sort_unstable_by(|a, b| b.total().cmp(&a.total()).then_with(|| a.root.cmp(&b.root)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_is_incremental_bounded_and_cancelable() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        for i in 0..160 {
            let p = root.join(format!("demo-{i}"));
            fs::create_dir(&p).unwrap();
            fs::write(p.join("Cargo.toml"), "").unwrap();
        }
        let c = Config {
            roots: vec![root.clone(), root.join("demo-1")],
            ..Default::default()
        };
        let streamed = Mutex::new(Vec::new());
        let progress = Progress::default();
        let report = scan_inner(&c, &progress, false, &|p| {
            let mut rows = streamed.lock().unwrap();
            if rows.is_empty() {
                assert!(progress.found.load(Relaxed) < 160)
            }
            rows.push(p.clone());
        })
        .unwrap();
        let mut rows = streamed.into_inner().unwrap();
        sort_projects(&mut rows);
        assert_eq!(rows.len(), 160);
        assert_eq!(report.projects.len(), rows.len());
        for (a, b) in rows.iter().zip(report.projects) {
            assert_eq!(a.root, b.root);
            assert_eq!(a.parts, b.parts)
        }
        let progress = Progress::default();
        assert!(
            scan_inner(&c, &progress, false, &|_| progress
                .stopped
                .store(true, Relaxed))
            .is_err()
        );
    }

    #[test]
    fn metering_matches_individual_metadata_with_large_batches_and_links() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let sub = root.join("短");
        fs::create_dir(&sub).unwrap();
        let mut expected = Meter::default();
        let mut bytes = 0;
        for n in 0..610 {
            let path = if n % 10 == 0 {
                sub.join(n.to_string())
            } else {
                root.join(format!("构建文件-{n}"))
            };
            fs::write(&path, n.to_string()).unwrap();
            bytes += expected.count(&path.symlink_metadata().unwrap());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root, sub.join("loop")).unwrap();
            fs::hard_link(sub.join("0"), root.join("alias")).unwrap();
        }
        let mut m = Meter::default();
        assert_eq!(m.bytes(root, &Progress::default()).unwrap(), bytes);
        assert_eq!(m.updated, expected.updated);
        assert_eq!(m.errors, 0);
    }

    #[test]
    fn summary_matches_cleanup_inventory_without_retaining_artifact_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let target = root.join("target");
        let debug = target.join("debug");
        fs::create_dir_all(debug.join("incremental")).unwrap();
        fs::write(
            target.join("CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo",
        )
        .unwrap();
        fs::write(debug.join(".cargo-lock"), "").unwrap();
        fs::write(debug.join("incremental/data"), [1; 8192]).unwrap();
        fs::write(debug.join("demo.d"), [2; 4096]).unwrap();
        fs::write(debug.join("keep.txt"), [3; 4096]).unwrap();

        let progress = Progress::default();
        let summary = inspect_project::<false>(root, &target, 0, &progress).unwrap();
        let full = inventory(root, &target, 0, &progress).unwrap();
        assert_eq!(summary.project.parts, full.project.parts);
        assert_eq!(summary.project.updated, full.project.updated);
        assert_eq!(summary.project.blocked, None);
        assert!(summary.units.is_empty());
        assert_eq!(full.units.len(), 2);
        assert!(debug.join("incremental/data").exists());
    }
}
