//! Marketing captures use synthetic projects. File operations stay in a disposable fixture.
use super::*;
use cpui_test::{Harness, Role, Setup};
use std::{fs, path::PathBuf};
const MIB: u64 = 1 << 20;
fn fixture() -> Window {
    let root = PathBuf::from("/Projects");
    let mut c = Config {
        language: Language::Zh,
        roots: vec![root.clone()],
        protect: vec![root.join("orbit-engine")],
        ..Default::default()
    };
    c.visual.follow = false;
    c.history = vec![
        format!("{}|手动清理 1 个项目 · 预计 2.65 GiB · 跳过 0", now() - 900),
        format!(
            "{}|自动清理 3 个项目 · 预计 6.32 GiB · 跳过 0",
            now() - DAY * 2
        ),
    ];
    let projects = [
        ("atlas-studio", 19, [3740, 8820, 3096, 320]),
        ("orbit-engine", 43, [2700, 5920, 2790, 120]),
        ("quartz-db", 0, [2030, 3750, 1690, 190]),
        ("lumen-cli", 37, [1024, 2060, 970, 230]),
        ("pixel-forge", 9, [1010, 1024, 850, 48]),
        ("river-sync", 5, [530, 980, 385, 64]),
        ("nova-macros", 12, [360, 550, 220, 32]),
        ("cobalt", 3, [150, 300, 280, 26]),
    ]
    .into_iter()
    .map(|(name, days, parts)| {
        let p = root.join(name);
        Project {
            target: p.join("target"),
            root: p,
            parts: parts.map(|x| x * MIB),
            updated: now() - days * DAY,
            blocked: None,
        }
    })
    .collect();
    let r = Report {
        projects,
        caches: [1350, 3520, 340, 1080, 562].map(|n| n * MIB).to_vec(),
        tools: vec![
            Tool {
                name: "stable-aarch64-apple-darwin".into(),
                label: "默认工具链".into(),
                locked: true,
                bytes: 2490 * MIB,
                targets: vec![
                    Target {
                        triple: "aarch64-apple-darwin".into(),
                        bytes: 185 * MIB,
                        protected: true,
                    },
                    Target {
                        triple: "aarch64-linux-android".into(),
                        bytes: 141 * MIB,
                        protected: false,
                    },
                    Target {
                        triple: "x86_64-pc-windows-msvc".into(),
                        bytes: 117 * MIB,
                        protected: false,
                    },
                ],
            },
            Tool {
                name: "nightly-aarch64-apple-darwin".into(),
                label: "可卸载".into(),
                locked: false,
                bytes: 1640 * MIB,
                targets: vec![],
            },
        ],
        scanned: 18426,
        elapsed: 2.4,
        ..Default::default()
    };
    Window::new(c, Arc::new(r))
}
pub(super) fn save(h: &Harness<Window>, path: &Path) {
    let shot = h.snapshot();
    let rgba: Vec<_> = shot
        .pixels
        .iter()
        .flat_map(|px| {
            let [a, r, g, b] = px.to_be_bytes();
            [r, g, b, a]
        })
        .collect();
    fs::write(
        path,
        cpui_render::png::encode(shot.width, shot.height, &rgba),
    )
    .unwrap();
}
#[test]
#[ignore = "Regenerate publication screenshots using only demo data"]
fn publication() {
    if std::env::var_os("RUSTSPACE_DEMO_CAPTURE").is_none() {
        let ok = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "ui::showcase::publication",
                "--ignored",
                "--nocapture",
            ])
            .env("RUSTSPACE_DEMO_CAPTURE", "1")
            .env("CARGO_HOME", "/Users/demo/.cargo")
            .env("RUSTUP_HOME", "/Users/demo/.rustup")
            .status()
            .unwrap();
        assert!(ok.success());
        return;
    }
    assert_eq!(cargo_home(), Path::new("/Users/demo/.cargo"));
    assert_eq!(rust_home(), Path::new("/Users/demo/.rustup"));
    let images = Path::new("../docs/images");
    fs::create_dir_all(images).unwrap();
    let motion = std::env::var_os("RUSTSPACE_MOTION").is_some();
    let frames = Path::new("../.work/frames");
    if motion {
        fs::create_dir_all(frames).unwrap()
    }
    let mut h = Harness::with(
        Setup::new()
            .size(1120, 760)
            .scale(if motion { 1.5 } else { 2. })
            .motion(true),
        fixture(),
    );
    h.settle();
    let capture = |h: &mut Harness<Window>, name: &str| {
        if motion {
            for n in 0..16 {
                h.advance(Duration::from_micros(33333));
                save(h, &frames.join(format!("{name}-{n:02}.png")));
            }
        }
        h.settle();
        if !motion {
            save(h, &images.join(format!("{name}.png")))
        }
    };
    capture(&mut h, "overview");
    h.click(Role::Button, "全部项目");
    if motion {
        let complete = std::mem::take(&mut h.app.r);
        h.app.rows = None;
        h.app.stats = None;
        let (tx, rx) = mpsc::channel();
        let (rows, read) = mpsc::sync_channel(16);
        let progress = Arc::new(Progress::default());
        progress.found.store(8, Relaxed);
        h.app.job = Some(Job {
            progress: progress.clone(),
            rx,
            writing: false,
            preview: Some(Preview {
                previous: Arc::default(),
                rows: read,
            }),
        });
        for (step, i) in [5, 3, 1, 7, 0, 2, 4, 6].into_iter().enumerate() {
            rows.send(complete.projects[i].clone()).unwrap();
            progress.dirs.store((step + 1) * 2048, Relaxed);
            for n in 0..16 {
                h.advance(Duration::from_micros(33333));
                save(&h, &frames.join(format!("scan{step}-{n:02}.png")));
            }
            if step == 4 {
                save(&h, &images.join("stream.png"))
            }
        }
        tx.send((h.app.c.clone(), Ok((*complete).clone()), String::new()))
            .unwrap();
        h.frame();
        assert!(h.app.job.is_none());
    }
    capture(&mut h, "projects");
    h.click(Role::Button, "详情 atlas-studio");
    capture(&mut h, "detail");
    if motion {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("atlas-studio");
        let preview = ".work/preview.mp4";
        let items = [
            ("Cargo.toml", 0),
            ("exports/launch.mp4", 6946816),
            ("docs/media/intro.mp4", 3407872),
            (preview, 4718592),
            ("docs/images/cover.png", 624640),
            ("assets/icon.png", 20480),
            ("dist/press-kit.zip", 3903488),
        ];
        for (name, bytes) in items {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::File::create(path).unwrap().set_len(bytes).unwrap();
        }
        h.app.browser = Some(files::Browser::new(&root, &h.app.c));
        let wait_for_files = |h: &mut Harness<Window>| {
            for _ in 0..100 {
                h.frame();
                if h.app.browser.as_ref().unwrap().ready() {
                    h.settle();
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("File inventory did not complete");
        };
        wait_for_files(&mut h);
        capture(&mut h, "outputs");
        save(&h, &images.join("project-files.png"));
        h.click(Role::TextInput, "搜索文件名或相对路径");
        for ch in ["m", "p", "4"] {
            h.type_text(ch);
            capture(&mut h, &format!("search-{ch}"));
        }
        let label = format!("删除 {}", Path::new(".work").join("preview.mp4").display());
        h.click(Role::Button, &label);
        let actual = h.app.ask.clone().unwrap();
        let Task::File(real, row) = &actual else {
            panic!("Expected single-file confirmation")
        };
        assert_eq!(real, &root);
        assert_eq!(row.path, Path::new(preview));
        // Only the public fixture path is shown in the capture.
        h.app.ask = Some(Task::File(h.app.r.projects[0].root.clone(), row.clone()));
        capture(&mut h, "confirm-file");
        save(&h, &images.join("single-file.png"));
        h.click(Role::Button, "永久删除");
        assert!(!h.app.live);
        // The harness disables live jobs. Apply the exact original row here,
        // without starting a system scan or writing real preferences.
        h.app.message = apply(&h.app.c, &h.app.r, &actual).unwrap();
        for (name, _) in items {
            assert_eq!(root.join(name).exists(), name != preview)
        }
        h.app.browser.as_mut().unwrap().refresh(&h.app.c);
        wait_for_files(&mut h);
        capture(&mut h, "removed");
        assert!(h.find(Role::Button, &label).is_none());
        h.click(Role::Button, "返回详情");
        h.app.message.clear();
        h.settle();
    }
    h.click(Role::Button, "加入白名单");
    capture(&mut h, "protected");
    h.click(Role::Tab, "目录与白名单");
    capture(&mut h, "whitelist");
    h.resize(1120, 980);
    h.settle();
    h.click(Role::Tab, "清理策略");
    if motion {
        h.settle();
        h.click(Role::Button, "保守");
        capture(&mut h, "gentle");
        h.click(Role::Button, "均衡 · 推荐");
    }
    capture(&mut h, "policy");
    h.scroll_at((510., 500.), 0., 480.);
    h.settle();
    h.click(Role::Button, "查看明细");
    h.resize(1120, 760);
    h.settle();
    capture(&mut h, "plan");
    h.click(Role::Tab, "Cargo 缓存");
    capture(&mut h, "cargo");
    h.click(Role::Tab, "Rustup 工具链");
    capture(&mut h, "rustup");
    h.resize(1120, 930);
    h.settle();
    h.click(Role::Tab, "设置");
    capture(&mut h, "settings");
    if motion {
        h.click(Role::RadioButton, "English");
        capture(&mut h, "settings-en");
        h.click(Role::RadioButton, "简体中文");
        h.settle();
    }
    h.click(Role::RadioButton, "紫罗兰");
    capture(&mut h, "violet");
    h.click(Role::RadioButton, "深色");
    capture(&mut h, "dark");
    h.resize(1120, 760);
    h.settle();
    h.click(Role::Tab, "空间概览");
    capture(&mut h, "night");
    if !motion {
        h.app.c.language = Language::En;
        h.app.c.dark = false;
        h.app.c.visual.preset = Some(5);
        h.frame();
        h.settle();
        capture(&mut h, "overview-en");
        h.resize(1120, 980);
        h.click(Role::Tab, "Cleanup policy");
        capture(&mut h, "policy-en");
        h.click(Role::Tab, "Settings");
        capture(&mut h, "settings-en");
        fs::create_dir_all("../.work/v2").unwrap();
        h.resize(760, 560);
        for (i, t) in nav().iter().enumerate() {
            h.click(Role::Tab, t.label);
            h.settle();
            save(&h, &PathBuf::from(format!("../.work/v2/small-{i}.png")));
        }
    }
    assert!(!h.app.live && h.app.job.is_none());
}
