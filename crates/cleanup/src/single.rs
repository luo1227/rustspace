//! A separate, manual operation. Only a freshly rediscovered row can reach unlink.
use rustspace_domain::{i18n::tr, model::Config};
use rustspace_inventory::{
    files::{self, Entry},
    scan::{LOCKS, Progress, link},
};
use std::{fs, io, path::Path};

fn stale() -> io::Error {
    io::Error::other(tr(
        "文件已变化、受保护或无法校验，请刷新",
        "File changed, protected or unverified. Refresh first.",
    ))
}

pub fn delete(c: &Config, root: &Path, relative: &Path, id: &str) -> io::Result<u64> {
    let catalog = files::catalog(c, root, &Progress::default())?;
    let row = catalog
        .entries
        .iter()
        .find(|e| {
            e.path.as_os_str() == relative.as_os_str() && e.advice.removable() && e.id() == id
        })
        .ok_or_else(stale)?;
    let path = root.join(&row.path);
    if path.canonicalize()? != path || c.protected(&path) {
        return Err(stale());
    }
    let mut guards = Vec::new();
    if row.path.starts_with("target") {
        for parent in path.ancestors().skip(1).take_while(|p| *p != root) {
            for lock in LOCKS {
                let p = parent.join(lock);
                match p.symlink_metadata() {
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                    Ok(m) if link(&m) || !m.is_file() => return Err(stale()),
                    _ => {}
                }
                let f = fs::File::open(p)?;
                f.try_lock()
                    .map_err(|_| io::Error::other(tr("构建目录正忙", "Build directory is busy")))?;
                guards.push(f);
            }
        }
        if !rustspace_inventory::scan::tagged(&root.join("target")) {
            return Err(stale());
        }
    }
    unlink(root, row, &path)?;
    Ok(row.bytes)
}

#[cfg(unix)]
fn unlink(root: &Path, row: &Entry, path: &Path) -> io::Result<()> {
    use rustix::fs::{AtFlags, Mode, OFlags, open, openat, unlinkat};
    // Pin each directory without following symlinks, including ancestors of the project.
    let flags = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut dir = open("/", flags, Mode::empty())?;
    for part in path.parent().ok_or_else(stale)?.iter().skip(1) {
        dir = openat(&dir, part, flags, Mode::empty())?;
    }
    let name = path.file_name().ok_or_else(stale)?;
    let f: fs::File = openat(
        &dir,
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    )?
    .into();
    if !files::unchanged(root, row, &f.metadata()?)
        || !files::unchanged(root, row, &path.symlink_metadata()?)
    {
        return Err(stale());
    }
    unlinkat(&dir, name, AtFlags::empty())?;
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn unlink(root: &Path, row: &Entry, path: &Path) -> io::Result<()> {
    if path.canonicalize()? != path || !files::unchanged(root, row, &path.symlink_metadata()?) {
        return Err(stale());
    }
    fs::remove_file(path)
}

#[cfg(windows)]
fn unlink(root: &Path, row: &Entry, path: &Path) -> io::Result<()> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FileDispositionInfo, GetFileInformationByHandle,
        SetFileInformationByHandle,
    };
    // Refuse concurrent writers or renames and mark the verified handle for deletion.
    let f = fs::OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    if path.canonicalize()? != path || !files::unchanged(root, row, &f.metadata()?) {
        return Err(stale());
    }
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: f outlives both calls. info and disposition have the matching Win32 layouts.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.nNumberOfLinks != 1 {
        return Err(stale());
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: the buffer contains one initialized FILE_DISPOSITION_INFO for this handle.
    if unsafe {
        SetFileInformationByHandle(
            f.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::from_ref(&disposition).cast(),
            std::mem::size_of_val(&disposition) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
