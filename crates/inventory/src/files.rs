//! On-demand file inventory. Never feed project media into the idle cleanup policy.
use crate::scan::{Progress, file, link, real_dir, tagged};
use rustspace_domain::{
    i18n::tr,
    model::{Config, cargo_home, data, rust_home},
};
use std::{
    fs::{self, Metadata},
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Build,
    Image,
    Video,
    Audio,
    Archive,
    Output,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Archive => "archive",
            Self::Output => "output",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Build => tr("构建", "Build"),
            Self::Image => tr("图片", "Image"),
            Self::Video => tr("视频", "Video"),
            Self::Audio => tr("音频", "Audio"),
            Self::Archive => tr("归档", "Archive"),
            Self::Output => tr("输出", "Output"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Advice {
    Protected,
    Control,
    Shared,
    Unverified,
    Asset,
    Release,
    Review,
    Rebuild,
}
impl Advice {
    pub fn removable(self) -> bool {
        matches!(
            self,
            Self::Asset | Self::Release | Self::Review | Self::Rebuild
        )
    }
    pub fn message(self) -> &'static str {
        match self {
            Self::Protected => tr("白名单保护中", "Protected by allowlist"),
            Self::Control => tr(
                "构建锁、标记或受保护文件",
                "Build lock, marker or protected file",
            ),
            Self::Shared => tr(
                "有多个硬链接，删除未必释放空间",
                "Hard links may share these bytes",
            ),
            Self::Unverified => tr("构建目录未通过校验", "Unverified build directory"),
            Self::Asset => tr(
                "可能被源码或文档引用，先检查引用",
                "Check references in code and docs",
            ),
            Self::Release => tr(
                "可能是发布文件，请先确认备份",
                "Check release backups first",
            ),
            Self::Review => tr(
                "可能是唯一副本，先确认可以重建",
                "Check for a backup or a way to regenerate",
            ),
            Self::Rebuild => tr("删除后可能需要重新编译", "May require a rebuild"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub bytes: u64,
    pub kind: Kind,
    pub advice: Advice,
    fingerprint: u64,
}
impl Entry {
    pub fn id(&self) -> String {
        format!("{:016x}", self.fingerprint)
    }
    pub fn matches(&self, filter: &str, query: &str) -> bool {
        let selected = match filter {
            "all" => true,
            "target" => self.path.starts_with("target"),
            "media" => matches!(self.kind, Kind::Image | Kind::Video | Kind::Audio),
            "other" => matches!(self.kind, Kind::Archive | Kind::Output),
            key => self.kind.key() == key,
        };
        selected && (query.is_empty() || self.path.to_string_lossy().to_lowercase().contains(query))
    }
}

#[derive(Default)]
pub struct Catalog {
    pub entries: Vec<Entry>,
    pub errors: usize,
}

fn kind(path: &Path) -> Option<Kind> {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" | "avif" | "ico"
        | "icns" | "tiff" | "tif" => Kind::Image,
        "mp4" | "m4v" | "mov" | "mkv" | "avi" | "webm" | "flv" | "mpeg" | "mpg" => Kind::Video,
        "wav" | "mp3" | "ogg" | "aac" | "flac" | "m4a" | "opus" => Kind::Audio,
        "zip" | "gz" | "tar" | "tgz" | "7z" | "rar" | "xz" | "zst" | "dmg" | "msi" | "apk"
        | "aab" | "deb" | "rpm" | "pkg" => Kind::Archive,
        _ if path.starts_with("target") => Kind::Build,
        _ if output(path) => Kind::Output,
        _ => return None,
    })
}
fn output(p: &Path) -> bool {
    [
        "dist",
        "out",
        "output",
        "outputs",
        "artifacts",
        "build",
        "release",
        "exports",
    ]
    .iter()
    .any(|d| p.starts_with(d))
}

fn advice(p: &Path, m: &Metadata, kind: Kind, protected: bool, verified: bool) -> Advice {
    if protected {
        return Advice::Protected;
    }
    let name = p
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase();
    if p.to_str().is_none_or(|s| s.chars().any(char::is_control))
        || m.modified().is_err()
        || m.permissions().readonly()
        || matches!(
            name.as_str(),
            "cachedir.tag"
                | "cargo.toml"
                | "cargo.lock"
                | "sha256sums"
                | "update.json"
                | ".gitignore"
                | "makefile"
                | "dockerfile"
        )
        || name.starts_with(".env")
        || name.starts_with(".cargo")
        || name.starts_with(".rustc")
        || name.ends_with(".lock")
        || matches!(
            name.rsplit_once('.').map(|(_, ext)| ext),
            Some(
                "rs" | "pem"
                    | "key"
                    | "p12"
                    | "pub"
                    | "toml"
                    | "env"
                    | "pfx"
                    | "crt"
                    | "kdbx"
                    | "sig"
                    | "asc"
                    | "sh"
                    | "ps1"
                    | "py"
                    | "md"
                    | "yml"
                    | "yaml"
            )
        )
    {
        return Advice::Control;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Advice::Shared;
        }
    }
    if p.starts_with("target") {
        if !verified {
            return Advice::Unverified;
        }
        if kind == Kind::Build
            && p.components().any(|x| {
                x.as_os_str() == "incremental"
                    || x.as_os_str() == "deps"
                    || x.as_os_str() == ".fingerprint"
            })
        {
            return Advice::Rebuild;
        }
    }
    if output(p) || p.starts_with("target/release") || kind == Kind::Archive {
        return Advice::Release;
    }
    if !p.starts_with("target") && !p.starts_with(".work") {
        return Advice::Asset;
    }
    Advice::Review
}

fn entry(
    root: &Path,
    path: PathBuf,
    m: &Metadata,
    k: Kind,
    protected: bool,
    verified: bool,
) -> Entry {
    let advice = advice(&path, m, k, protected, verified);
    let mut h = DefaultHasher::new();
    (root, &path, m.len(), m.modified().ok(), m.created().ok()).hash(&mut h);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()).hash(&mut h);
    }
    Entry {
        path,
        bytes: m.len(),
        kind: k,
        advice,
        fingerprint: h.finish(),
    }
}

