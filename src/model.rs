use crate::{
    i18n::{Language, tr},
    tf,
};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// The middle row is the default for fresh installs. Custom thresholds persist unchanged.
pub const PRESETS: [[u64; 3]; 3] = [[14, 30, 60], [7, 15, 30], [3, 7, 14]];
pub const DAY: u64 = 86400;
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn size(n: u64) -> String {
    let mut value = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB", "PiB"] {
        if value < 1024. {
            return if value >= 100. || unit == "B" {
                format!("{value:.0} {unit}")
            } else {
                format!("{value:.2} {unit}")
            };
        }
        value /= 1024.;
    }
    format!("{value:.1} EiB")
}

pub fn home() -> PathBuf {
    env::home_dir().unwrap_or_else(|| env::current_dir().unwrap_or_default())
}
pub fn cargo_home() -> PathBuf {
    env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".cargo"))
}
pub fn rust_home() -> PathBuf {
    env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".rustup"))
}
pub fn data() -> PathBuf {
    env::var_os("RUSTSPACE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".rustspace"))
}
pub fn disks() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        ('A'..='Z')
            .map(|c| PathBuf::from(format!("{c}:\\")))
            .filter(|p| p.is_dir())
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![PathBuf::from("/")]
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Visual {
    pub follow: bool,
    pub accent: bool,
    pub preset: Option<usize>,
    pub seed: u32,
    pub soft: bool,
}
impl Default for Visual {
    fn default() -> Self {
        Self {
            follow: true,
            accent: false,
            preset: Some(5),
            seed: 0x007c69,
            soft: false,
        }
    }
}
impl Visual {
    fn legacy() -> Self {
        Self {
            follow: false,
            preset: None,
            ..Self::default()
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub language: Language,
    pub auto_update: bool,
    pub roots: Vec<PathBuf>,
    pub protect: Vec<PathBuf>,
    pub days: [u64; 3],
    pub auto: bool,
    pub scheduled: bool,
    pub dark: bool,
    #[serde(default = "Visual::legacy")]
    pub visual: Visual,
    pub last_run: u64,
    pub history: Vec<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::System,
            auto_update: false,
            roots: vec![home()],
            protect: vec![],
            days: PRESETS[1],
            auto: false,
            scheduled: false,
            dark: false,
            visual: Visual::default(),
            last_run: 0,
            history: vec![],
        }
    }
}
impl Config {
    pub fn read() -> io::Result<Self> {
        let content = match fs::read(data().join("settings.json")) {
            Ok(v) => v,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut c: Self = serde_json::from_slice(&content)?;
        if !(1..=3650).contains(&c.days[0])
            || c.days[0] >= c.days[1]
            || c.days[1] >= c.days[2]
            || c.days[2] > 3650
            || c.roots.is_empty()
            || c.roots.iter().chain(&c.protect).any(|p| !p.is_absolute())
        {
            return Err(io::Error::other(tr(
                "配置中的目录或闲置天数无效",
                "Invalid scan folders or idle thresholds",
            )));
        }
        // Match the canonical paths produced by discovery, including Windows
        // extended paths and macOS /var aliases, even for hand-edited CLI configs.
        for path in &mut c.protect {
            if let Ok(resolved) = path.canonicalize() {
                *path = resolved;
            }
        }
        Ok(c)
    }
    pub fn save(&self) -> io::Result<()> {
        fs::create_dir_all(data())?;
        let mut f = tempfile::NamedTempFile::new_in(data())?;
        f.write_all(&serde_json::to_vec_pretty(self)?)?;
        f.as_file().sync_all()?;
        f.persist(data().join("settings.json"))?;
        Ok(())
    }
    pub fn record(&mut self, msg: String) {
        self.history.insert(0, format!("{}|{}", now(), msg));
        self.history.truncate(60);
    }
    pub fn protected(&self, p: &Path) -> bool {
        self.protect
            .iter()
            .any(|d| p.starts_with(d) || d.starts_with(p))
    }
    pub fn due(&self) -> bool {
        self.auto && now().saturating_sub(self.last_run) >= DAY
    }
    pub fn rule(&self, p: &Project, at: u64) -> Option<Level> {
        if p.blocked.is_some() || self.protected(&p.root) || p.updated == 0 {
            return None;
        }
        let days = at.saturating_sub(p.updated) / DAY;
        Level::ALL
            .into_iter()
            .rev()
            .find(|l| days >= self.days[*l as usize] && p.reclaim(*l) > 0)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Incremental,
    Debug,
    All,
}
impl Level {
    pub const ALL: [Self; 3] = [Self::Incremental, Self::Debug, Self::All];
    pub fn name(self) -> &'static str {
        [
            tr("增量缓存", "Incremental"),
            tr("调试构建", "Debug"),
            tr("全部构建", "All builds"),
        ][self as usize]
    }
}
#[derive(Clone, Debug, Default)]
pub struct Project {
    pub root: PathBuf,
    pub target: PathBuf,
    pub updated: u64,
    // Disjoint buckets. Each level includes all previous levels.
    pub parts: [u64; 4],
    pub blocked: Option<&'static str>,
}
impl Project {
    pub fn total(&self) -> u64 {
        self.parts.iter().sum()
    }
    pub fn reclaim(&self, level: Level) -> u64 {
        self.parts[..=level as usize].iter().sum()
    }
    pub fn name(&self) -> String {
        self.root
            .file_name()
            .unwrap_or(self.root.as_os_str())
            .to_string_lossy()
            .into_owned()
    }
    pub fn idle(&self) -> String {
        if self.updated == 0 {
            return tr("未知", "Unknown").into();
        }
        let d = now().saturating_sub(self.updated) / DAY;
        if d == 0 {
            tr("今天", "Today").into()
        } else {
            tf!("{d} 天前", "{d} d ago")
        }
    }
}
#[derive(Default, Clone)]
pub struct Report {
    pub projects: Vec<Project>,
    pub caches: Vec<u64>,
    pub tools: Vec<Tool>,
    pub issue: String,
    pub errors: usize,
    pub scanned: usize,
    pub elapsed: f32,
}
#[derive(Clone)]
pub struct Target {
    pub triple: String,
    pub bytes: u64,
    pub protected: bool,
}
#[derive(Clone)]
pub struct Tool {
    pub targets: Vec<Target>,
    pub name: String,
    pub label: String,
    pub locked: bool,
    pub bytes: u64,
}
impl Report {
    pub fn totals(&self) -> [u64; 3] {
        [
            self.projects.iter().map(Project::total).sum(),
            self.caches.iter().sum(),
            self.tools.iter().map(|t| t.bytes).sum(),
        ]
    }
    pub fn plans(&self, c: &Config) -> Vec<(PathBuf, Level, u64)> {
        let at = now();
        self.projects
            .iter()
            .filter_map(|p| {
                let l = c.rule(p, at)?;
                Some((p.root.clone(), l, p.reclaim(l)))
            })
            .collect()
    }
}
