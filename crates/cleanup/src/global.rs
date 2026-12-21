use rustspace_domain::{CACHES, i18n::tr, model::*, rustup};
use rustspace_inventory::scan::*;
use std::{
    fs::{self, File},
    io,
    path::Path,
};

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
pub fn clean_cache(index: usize, expected: u64) -> io::Result<()> {
    let base = cargo_home();
    let cache = CACHES.get(index).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            tr("未知缓存类型", "Unknown cache category"),
        )
    })?;
    let dir = base.join(cache.0);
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