/// The project is a Cargo root. Only normal, relative components are accepted.
pub fn project(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(io::Error::other("Invalid relative project"));
    }
    let mut dir = root.to_path_buf();
    for c in relative.components() {
        if let Component::Normal(n) = c {
            if excluded(n) || n == "target" {
                return Err(io::Error::other("Excluded folder"));
            }
            dir.push(n);
            if !real_dir(&dir) {
                return Err(io::Error::other("Invalid project folder"));
            }
        }
    }
    if dir.canonicalize()? != dir || !file(&dir.join("Cargo.toml")) {
        return Err(io::Error::other(tr(
            "需要 Cargo 项目目录",
            "Expected a Cargo project",
        )));
    }
    Ok(dir)
}
fn excluded(name: &std::ffi::OsStr) -> bool {
    matches!(
        name.to_string_lossy().to_ascii_lowercase().as_str(),
        ".git"
            | ".hg"
            | ".svn"
            | "node_modules"
            | ".cargo"
            | ".rustup"
            | ".rustspace"
            | ".trash"
            | ".trashes"
            | "$recycle.bin"
    )
}

pub fn catalog(c: &Config, root: &Path, progress: &Progress) -> io::Result<Catalog> {
    let mut result = Catalog::default();
    result.errors = walk_files(c, root, progress, |entry| {
        result.entries.push(entry);
        Ok(())
    })?;
    result.sort();
    Ok(result)
}

impl Catalog {
    pub fn sort(&mut self) {
        self.entries
            .sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    }
}

/// Transfer ownership of each row once. Consumers can batch and filter without
/// retaining a second copy of the full directory tree.
pub fn walk_files(
    c: &Config,
    root: &Path,
    progress: &Progress,
    mut emit: impl FnMut(Entry) -> io::Result<()>,
) -> io::Result<usize> {
    project(root, Path::new("."))?;
    let skip: Vec<_> = [data(), cargo_home(), rust_home()]
        .into_iter()
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    if skip.iter().any(|p| root.starts_with(p)) {
        return Err(io::Error::other("Excluded folder"));
    }
    let target = root.join("target");
    let exe = std::env::current_exe()?.canonicalize()?;
    let verified = real_dir(&target) && tagged(&target) && !exe.starts_with(&target);
    let protected = c.protected(root);
    let mut errors = 0;
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        progress.check()?;
        if !real_dir(&dir) || dir.canonicalize().as_deref().ok() != Some(&dir) {
            errors += 1;
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(e) if dir == root => return Err(e),
            Err(_) => {
                errors += 1;
                continue;
            }
        };
        for item in entries {
            progress.check()?;
            let Ok(item) = item else {
                errors += 1;
                continue;
            };
            let Ok(t) = item.file_type() else {
                errors += 1;
                continue;
            };
            if t.is_symlink() {
                continue;
            }
            let path = item.path();
            if t.is_dir() {
                if skip.contains(&path) || excluded(&item.file_name()) {
                    continue;
                }
                if !path.starts_with(&target) && path.join("Cargo.toml").symlink_metadata().is_ok()
                {
                    continue;
                }
                dirs.push(path);
            } else if t.is_file() {
                let relative = path.strip_prefix(root).unwrap();
                if let Some(k) = kind(relative) {
                    let Ok(m) = item.metadata() else {
                        errors += 1;
                        continue;
                    };
                    if !m.is_file() || link(&m) {
                        continue;
                    }
                    let mut row = entry(root, relative.to_owned(), &m, k, protected, verified);
                    if path == exe {
                        row.advice = Advice::Control
                    }
                    emit(row)?;
                }
            }
        }
    }
    Ok(errors)
}

pub fn unchanged(root: &Path, row: &Entry, m: &Metadata) -> bool {
    m.is_file()
        && !link(m)
        && entry(root, row.path.clone(), m, row.kind, false, true).fingerprint == row.fingerprint
}
