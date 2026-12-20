//! User-scoped scheduler. Never called by a scan or by enabling in-app cleanup.
#[cfg(unix)]
use crate::model::home;
use rustspace_core::i18n::tr;
use std::{env, io, process::Command};
#[cfg(unix)]
use std::{fs, path::Path};

fn run(bin: &str, args: &[&str]) -> io::Result<String> {
    let mut cmd = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.args(args).output()?;
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        return Err(io::Error::other(format!(
            "{bin} {} · {}",
            out.status,
            e.trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}
pub fn change(enable: bool) -> io::Result<()> {
    let exe = env::current_exe()?;
    let path = exe.to_str().ok_or_else(|| {
        io::Error::other(tr(
            "程序路径无法编码",
            "The application path cannot be encoded",
        ))
    })?;
    if enable && (path.contains(['\n', '\r']) || env::var_os("RUSTSPACE_HOME").is_some()) {
        return Err(io::Error::other(tr(
            "请从固定安装位置、使用默认配置目录启动后再注册",
            "Use the default configuration folder and a permanent installation path to register.",
        )));
    }
    platform(enable, path)
}
#[cfg(unix)]
fn create(path: &Path, contents: &str) -> io::Result<()> {
    use std::io::Write;
    fs::create_dir_all(path.parent().unwrap())?;
    let mut f = fs::File::create_new(path)?;
    f.write_all(contents.as_bytes())
}
#[cfg(target_os = "macos")]
fn plist(path: &str) -> String {
    let path = path
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>app.rustspace.cleanup</string>
<key>ProgramArguments</key><array><string>{path}</string><string>--auto</string></array>
<key>StartInterval</key><integer>3600</integer>
<key>ProcessType</key><string>Background</string>
</dict></plist>"#
    )
}
#[cfg(target_os = "macos")]
fn platform(enable: bool, path: &str) -> io::Result<()> {
    let file = home().join("Library/LaunchAgents/app.rustspace.cleanup.plist");
    let domain = format!("gui/{}", run("/usr/bin/id", &["-u"])?);
    let name = file.to_string_lossy();
    if enable {
        create(&file, &plist(path))?;
        if let Err(e) = run("/bin/launchctl", &["bootstrap", &domain, &name]) {
            let _ = fs::remove_file(&file);
            return Err(e);
        }
    } else {
        run("/bin/launchctl", &["bootout", &domain, &name])?;
        fs::remove_file(file)?;
    }
    Ok(())
}
#[cfg(all(unix, not(target_os = "macos")))]
fn platform(enable: bool, path: &str) -> io::Result<()> {
    let dir = env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("systemd/user");
    let service = dir.join("rustspace-cleanup.service");
    let timer = dir.join("rustspace-cleanup.timer");
    let system = |args: &[&str]| run("systemctl", args);
    if enable {
        let exe = path
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
            .replace('$', "$$");
        create(
            &service,
            &format!(
                "[Unit]\nDescription=RustSpace cleanup\n[Service]\nType=oneshot\nExecStart=\"{exe}\" --auto\n"
            ),
        )?;
        if let Err(e) = create(
            &timer,
            "[Unit]\nDescription=Check RustSpace schedule\n[Timer]\nOnCalendar=hourly\nPersistent=true\n[Install]\nWantedBy=timers.target\n",
        ) {
            let _ = fs::remove_file(&service);
            return Err(e);
        }
        if let Err(e) = system(&["--user", "daemon-reload"])
            .and_then(|_| system(&["--user", "enable", "--now", "rustspace-cleanup.timer"]))
        {
            let _ = fs::remove_file(&service);
            let _ = fs::remove_file(&timer);
            return Err(e);
        }
    } else {
        system(&["--user", "disable", "--now", "rustspace-cleanup.timer"])?;
        fs::remove_file(timer)?;
        fs::remove_file(service)?;
        system(&["--user", "daemon-reload"])?;
    }
    Ok(())
}
#[cfg(windows)]
fn platform(enable: bool, path: &str) -> io::Result<()> {
    let name = "RustSpace-Cleanup";
    if enable {
        let action = format!("\"{}\" --auto", path.strip_prefix(r"\\?\").unwrap_or(path));
        run(
            "schtasks.exe",
            &[
                "/Create", "/SC", "HOURLY", "/TN", name, "/TR", &action, "/IT",
            ],
        )?;
    } else {
        run("schtasks.exe", &["/Delete", "/TN", name, "/F"])?;
    }
    Ok(())
}
#[test]
#[cfg(target_os = "macos")]
fn valid_user_agent() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("test.plist");
    let body = plist("/Users/example/A & B/RustSpace");
    assert!(body.contains("A &amp; B"));
    assert!(body.contains("--auto"));
    create(&p, &body).unwrap();
    assert!(create(&p, "cannot overwrite").is_err());
    run("/usr/bin/plutil", &["-lint", p.to_str().unwrap()]).unwrap();
}
