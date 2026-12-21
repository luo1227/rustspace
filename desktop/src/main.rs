#![cfg_attr(windows, windows_subsystem = "windows")]
mod schedule;
mod ui;
use model::*;
use rustspace_core::{clean, execute, global, model, scan};
use rustspace_update as update;
use scan::*;
use std::{fs, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    let mode = mode.as_deref().and_then(|s| s.to_str()).unwrap_or("");
    rustspace_core::i18n::Language::System.activate();
    if mode == "--licenses" {
        println!(
            "{}\n{}",
            include_str!("../../LICENSE"),
            include_str!("../../THIRD_PARTY_NOTICES.txt")
        );
        return Ok(());
    }
    if matches!(mode, "--check-update" | "--verify-release") {
        Config::read()?.language.activate();
        return Ok(update::check_only(mode == "--verify-release")?);
    }
    if matches!(mode, "--bench-frames" | "--bench-120") {
        ui::perf::frames(
            args.next()
                .and_then(|v| v.to_str()?.parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(2.)
                .clamp(1., 2.),
            args.next()
                .and_then(|v| v.to_str()?.parse::<usize>().ok())
                .unwrap_or(3)
                .clamp(1, 3),
            mode == "--bench-120",
        )?;
        return Ok(());
    }
    if matches!(
        mode,
        "--json"
            | "--mcp"
            | "--lang"
            | "--auto"
            | "--stream"
            | "--scan"
            | "--plan"
            | "--version"
            | "-V"
    ) {
        rustspace_core::command(mode, args)?;
        return Ok(());
    }
    if !matches!(
        mode,
        "" | "--bench-ui" | "--bench-window" | "--bench-refresh"
    ) {
        println!(
            "rustspace [--json scan|plan DIR | --json clean DIR ID --confirm | --json files PROJECT [KIND] [OFFSET|all] [QUERY] | --json delete-file PROJECT PATH FILE_ID --confirm | --mcp DIR [--allow-clean] [--allow-delete-file] | --stream [DIR…] | --scan [DIR…] | --plan [DIR…] | --auto | --check-update | --verify-release | --bench-ui [DIR] | --bench-window [DIR] | --bench-refresh [DIR] [SECONDS] | --bench-frames [SCALE] [BUFFERS] | --bench-120 [SCALE] [BUFFERS]]"
        );
        return Ok(());
    }
    fs::create_dir_all(data())?;
    let _guard = global::lock(&data().join("instance.lock"))?;
    let mut c = Config::read()?;
    c.language.activate();
    if mode == "--bench-ui" || matches!(mode, "--bench-window" | "--bench-refresh") {
        if let Some(path) = args.next() {
            c.roots = vec![path.into()]
        }
        let r = scan(&c, &Progress::default())?;
        if matches!(mode, "--bench-window" | "--bench-refresh") {
            let duration = args
                .next()
                .and_then(|v| v.to_str()?.parse::<u64>().ok())
                .unwrap_or(6)
                .clamp(3, 300);
            ui::bench(c, r, (mode == "--bench-refresh").then_some(duration))?;
            return Ok(());
        }
        let mut app = ui::Window::new(c, Arc::new(r));
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        let mut surface = cpui::Offscreen::new(1120., 760., 1.)?;
        for i in 0..120 {
            app.page = i / 20;
            ctx.frame(&mut surface, &mut app);
        }
        return Ok(());
    }
    ui::run(c)?;
    Ok(())
}

#[test]
fn desktop_and_update_channel_share_the_same_version() {
    assert_eq!(env!("CARGO_PKG_VERSION"), update::VERSION);
}
