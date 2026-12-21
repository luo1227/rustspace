use super::{clean::*, execute, global, model::*, scan::*};
use std::{
    fs::{self, File, FileTimes},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

fn put(path: &Path, s: &str, days: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, s).unwrap();
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_times(
            FileTimes::new().set_modified(SystemTime::now() - Duration::from_secs(days * DAY + 5)),
        )
        .unwrap();
}
fn fixture(root: &Path, age: u64) {
    put(
        &root.join("Cargo.toml"),
        "[package]\nname='probe'\nversion='0.1.0'",
        age,
    );
    put(&root.join("src/main.rs"), "fn main(){}", age);
    let t = root.join("target");
    put(
        &t.join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo",
        age,
    );
    put(&t.join("videos/deliverable.mp4"), "demo", age);
    for profile in ["debug", "release", "aarch64-linux-android/debug"] {
        for name in [
            ".cargo-lock",
            "incremental/info",
            "build/a",
            "deps/b",
            ".fingerprint/id",
            "probe.d",
            "probe",
            "notes.txt",
        ] {
            put(&t.join(profile).join(name), "cache", age);
        }
    }
}
fn inv(root: &Path) -> Project {
    inventory(root, &root.join("target"), 0, &Progress::default())
        .unwrap()
        .project
}
fn manual(p: Project) -> String {
    let task = Task::Projects(vec![(p.root.clone(), Level::All, p.reclaim(Level::All))]);
    apply(
        &Config::default(),
        &Report {
            projects: vec![p],
            ..Default::default()
        },
        &task,
    )
    .unwrap()
}
#[test]
fn locked_untagged_or_changed_target_never_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fixture(&root, 40);
    let locked = global::lock(&root.join("target/debug/.cargo-lock")).unwrap();
    assert!(manual(inv(&root)).contains("跳过 1"));
    drop(locked);
    let old = inv(&root);
    put(&root.join("target/debug/deps/new"), "another", 0);
    assert!(manual(old).contains("跳过 1"));
    fs::remove_file(root.join("target/CACHEDIR.TAG")).unwrap();
    assert!(manual(inv(&root)).contains("跳过 1"));
    assert!(root.join("target/debug/incremental/info").exists());
}
#[test]
fn manual_cleanup_preserves_custom_outputs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fixture(&root, 0);
    assert!(manual(inv(&root)).contains("跳过 0"));
    for p in [
        "src/main.rs",
        "target/videos/deliverable.mp4",
        "target/release/notes.txt",
        "Cargo.toml",
    ] {
        assert!(root.join(p).exists())
    }
    assert!(!root.join("target/debug/deps").exists());
    assert!(!root.join("target/release/probe").exists());
}
#[cfg(unix)]
#[test]
fn skips_links_even_when_marker_exists() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fixture(&root, 50);
    let other = root.join("external");
    put(&other.join("precious"), "personal", 0);
    symlink(&other, root.join("target/debug/deps/link")).unwrap();
    symlink(&other, root.join("target/debug/examples")).unwrap();
    assert!(manual(inv(&root)).contains("跳过 0"));
    assert!(other.join("precious").exists());
    let nested = root.join("nested");
    fs::create_dir(&nested).unwrap();
    symlink(root.join("target"), nested.join("target")).unwrap();
    assert!(inv(&nested).blocked.is_some());
}
#[test]
fn config_and_caches_isolated() {
    // The child process owns all environment variables, even with parallel tests.
    if std::env::var_os("RUSTSPACE_TEST_CHILD").is_none() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::config_and_caches_isolated",
                "--nocapture",
            ])
            .env("RUSTSPACE_TEST_CHILD", &root)
            .env("CARGO_HOME", root.join("cargo"))
            .env("RUSTUP_HOME", root.join("rustup"))
            .env("RUSTSPACE_HOME", root.join("app"))
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let root = PathBuf::from(std::env::var_os("RUSTSPACE_TEST_CHILD").unwrap());
    assert_eq!(cargo_home(), root.join("cargo"));
    assert_eq!(data(), root.join("app"));
    let mut c = Config {
        roots: vec![root.join("work"), root.join("work/30")],
        auto: true,
        ..Default::default()
    };
    for age in [6, 7, 14, 15, 29, 30, 90] {
        fixture(&root.join("work").join(age.to_string()), age)
    }
    c.protect.push(root.join("work/90/member"));
    fixture(&root.join("work/edited"), 90);
    put(&root.join("work/edited/member/src/lib.rs"), "new", 0);
    fixture(&root.join("work/alternate"), 90);
    fs::rename(
        root.join("work/alternate/target"),
        root.join("work/alternate/other"),
    )
    .unwrap();
    c.save().unwrap();
    assert_eq!(Config::read().unwrap().protect, c.protect);
    let progress = Progress::default();
    let r = scan(&c, &progress).unwrap();
    assert_eq!(r.projects.len(), 10);
    assert_eq!(r.plans(&c).len(), 5);
    assert!(c.due());
    let text = execute(&mut c, Task::Auto, &progress).unwrap();
    assert!(text.contains("清理 5 个项目"), "{text}");
    assert!(!Config::read().unwrap().due());
    for age in [6, 7, 14, 15, 29, 30, 90] {
        let t = root.join("work").join(age.to_string()).join("target");
        assert_eq!(
            t.join("debug/incremental/info").exists(),
            age < 7 || age == 90
        );
        assert_eq!(
            t.join("aarch64-linux-android/debug/deps/b").exists(),
            age < 15 || age == 90
        );
        assert_eq!(t.join("release/deps/b").exists(), age < 30 || age == 90);
        assert!(t.join("videos/deliverable.mp4").exists());
    }
    assert!(root.join("work/edited/target/debug/deps/b").exists());
    assert!(root.join("work/alternate/other/debug/deps/b").exists());
    let r = scan(&c, &progress).unwrap();
    assert!(r.plans(&c).is_empty());
    for (dir, _, _) in global::CACHES {
        put(&cargo_home().join(dir).join("test.bin"), "data", 0)
    }
    for dir in ["bin/tool", "config.toml", "credentials.toml"] {
        put(&cargo_home().join(dir), "dummy", 0)
    }
    let r = scan(&c, &progress).unwrap();
    let lock = global::lock(&cargo_home().join(".package-cache-mutate")).unwrap();
    assert!(global::clean_cache(1, r.caches[1]).is_err());
    drop(lock);
    for (i, n) in r.caches.iter().enumerate() {
        assert!(*n > 0);
        apply(&c, &r, &Task::Cache(i, *n)).unwrap();
        assert!(!cargo_home().join(global::CACHES[i].0).exists())
    }
    for dir in ["bin/tool", "config.toml", "credentials.toml"] {
        assert!(cargo_home().join(dir).exists())
    }
    assert!(global::uninstall("stable", &r).is_err());
    c.protect = vec![root.join("work/30/../90")];
    c.save().unwrap();
    assert!(Config::read().unwrap().protected(&root.join("work/90")));
    c.days = [0, 1, 3];
    c.save().unwrap();
    assert!(Config::read().is_err());
    progress
        .stopped
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(scan(&c, &progress).is_err());
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "macOS APFS test with disposable rustup toolchain copies"]
fn rustup_isolated() {
    if let Some(dir) = std::env::var_os("RUSTSPACE_RUSTUP_TEST") {
        let root = PathBuf::from(dir);
        assert!(root.join("fixture-marker").is_file());
        assert_eq!(rust_home(), root.join("rustup"));
        assert!(rust_home().canonicalize().unwrap().starts_with(&root));
        let c = Config {
            roots: vec![root.join("repo")],
            ..Default::default()
        };
        let r = scan(&c, &Progress::default()).unwrap();
        let stable = r
            .tools
            .iter()
            .find(|t| t.name.starts_with("stable-"))
            .unwrap();
        assert!(stable.locked);
        assert!(global::uninstall(&stable.name, &r).is_err());
        let host = stable
            .targets
            .iter()
            .find(|t| stable.name.ends_with(&t.triple))
            .unwrap();
        assert!(global::remove_target(&stable.name, &host.triple, &r).is_err());
        let extra = stable.targets.iter().find(|t| !t.protected).unwrap();
        global::remove_target(&stable.name, &extra.triple, &r).unwrap();
        let other = r
            .tools
            .iter()
            .find(|t| t.name.starts_with("beta-"))
            .unwrap();
        global::uninstall(&other.name, &r).unwrap();
        let r = scan(&c, &Progress::default()).unwrap();
        assert_eq!(r.tools.len(), 1);
        assert!(!r.tools[0].targets.iter().any(|t| t.triple == extra.triple));
        assert!(r.tools[0].targets.iter().any(|t| t.triple == host.triple));
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let installed = fs::read_dir(rust_home().join("toolchains"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("stable-"))
        .unwrap();
    let name = installed.file_name().to_string_lossy().into_owned();
    let tc = root.join("rustup/toolchains");
    fs::create_dir_all(&tc).unwrap();
    for dst in [name.clone(), name.replacen("stable", "beta", 1)] {
        assert!(
            Command::new("cp")
                .arg("-cR")
                .arg(installed.path())
                .arg(tc.join(dst))
                .status()
                .unwrap()
                .success()
        );
    }
    put(&root.join("fixture-marker"), "ok", 0);
    put(
        &root.join("rustup/settings.toml"),
        &format!("version = \"12\"\ndefault_toolchain = \"{name}\"\n"),
        0,
    );
    fs::create_dir(root.join("repo")).unwrap();
    assert!(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::rustup_isolated",
                "--ignored",
                "--nocapture"
            ])
            .env("RUSTSPACE_RUSTUP_TEST", &root)
            .env("RUSTUP_HOME", root.join("rustup"))
            .env("RUSTSPACE_HOME", root.join("app"))
            .env_remove("RUSTUP_TOOLCHAIN")
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn per_file_safety_boundaries() {
    use crate::{files, scan::Progress};
    use rustspace_cleanup::single::delete;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let config = crate::model::Config::default();
    let write = |p: &str, data: &str| {
        let path = root.join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    };
    for name in [
        "Cargo.toml",
        "target/debug/.cargo-lock",
        "target/debug/deps/test.bin",
        "child/Cargo.toml",
        "child/logo.png",
        "README.md",
        ".git/object.png",
        "dist/app",
        "docs/icon.png",
        "target/keep.rs",
    ] {
        write(name, "example");
    }
    let read = || {
        files::catalog(&config, &root, &Progress::default())
            .unwrap()
            .entries
    };
    let find = |s: &str| {
        read()
            .into_iter()
            .find(|r| r.path == std::path::Path::new(s))
            .unwrap()
    };
    assert_eq!(read().len(), 5);
    assert!(!find("target/debug/deps/test.bin").advice.removable());
    assert!(files::project(&root, std::path::Path::new("../")).is_err());
    write(
        "target/CACHEDIR.TAG",
        "Signature: 8a477f597d28d172789f06886806bc55\n# cargo",
    );
    assert!(!find("target/keep.rs").advice.removable());
    assert!(!find("target/debug/.cargo-lock").advice.removable());
    let file = find("target/debug/deps/test.bin");
    assert!(file.advice.removable());
    let lock = std::fs::File::open(root.join("target/debug/.cargo-lock")).unwrap();
    lock.try_lock().unwrap();
    let attempt = |c| delete(c, &root, &file.path, &file.id());
    assert!(attempt(&config).is_err());
    drop(lock);
    let mut protected = config.clone();
    protected.protect.push(root.clone());
    assert!(attempt(&protected).is_err());
    assert!(root.join(&file.path).exists());
    assert_eq!(attempt(&config).unwrap(), 7);
    assert!(root.join("target/debug/deps").is_dir());
    assert!(root.join("target/debug/.cargo-lock").exists());
    #[cfg(unix)]
    {
        let image = find("docs/icon.png");
        std::fs::rename(root.join("docs"), root.join("old")).unwrap();
        std::os::unix::fs::symlink(root.join("old"), root.join("docs")).unwrap();
        assert!(delete(&config, &root, &image.path, &image.id()).is_err());
        assert!(root.join("old/icon.png").exists());
        std::fs::hard_link(root.join("old/icon.png"), root.join("copy.png")).unwrap();
        assert!(!find("copy.png").advice.removable());
    }
}
