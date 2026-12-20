use crate::{clean::*, global, model::*, scan::*};
use cpui::{
    App, Appearance, Color, FileDialog, FillRule, IconName as I, Options, Rect, Sizing, Ui,
};
use cpui_material::{
    Material, MaterialTheme,
    widgets::{self, Destination, DialogAction},
};
use rustspace_core::{
    i18n::{Language, english, status as localized, tr},
    tf,
};
use std::{
    path::Path,
    sync::{Arc, atomic::Ordering::Relaxed, mpsc},
    time::Duration,
};

mod settings;
mod updates;
use settings::VisualTheme;
fn nav() -> [Destination<'static, usize>; 8] {
    [
        Destination::new(0, I::Layers, tr("空间概览", "Overview")),
        Destination::new(1, I::Folders, tr("项目管理", "Projects")),
        Destination::new(2, I::Package, tr("Cargo 缓存", "Cargo cache")),
        Destination::new(3, I::Wrench, tr("Rustup 工具链", "Rustup")),
        Destination::new(4, I::CalendarCheck, tr("清理策略", "Cleanup policy")),
        Destination::new(5, I::ShieldCheck, tr("目录与白名单", "Folders & safety")),
        Destination::new(6, I::History, tr("操作记录", "History")),
        Destination::new(7, I::Settings, tr("设置", "Settings")),
    ]
}
fn palette(m: &Material) -> [Color; 4] {
    let s = m.scheme;
    let mut colors = if m.dark {
        [0x64d9bf, 0xa9b6ff, 0xffb575, 0x899996]
    } else {
        [0x008773, 0x6874cb, 0xe88a3d, 0x91a49e]
    }
    .map(Color::hex);
    colors[0] = s.primary;
    colors[1] = colors[1].mix(s.tertiary, 0.28);
    colors[2] = colors[2].mix(s.primary, 0.12);
    colors[3] = s.outline;
    colors
}
fn label(ui: &mut Ui, t: impl std::fmt::Display, sz: i32, color: Color) {
    ui.text(t).text_size(sz).text_color(color).response();
}
fn title(ui: &mut Ui, t: impl std::fmt::Display, sz: i32, color: Color) {
    ui.text(t)
        .text_size(sz)
        .font_semibold()
        .text_color(color)
        .response();
}
fn line(ui: &mut Ui, t: impl std::fmt::Display, sz: i32, color: Color) {
    ui.text(t)
        .text_size(sz)
        .w_fill()
        .truncate()
        .text_color(color)
        .response();
}
fn icon(ui: &mut Ui, m: &Material, i: I, t: &str) -> bool {
    ui.add(m.icon_button(i)).aria_label(t).tooltip(t).clicked()
}
fn badge(ui: &mut Ui, i: I, c: Color) {
    ui.row()
        .size(40, 40)
        .rounded(14)
        .items_center()
        .justify_center()
        .bg(c.alpha(0.12))
        .children(|ui| {
            ui.icon(i).size(21).text_color(c);
        });
}
fn dot(ui: &mut Ui, c: Color) {
    ui.canvas(10, 10)
        .paint(|p| p.rounded(Rect::new(0., 0., 10., 10.), 5., c));
}
fn bar(ui: &mut Ui, parts: &[u64], colors: &[Color], base: Color, h: i32) {
    ui.canvas(Sizing::FILL, h).paint(|p| {
        let (w, h) = p.size();
        p.rounded(Rect::new(0., 0., w, h), h / 2., base);
        let total = parts.iter().sum::<u64>().max(1) as f32;
        let mut x = 0.;
        for (&n, &color) in parts.iter().zip(colors) {
            let len = w * n as f32 / total;
            if len > 0. {
                p.rounded(Rect::new(x, 0., (len - 2.).max(2.), h), h / 2., color)
            }
            x += len;
        }
    });
}
fn ring(ui: &mut Ui, parts: [u64; 3], colors: [Color; 4], m: &Material) {
    let s = m.scheme;
    let total = parts.iter().sum::<u64>();
    ui.stack().size(156, 156).children(|ui| {
        ui.canvas(156, 156).paint(|p| {
            p.circle((78., 78.), 67., 15., s.surface_container_high);
            let mut start = -std::f32::consts::FRAC_PI_2;
            for (n, c) in parts.into_iter().zip(colors) {
                let span = std::f32::consts::TAU * n as f32 / total.max(1) as f32;
                if span > 0. {
                    let gap = 0.05f32.min(span * 0.22);
                    let mut path = cpui::Path::new();
                    let steps = (span * 36.).ceil() as usize;
                    for j in 0..=steps {
                        let angle = start + gap / 2. + (span - gap) * j as f32 / steps as f32;
                        let (y, x) = angle.sin_cos();
                        if j == 0 {
                            path.move_to(78. + 75. * x, 78. + 75. * y);
                        } else {
                            path.line_to(78. + 75. * x, 78. + 75. * y);
                        }
                    }
                    for j in (0..=steps).rev() {
                        let angle = start + gap / 2. + (span - gap) * j as f32 / steps as f32;
                        let (y, x) = angle.sin_cos();
                        path.line_to(78. + 59. * x, 78. + 59. * y);
                    }
                    path.close();
                    p.fill_path(&path, FillRule::NonZero, c);
                    start += span;
                }
            }
        });
        ui.column()
            .fill()
            .items_center()
            .justify_center()
            .gap(3)
            .children(|ui| {
                label(ui, tr("总占用", "Total"), 12, s.on_surface_variant);
                title(ui, size(total), 18, s.on_surface);
            });
    });
}
fn path_text(path: &Path) -> String {
    if let Ok(p) = path.strip_prefix(home()) {
        format!("~/{}", p.display())
    } else {
        path.display().to_string()
    }
}
fn card(ui: &mut Ui, m: &Material, body: impl FnOnce(&mut Ui)) {
    ui.column()
        .w_fill()
        .p(20)
        .gap(14)
        .rounded(22)
        .bg(m.scheme.surface_container_lowest)
        .children(body);
}
struct Job {
    progress: Arc<Progress>,
    rx: mpsc::Receiver<(Config, Result<Report, String>, String)>,
    writing: bool,
}
#[derive(Clone, Copy)]
struct Overview {
    totals: [u64; 3],
    count: usize,
    nplans: usize,
    savings: u64,
    at: u64,
}
struct RowIndex {
    key: (usize, usize, u64),
    query: String,
    indices: Arc<Vec<usize>>,
}
pub struct Window {
    pub page: usize,
    c: Config,
    r: Arc<Report>,
    job: Option<Job>,
    message: String,
    query: String,
    filter: usize,
    sort: usize,
    detail: Option<usize>,
    ask: Option<Task>,
    open: bool,
    live: bool,
    compact: bool,
    benchmark: bool,
    refresh: Option<perf::Refresh>,
    updates: updates::Updates,
    accent: settings::Accent,
    save_after: Option<Duration>,
    rows: Option<RowIndex>,
    stats: Option<Overview>,
}
pub fn run(c: Config) -> Result<(), cpui::Error> {
    let options = Options::new("RustSpace")
        .size(1024, 704)
        .min_size(760, 560)
        .icon(
            cpui::Bitmap::from_png(include_bytes!("../../assets/icon.png")).expect("packaged icon"),
        );
    let theme = c.theme(None);
    let mut app = Window::new(c, Arc::default());
    app.live = true;
    let task = app.c.due().then_some(Task::Auto);
    app.start(task);
    cpui::run(theme.options(options), app)
}
pub fn bench(c: Config, r: Report, refresh: Option<u64>) -> Result<(), cpui::Error> {
    let options =
        Options::new(tr("RustSpace · 内存测试", "RustSpace · Memory test")).size(1024, 704);
    let theme = c.theme(None);
    let mut app = Window::new(c, Arc::new(r));
    if let Some(duration) = refresh {
        app.refresh = Some(perf::Refresh::new(duration))
    } else {
        app.benchmark = true;
    }
    cpui::run(theme.options(options), app)
}
impl Window {
    pub fn new(c: Config, r: Arc<Report>) -> Self {
        Self {
            page: 0,
            c,
            r,
            job: None,
            message: String::new(),
            query: String::new(),
            filter: 0,
            sort: 0,
            detail: None,
            ask: None,
            open: false,
            live: false,
            compact: false,
            benchmark: false,
            refresh: None,
            updates: updates::Updates::default(),
            accent: settings::Accent::default(),
            save_after: None,
            rows: None,
            stats: None,
        }
    }
    fn save(&mut self) {
        self.stats = None;
        self.rows = None;
        if self.live
            && let Err(e) = self.c.save()
        {
            self.message = tf!("未能保存 · {e}", "Save failed · {e}");
            self.c.auto = false;
        }
    }
    fn start(&mut self, task: Option<Task>) {
        if self.job.is_some() || !self.live {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        self.job = Some(Job {
            rx,
            progress: progress.clone(),
            writing: task.is_some(),
        });
        self.message.clear();
        let mut c = self.c.clone();
        std::thread::spawn(move || {
            c.language.activate();
            let msg = task
                .map(|t| {
                    crate::execute(&mut c, t, &progress)
                        .unwrap_or_else(|e| tf!("未完成 · {e}", "Incomplete · {e}"))
                })
                .unwrap_or_default();
            let r = scan(&c, &progress).map_err(|e| e.to_string());
            let _ = tx.send((c, r, msg));
        });
    }
    fn check(&mut self, ui: &mut Ui) {
        if let Some(at) = self.save_after
            && !self.job.as_ref().is_some_and(|j| j.writing)
        {
            if ui.elapsed() >= at {
                self.save_after = None;
                self.save()
            } else {
                ui.request_repaint_after(at - ui.elapsed())
            }
        }
        if let Some(job) = &self.job {
            match job.rx.try_recv() {
                Ok((c, r, msg)) => {
                    self.job = None;
                    self.message = msg;
                    let (style, dark, lang, auto_update) = (
                        self.c.visual,
                        self.c.dark,
                        self.c.language,
                        self.c.auto_update,
                    );
                    self.c = c;
                    self.c.language = lang;
                    self.c.auto_update = auto_update;
                    self.c.visual = style;
                    self.c.dark = dark;
                    self.stats = None;
                    self.rows = None;

                    match r {
                        Ok(r) => {
                            self.r = Arc::new(r);
                            self.detail = None
                        }
                        Err(e) => self.message = e,
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.request_repaint_after(Duration::from_millis(120))
                }
                Err(_) => {
                    self.job = None;
                    self.message = tr("任务意外终止", "Task stopped unexpectedly").into();
                    self.c.auto = false;
                }
            }
        } else if self.live && self.c.auto && !self.open {
            if self.c.due() {
                self.start(Some(Task::Auto))
            }
            ui.request_repaint_after(Duration::from_secs(60))
        }
        for (key, white) in [("root", false), ("white", true)] {
            if let Some(p) = ui
                .file_dialog_result(key)
                .and_then(|v| v.first())
                .and_then(|p| p.canonicalize().ok())
            {
                let list = if white {
                    &mut self.c.protect
                } else {
                    &mut self.c.roots
                };
                if !list.contains(&p) {
                    list.push(p);
                    if !white {
                        self.c.auto = false
                    }
                    self.save();
                    if !white {
                        self.start(None)
                    }
                }
            }
        }
    }
    fn confirm(&mut self, task: Task) {
        self.ask = Some(task);
        self.open = true
    }
    fn dialog(&mut self, ui: &mut Ui, m: &Material) {
        if let Some(task) = self.ask.clone() {
            let auto = matches!(task, Task::Auto);
            let (head, ok) = if let Task::Schedule(enable) = task {
                if enable {
                    (
                        tr("注册系统任务？", "Register scheduled task?"),
                        tr("注册", "Register"),
                    )
                } else {
                    (
                        tr("移除系统任务？", "Remove scheduled task?"),
                        tr("移除", "Remove"),
                    )
                }
            } else if auto {
                (
                    tr("开启自动清理？", "Enable automatic cleanup?"),
                    tr("确认开启", "Enable"),
                )
            } else if matches!(task, Task::Target(_, _)) {
                (
                    tr("移除目标平台？", "Remove target?"),
                    tr("确认移除", "Remove"),
                )
            } else if matches!(task, Task::Tool(_)) {
                (
                    tr("卸载工具链？", "Uninstall toolchain?"),
                    tr("确认卸载", "Uninstall"),
                )
            } else {
                (
                    tr("清理所选内容？", "Clean selected items?"),
                    tr("确认清理", "Clean"),
                )
            };
            let action = m
                .alert_dialog(head, &task.description(), ok)
                .dismiss(tr("取消", "Cancel"))
                .show(ui, &mut self.open, "confirm");
            if action == DialogAction::Confirm {
                if let Task::Schedule(enable) = task {
                    if self.live {
                        match crate::schedule::change(enable) {
                            Ok(()) => {
                                self.c.scheduled = enable;
                                self.message = if enable {
                                    tr("系统任务已注册", "Scheduled task registered")
                                } else {
                                    tr("系统任务已移除", "Scheduled task removed")
                                }
                                .into();
                                self.c.record(self.message.clone());
                                self.save()
                            }
                            Err(e) => {
                                self.message =
                                    tf!("修改系统任务失败 · {e}", "Schedule change failed · {e}")
                            }
                        }
                    }
                    return;
                }
                if auto {
                    self.c.auto = true;
                    self.c.last_run = 0;
                    self.save()
                }
                if !auto || self.c.auto {
                    self.start(Some(task))
                }
            }
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, m: &Material) {
        let s = m.scheme;
        let wide = !self.compact;
        ui.column()
            .w(if wide { 206 } else { 76 })
            .h_fill()
            .py(18)
            .gap(18)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .h(52)
                    .px(if wide { 20 } else { 18 })
                    .gap(10)
                    .items_center()
                    .children(|ui| {
                        ui.row()
                            .size(40, 40)
                            .rounded(14)
                            .bg(s.primary)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.icon(I::Cube).size(26).text_color(s.on_primary);
                            });
                        if wide {
                            title(ui, "RustSpace", 20, s.on_surface)
                        }
                    });
                let last = self.page;
                m.desktop_sidebar(ui, &mut self.page, &nav(), wide);
                if self.page != last {
                    self.detail = None;
                    ui.request_repaint()
                }
                ui.spacer();
                if wide && ui.window_size().1 >= 604. {
                    ui.column().w_fill().px(18).gap(9).children(|ui| {
                        ui.row().gap(8).items_center().children(|ui| {
                            dot(ui, if self.c.auto { s.primary } else { s.outline });
                            title(
                                ui,
                                if self.c.auto {
                                    tr("自动清理已开启", "Auto cleanup on")
                                } else {
                                    tr("自动清理已关闭", "Auto cleanup off")
                                },
                                13,
                                s.on_surface,
                            );
                        });
                        label(
                            ui,
                            tf!(
                                "{} 个扫描目录 · {} 项保护",
                                "Roots {} · Protected {}",
                                self.c.roots.len(),
                                self.c.protect.len()
                            ),
                            12,
                            s.on_surface_variant,
                        );
                    });
                }
            });
    }
    // A policy preview needs counts and bytes. Clone paths only when confirming.
    fn stats(&mut self) -> Overview {
        let at = now();
        if let Some(stats) = self.stats
            && stats.at == at
        {
            return stats;
        }
        let mut stats = Overview {
            totals: self.r.totals(),
            count: 0,
            nplans: 0,
            savings: 0,
            at,
        };
        for p in &self.r.projects {
            stats.count += usize::from(p.total() > 0);
            if let Some(l) = self.c.rule(p, at) {
                stats.nplans += 1;
                stats.savings += p.reclaim(l);
            }
        }
        self.stats = Some(stats);
        stats
    }
    fn overview(&mut self, ui: &mut Ui, m: &Material) {
        let s = m.scheme;
        let colors = palette(m);
        let Overview {
            totals,
            count,
            nplans,
            savings,
            ..
        } = self.stats();
        ui.row().w_fill().gap(14).children(|ui| {
            ui.row()
                .w_fill()
                .h(220)
                .px(20)
                .gap(22)
                .items_center()
                .rounded(24)
                .bg(s.surface_container_lowest)
                .children(|ui| {
                    ring(ui, totals, colors, m);
                    ui.column().w_fill().gap(16).children(|ui| {
                        title(ui, tr("占用分布", "Disk usage"), 17, s.on_surface);
                        for (i, t) in [
                            tr("项目构建", "Builds"),
                            tr("Cargo 缓存", "Cargo cache"),
                            "Rustup",
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.row().w_fill().gap(8).items_center().children(|ui| {
                                dot(ui, colors[i]);
                                label(ui, t, 13, s.on_surface_variant);
                                ui.spacer();
                                title(ui, size(totals[i]), 14, s.on_surface);
                            });
                        }
                    });
                });
            ui.column()
                .w(if self.compact { 224 } else { 270 })
                .h(220)
                .p(22)
                .gap(9)
                .rounded(24)
                .bg(s.primary_container)
                .children(|ui| {
                    let ink = s.on_primary_container;
                    ui.row().items_center().gap(8).children(|ui| {
                        ui.icon(I::Sparkle).size(20).text_color(ink);
                        title(ui, tr("按策略可回收", "Reclaimable"), 15, ink);
                    });
                    title(ui, size(savings), 32, ink);
                    label(
                        ui,
                        tf!(
                            "{nplans} 个项目达到闲置条件",
                            "Eligible projects · {nplans}"
                        ),
                        13,
                        ink,
                    );
                    ui.spacer();
                    if ui
                        .add(m.button(tr("查看策略", "View policy")).icon(I::ArrowRight))
                        .clicked()
                    {
                        self.page = 4;
                    }
                });
        });
        card(ui, m, |ui| {
            ui.row().w_fill().items_center().children(|ui| {
                title(ui, tr("项目占用排行", "Largest projects"), 18, s.on_surface);
                ui.spacer();
                if ui
                    .add(
                        m.button(tr("全部项目", "All projects"))
                            .text()
                            .icon(I::ArrowRight),
                    )
                    .clicked()
                {
                    self.page = 1;
                    self.filter = 0;
                    self.query.clear();
                    self.detail = None
                }
            });
            if count == 0 {
                self.empty(ui, m)
            }
            let r = self.r.clone();
            for (i, p) in r
                .projects
                .iter()
                .take(count.min(if ui.window_size().1 < 750. { 5 } else { 6 }))
                .enumerate()
            {
                ui.key(i, |ui| {
                    ui.row().w_fill().gap(14).items_center().children(|ui| {
                        badge(ui, I::Folder, colors[i % 3]);
                        ui.column().w_fill().gap(3).children(|ui| {
                            line(ui, p.name(), 15, s.on_surface);
                            line(ui, path_text(&p.root), 12, s.on_surface_variant)
                        });
                        ui.column()
                            .w(if self.compact { 110 } else { 176 })
                            .children(|ui| {
                                bar(
                                    ui,
                                    &[p.total(), r.projects[0].total() - p.total()],
                                    &[colors[i % 3]],
                                    s.surface_container_high,
                                    8,
                                )
                            });
                        ui.column()
                            .w(88)
                            .children(|ui| title(ui, size(p.total()), 14, s.on_surface));
                        if icon(ui, m, I::ChevronRight, &tf!("查看 {}", "View {}", p.name())) {
                            self.page = 1;
                            self.detail = Some(i)
                        }
                    });
                });
            }
        });
    }
    fn empty(&self, ui: &mut Ui, m: &Material) {
        ui.column()
            .w_fill()
            .p(32)
            .items_center()
            .gap(12)
            .children(|ui| {
                badge(ui, I::Folders, m.scheme.primary);
                label(
                    ui,
                    if self.job.is_some() {
                        tr("正在读取本地目录…", "Scanning local folders…")
                    } else if self.filter == 2 && self.query.trim().is_empty() {
                        tr(
                            "没有符合当前策略的项目，可在「清理策略」查看预设。",
                            "Nothing eligible. Review presets under Cleanup policy.",
                        )
                    } else {
                        tr(
                            "没有匹配项，请调整筛选或扫描目录",
                            "No matches. Change filters or scan folders.",
                        )
                    },
                    14,
                    m.scheme.on_surface_variant,
                );
            });
    }
    fn toggle(&mut self, path: &Path) {
        if let Some(i) = self.c.protect.iter().position(|p| p == path) {
            self.c.protect.remove(i);
        } else if self.c.protected(path) {
            self.page = 5;
            self.detail = None;
            return;
        } else {
            self.c.protect.push(path.to_owned())
        }
        self.save()
    }
    fn projects(&mut self, ui: &mut Ui, m: &Material) {
        let r = self.r.clone();
        let s = m.scheme;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            ui.column().w_fill().children(|ui| {
                ui.add(
                    m.search_bar(&mut self.query)
                        .placeholder(tr("搜索项目名称或路径", "Search by name or path")),
                );
            });
            let t = [
                tr("按占用", "Size"),
                tr("最久闲置", "Oldest"),
                tr("按名称", "Name"),
            ][self.sort];
            if ui.add(m.button(t).tonal().icon(I::Sort)).clicked() {
                self.sort = (self.sort + 1) % 3
            }
        });
        let at = now();
        let key = (
            self.sort,
            self.filter,
            if self.filter == 2 { at / 60 } else { 0 },
        );
        if self
            .rows
            .as_ref()
            .is_none_or(|cache| cache.key != key || cache.query != self.query)
        {
            let q = self.query.trim().to_lowercase();
            let mut indices: Vec<usize> = r
                .projects
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    (q.is_empty() || p.root.to_string_lossy().to_lowercase().contains(&q))
                        && match self.filter {
                            1 => p.total() > 0,
                            2 => self.c.rule(p, at).is_some(),
                            3 => self.c.protected(&p.root),
                            _ => true,
                        }
                })
                .map(|(i, _)| i)
                .collect();
            if self.sort == 1 {
                indices.sort_by_key(|&i| r.projects[i].updated)
            }
            if self.sort == 2 {
                indices.sort_by_cached_key(|&i| r.projects[i].name().to_lowercase())
            }
            self.rows = Some(RowIndex {
                key,
                query: self.query.clone(),
                indices: Arc::new(indices),
            });
        }
        let rows = self.rows.as_ref().unwrap().indices.clone();
        let identity = std::hash::BuildHasher::hash_one(
            &std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default(),
            &self.query,
        );
        ui.row().w_fill().gap(8).items_center().children(|ui| {
            for (i, name) in [
                tr("全部", "All"),
                tr("有构建", "Built"),
                tr("可回收", "Eligible"),
                tr("白名单", "Protected"),
            ]
            .iter()
            .enumerate()
            {
                if ui.add(m.chip(name).selected(self.filter == i)).clicked() {
                    self.filter = i;
                    ui.request_repaint()
                }
            }
            ui.spacer();
            label(
                ui,
                tf!("{} 项", "Items {}", rows.len()),
                13,
                s.on_surface_variant,
            );
            if self.filter == 2
                && !rows.is_empty()
                && ui
                    .add(
                        m.button(tr("按策略清理", "Clean eligible"))
                            .disabled(self.job.is_some()),
                    )
                    .clicked()
            {
                self.confirm(Task::Policy(
                    rows.iter()
                        .filter_map(|&i| {
                            let p = &r.projects[i];
                            self.c
                                .rule(p, at)
                                .map(|l| (p.root.clone(), l, p.reclaim(l)))
                        })
                        .collect(),
                ))
            }
        });
        if rows.is_empty() {
            self.empty(ui, m);
            return;
        }
        ui.column()
            .fill()
            .rounded(22)
            .bg(s.surface_container_lowest)
            .overflow_hidden()
            .children(|ui| {
                ui.key((self.sort, self.filter, identity), |ui| {
                    ui.list(rows.len()).fill().row_height(74).show(|ui, k| {
                        let i = rows[k];
                        let p = &r.projects[i];
                        let protected = self.c.protected(&p.root);
                        ui.row()
                            .w_fill()
                            .h(74)
                            .px(15)
                            .gap(12)
                            .items_center()
                            .children(|ui| {
                                badge(
                                    ui,
                                    if protected { I::ShieldCheck } else { I::Folder },
                                    if protected { s.tertiary } else { s.primary },
                                );
                                ui.column().w_fill().gap(4).children(|ui| {
                                    line(ui, p.name(), 15, s.on_surface);
                                    line(ui, path_text(&p.root), 12, s.on_surface_variant)
                                });
                                ui.column().w(102).gap(3).children(|ui| {
                                    title(ui, size(p.total()), 14, s.on_surface);
                                    label(ui, p.idle(), 12, s.on_surface_variant)
                                });
                                let status = if protected {
                                    tr("已保护", "Protected")
                                } else {
                                    p.blocked.unwrap_or_else(|| {
                                        self.c.rule(p, at).map_or(tr("保留", "Keep"), Level::name)
                                    })
                                };
                                ui.column()
                                    .w(96)
                                    .children(|ui| line(ui, localized(status), 13, s.primary));
                                if self.job.is_none()
                                    && icon(
                                        ui,
                                        m,
                                        if protected { I::ShieldCheck } else { I::Shield },
                                        if protected {
                                            tr("管理保护", "Manage protection")
                                        } else {
                                            tr("加入白名单", "Protect")
                                        },
                                    )
                                {
                                    self.toggle(&p.root)
                                }
                                if icon(
                                    ui,
                                    m,
                                    I::ChevronRight,
                                    &tf!("详情 {}", "Details for {}", p.name()),
                                ) {
                                    self.detail = Some(i)
                                }
                            });
                    });
                });
            });
    }
    fn detail(&mut self, ui: &mut Ui, m: &Material, i: usize) {
        let s = m.scheme;
        let r = self.r.clone();
        let p = &r.projects[i];
        let colors = palette(m);
        let protected = self.c.protected(&p.root);
        ui.row().w_fill().items_center().gap(12).children(|ui| {
            if icon(ui, m, I::ArrowLeft, tr("返回项目", "Back to projects")) {
                self.detail = None
            }
            line(ui, p.name(), 21, s.on_surface);
            let t = if self.c.protect.contains(&p.root) {
                tr("移出白名单", "Unprotect")
            } else if protected {
                tr("管理白名单", "Manage protection")
            } else {
                tr("加入白名单", "Protect")
            };
            if ui
                .add(
                    m.button(t)
                        .icon(I::ShieldCheck)
                        .tonal()
                        .disabled(self.job.is_some()),
                )
                .clicked()
            {
                self.toggle(&p.root)
            }
        });
        card(ui, m, |ui| {
            label(ui, p.target.display(), 13, s.on_surface_variant);
            ui.row().w_fill().items_center().children(|ui| {
                title(ui, size(p.total()), 28, s.on_surface);
                ui.spacer();
                label(
                    ui,
                    tf!("最近活动 · {}", "Last activity · {}", p.idle()),
                    14,
                    s.on_surface_variant,
                );
            });
            bar(ui, &p.parts, &colors, s.surface_container_high, 16);
            ui.row().w_fill().gap(16).children(|ui| {
                for (k, name) in [
                    tr("增量", "Incremental"),
                    tr("调试其余", "Other debug"),
                    tr("发布等", "Release etc."),
                    tr("保留", "Keep"),
                ]
                .iter()
                .enumerate()
                {
                    ui.column().w_fill().gap(4).children(|ui| {
                        ui.row().gap(7).items_center().children(|ui| {
                            dot(ui, colors[k]);
                            label(ui, name, 13, s.on_surface_variant)
                        });
                        title(ui, size(p.parts[k]), 16, s.on_surface);
                    });
                }
            });
        });
        if protected || p.blocked.is_some() {
            title(
                ui,
                if protected {
                    tr("白名单保护中", "Protected from cleanup")
                } else {
                    localized(p.blocked.unwrap())
                },
                16,
                s.primary,
            );
        } else {
            card(ui, m, |ui| {
                title(ui, tr("手动清理", "Manual cleanup"), 18, s.on_surface);
                for (k, l) in Level::ALL.into_iter().enumerate() {
                    let n = p.reclaim(l);
                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        badge(ui, [I::Zap, I::Bug, I::Layers][k], colors[k]);
                        ui.column().w_fill().gap(3).children(|ui| {
                            title(ui, l.name(), 15, s.on_surface);
                            line(
                                ui,
                                [
                                    tr("仅清理 incremental", "Only incremental compilation data"),
                                    tr(
                                        "包含增量缓存和 Debug 产物",
                                        "Includes incremental and debug builds",
                                    ),
                                    tr(
                                        "包含前两级、Release 和交叉编译产物",
                                        "Also includes release and cross builds",
                                    ),
                                ][k],
                                13,
                                s.on_surface_variant,
                            );
                        });
                        if ui
                            .add(
                                m.button(&tf!("清理 {}", "Clean {}", size(n)))
                                    .tonal()
                                    .disabled(n == 0 || self.job.is_some()),
                            )
                            .clicked()
                        {
                            self.confirm(Task::Projects(vec![(p.root.clone(), l, n)]))
                        }
                    });
                }
            });
            label(
                ui,
                tr(
                    "保留未识别文件和目录。下次构建可能耗时更长。",
                    "Unrecognized items are kept. Your next build may take longer.",
                ),
                13,
                s.on_surface_variant,
            );
        }
    }
    fn resources(&mut self, ui: &mut Ui, m: &Material, tools: bool) {
        let r = self.r.clone();
        let s = m.scheme;
        let colors = palette(m);
        let (path, total, desc) = if tools {
            (
                rust_home(),
                r.totals()[2],
                tr(
                    "保护默认、活动、链接、目录覆盖和扫描项目指定的工具链。",
                    "Default, active, linked, overridden and project-pinned toolchains are protected.",
                ),
            )
        } else {
            (
                cargo_home(),
                r.totals()[1],
                tr(
                    "全局缓存仅手动清理。保留已安装命令、配置和凭据。",
                    "Only manual cleanup. Your installed commands, settings and credentials are kept.",
                ),
            )
        };
        ui.column()
            .w_fill()
            .p(22)
            .rounded(22)
            .gap(9)
            .bg(s.secondary_container)
            .children(|ui| {
                let ink = s.on_secondary_container;
                label(ui, path.display(), 14, ink);
                title(ui, size(total), 30, ink);
                label(ui, desc, 14, ink);
            });
        if tools {
            if !r.issue.is_empty() {
                label(ui, localized(&r.issue), 14, s.error)
            }
            for t in &r.tools {
                card(ui, m, |ui| {
                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        badge(ui, I::Terminal, colors[1]);
                        ui.column().w_fill().gap(5).children(|ui| {
                            line(ui, &t.name, 16, s.on_surface);
                            label(ui, localized(&t.label), 13, s.primary);
                        });
                        title(ui, size(t.bytes), 16, s.on_surface);
                        if ui
                            .add(
                                m.button(tr("卸载", "Uninstall"))
                                    .icon(if t.locked { I::Lock } else { I::Trash })
                                    .tonal()
                                    .disabled(t.locked || self.job.is_some()),
                            )
                            .clicked()
                        {
                            self.confirm(Task::Tool(t.name.clone()))
                        }
                    });
                    if !t.targets.is_empty() {
                        label(
                            ui,
                            tr(
                                "已安装目标平台 · 以下占用已计入工具链",
                                "Installed targets · Already included in toolchain size",
                            ),
                            13,
                            s.on_surface_variant,
                        );
                    }
                    for target in &t.targets {
                        ui.row().w_fill().gap(12).items_center().children(|ui| {
                            ui.icon(I::Cpu).size(20).text_color(s.primary);
                            line(ui, &target.triple, 14, s.on_surface);
                            label(ui, size(target.bytes), 14, s.on_surface_variant);
                            if ui
                                .add(
                                    m.button(if target.protected {
                                        tr("已保护", "Protected")
                                    } else {
                                        tr("移除", "Remove")
                                    })
                                    .text()
                                    .disabled(target.protected || self.job.is_some()),
                                )
                                .aria_label(tf!("移除 {}", "Remove {}", target.triple))
                                .clicked()
                            {
                                self.confirm(Task::Target(t.name.clone(), target.triple.clone()))
                            }
                        });
                    }
                });
            }
        } else {
            card(ui, m, |ui| {
                for (i, (&n, (dir, name, desc))) in r.caches.iter().zip(global::CACHES).enumerate()
                {
                    ui.row().w_fill().gap(14).items_center().children(|ui| {
                        let c = colors[i % 3];
                        badge(
                            ui,
                            [
                                I::FileArchive,
                                I::FileCode,
                                I::Database,
                                I::GitBranch,
                                I::Archive,
                            ][i],
                            c,
                        );
                        ui.column().w_fill().gap(4).children(|ui| {
                            let name = localized(name);
                            title(ui, format!("{name}   ·   {dir}"), 15, s.on_surface);
                            line(ui, localized(desc), 13, s.on_surface_variant);
                        });
                        ui.column().w(106).gap(8).children(|ui| {
                            title(ui, size(n), 14, s.on_surface);
                            bar(ui, &[n, total - n], &[c], s.surface_container_high, 6);
                        });
                        if ui
                            .add(
                                m.button(tr("清理", "Clean"))
                                    .tonal()
                                    .disabled(n == 0 || self.job.is_some()),
                            )
                            .aria_label(tf!("清理{}", "Clean {}", localized(name)))
                            .clicked()
                        {
                            self.confirm(Task::Cache(i, n))
                        }
                    });
                }
            });
        }
    }
    fn thresholds(&mut self, days: [u64; 3]) {
        if days == self.c.days {
            return;
        }
        self.c.days = days;
        // A shorter policy must never delete data silently after a settings change.
        if self.c.auto {
            self.c.auto = false;
            self.message = tr(
                "规则已变更，自动清理已暂停。请核对预览后重新开启。",
                "Policy changed. Review the preview before re-enabling automatic cleanup.",
            )
            .into();
        }
        self.save()
    }
    fn policy(&mut self, ui: &mut Ui, m: &Material) {
        let s = m.scheme;
        let colors = palette(m);
        let busy = self.job.is_some();
        let mut chosen = PRESETS.iter().position(|v| v == &self.c.days).unwrap_or(3);
        let names = [
            tr("保守", "Gentle"),
            tr("均衡", "Balanced"),
            tr("积极", "Aggressive"),
            tr("自定义", "Custom"),
        ];
        ui.column().w_fill().p(16).rounded(22).gap(10).bg(s.surface_container_lowest).children(|ui|{
            ui.row().w_fill().items_center().children(|ui|{
                title(ui,tr("预设策略","Presets"),17,s.on_surface);
                ui.spacer();
                label(ui,tf!("当前 · {}","Active · {}",names[chosen]),13,s.primary);
            });
            ui.row().w_fill().gap(8).disabled(busy).children(|ui|{
                for (i,days) in PRESETS.iter().enumerate(){
                    let selected=chosen==i;
                    ui.column().w_fill().gap(4).items_center().children(|ui|{
                        let text=if i==1{tr("均衡 · 推荐","Balanced · Default")}else{names[i]};
                        let btn=m.button(text).w_fill();
                        if ui.add(if selected{btn.filled()}else{btn.tonal()}).aria_label(text).clicked(){chosen=i;self.thresholds(*days);ui.request_repaint()}
                        label(ui,tf!("{} / {} / {} 天","{} / {} / {} days",days[0],days[1],days[2]),13,s.on_surface_variant);
                    });
                }
            });
            label(ui,tr("依次为增量、调试、全部构建。下方可逐级微调。","Days until incremental, debug and full cleanup. Fine-tune each tier below."),13,s.on_surface_variant);
        });
        card(ui, m, |ui| {
            ui.row().w_fill().gap(14).items_center().children(|ui| {
                badge(ui, I::Repeat, colors[0]);
                ui.column().w_fill().gap(4).children(|ui| {
                    title(
                        ui,
                        tr("自动分级清理", "Automatic cleanup"),
                        17,
                        s.on_surface,
                    );
                    label(
                        ui,
                        tr(
                            "启动时和运行期间每天检查一次，白名单优先。",
                            "Check daily while open. Protected projects are skipped.",
                        ),
                        13,
                        s.on_surface_variant,
                    );
                });
                let mut enable = self.c.auto;
                ui.row().disabled(busy).children(|ui| {
                    if ui
                        .add(m.switch(&mut enable, ""))
                        .aria_label(tr("自动分级清理", "Automatic cleanup"))
                        .changed()
                    {
                        if enable {
                            self.confirm(Task::Auto)
                        } else {
                            self.c.auto = false;
                            self.save()
                        }
                    }
                });
            });
        });
        card(ui, m, |ui| {
            title(ui, tr("闲置阈值", "Idle thresholds"), 18, s.on_surface);
            label(
                ui,
                tr(
                    "按源码、清单和构建产物的最近修改时间计算，执行符合条件的最高一级。",
                    "Use the highest tier reached since the last edit to sources, manifests or builds.",
                ),
                13,
                s.on_surface_variant,
            );
            for (i, l) in Level::ALL.into_iter().enumerate() {
                let days = self.c.days[i];
                let lo = if i == 0 { 1 } else { self.c.days[i - 1] + 1 };
                let hi = if i == 2 { 3650 } else { self.c.days[i + 1] - 1 };
                ui.row().w_fill().items_center().gap(12).children(|ui| {
                    badge(ui, [I::Zap, I::Bug, I::Layers][i], colors[i]);
                    ui.column().w_fill().gap(4).children(|ui| {
                        title(ui, l.name(), 15, s.on_surface);
                        line(
                            ui,
                            [
                                tr("清理增量编译缓存", "Remove incremental compilation data"),
                                tr("增加 Debug 构建产物", "Also remove debug builds"),
                                tr(
                                    "增加 Release 等可识别产物",
                                    "Also remove release and other known builds",
                                ),
                            ][i],
                            13,
                            s.on_surface_variant,
                        );
                    });
                    if ui
                        .add(m.icon_button(I::Minus).disabled(busy || days <= lo))
                        .aria_label(tf!("减少{}", "Decrease {}", l.name()))
                        .clicked()
                    {
                        let mut next = self.c.days;
                        next[i] -= 1;
                        self.thresholds(next);
                        ui.request_repaint()
                    }
                    ui.column()
                        .w(66)
                        .items_center()
                        .children(|ui| title(ui, tf!("{days} 天", "{days} d"), 16, s.on_surface));
                    if ui
                        .add(m.icon_button(I::Plus).disabled(busy || days >= hi))
                        .aria_label(tf!("增加{}", "Increase {}", l.name()))
                        .clicked()
                    {
                        let mut next = self.c.days;
                        next[i] += 1;
                        self.thresholds(next);
                        ui.request_repaint()
                    }
                });
            }
        });
        let stats = self.stats();
        card(ui, m, |ui| {
            if stats.nplans == 0 {
                label(
                    ui,
                    if busy {
                        tr("等待扫描结果…", "Waiting for scan results…")
                    } else if self.r.projects.is_empty() {
                        tr(
                            "未找到项目。请在「目录与白名单」中添加项目目录。",
                            "No projects found. Add a scan folder under Folders & safety.",
                        )
                    } else {
                        tr(
                            "目前没有符合规则的构建产物。受保护的项目会跳过。",
                            "No eligible builds yet. Protected projects are excluded.",
                        )
                    },
                    13,
                    s.on_surface_variant,
                );
            }
            ui.row().w_fill().gap(10).items_center().children(|ui| {
                title(
                    ui,
                    tf!(
                        "预览 · {} 项 · {}",
                        "Preview · Projects {} · {}",
                        stats.nplans,
                        size(stats.savings)
                    ),
                    16,
                    s.on_surface,
                );
                ui.spacer();
                if ui.add(m.button(tr("查看明细", "Details")).text()).clicked() {
                    self.page = 1;
                    self.detail = None;
                    self.filter = 2;
                    self.query.clear()
                }
                if ui
                    .add(
                        m.button(tr("立即清理", "Clean now"))
                            .disabled(stats.nplans == 0 || busy),
                    )
                    .clicked()
                {
                    self.confirm(Task::Policy(self.r.plans(&self.c)))
                }
            });
        });
        card(ui, m, |ui| {
            ui.row().w_fill().items_center().gap(14).children(|ui| {
                badge(ui, I::AlarmClock, colors[1]);
                ui.column().w_fill().gap(4).children(|ui| {
                    title(
                        ui,
                        tr("退出后定时检查", "Check while closed"),
                        15,
                        s.on_surface,
                    );
                    label(
                        ui,
                        tr(
                            "可选的系统任务，跟随自动清理开关。全局缓存与工具链始终手动管理。",
                            "Optional system task. Global caches and toolchains are always manual.",
                        ),
                        13,
                        s.on_surface_variant,
                    );
                });
                if ui
                    .add(
                        m.button(if self.c.scheduled {
                            tr("移除任务", "Remove task")
                        } else {
                            tr("注册任务", "Register task")
                        })
                        .tonal()
                        .disabled(busy),
                    )
                    .clicked()
                {
                    self.confirm(Task::Schedule(!self.c.scheduled))
                }
            });
        });
    }
    fn directories(&mut self, ui: &mut Ui, m: &Material) {
        let s = m.scheme;
        let busy = self.job.is_some();
        for white in [false, true] {
            card(ui, m, |ui| {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    title(
                        ui,
                        if white {
                            tr("项目白名单", "Protected folders")
                        } else {
                            tr("扫描目录", "Scan folders")
                        },
                        18,
                        s.on_surface,
                    );
                    ui.spacer();
                    if !white {
                        for (t, dirs) in [
                            (tr("主目录", "Home"), vec![home()]),
                            (tr("所有磁盘", "All drives"), disks()),
                        ] {
                            if ui.add(m.button(t).text().disabled(busy)).clicked() {
                                self.c.roots = dirs;
                                self.c.auto = false;
                                self.save();
                                self.start(None)
                            }
                        }
                    }
                    if ui
                        .add(
                            m.button(if white {
                                tr("添加保护", "Protect folder")
                            } else {
                                tr("添加目录", "Add folder")
                            })
                            .icon(I::FolderPlus)
                            .tonal()
                            .disabled(busy),
                        )
                        .clicked()
                    {
                        ui.show_file_dialog(
                            if white { "white" } else { "root" },
                            FileDialog::open_folder(),
                        );
                    }
                });
                label(
                    ui,
                    if white {
                        tr(
                            "保护所选目录及其子项目，同时保护共享构建目录的上级工作区。",
                            "Includes nested projects and parent workspaces sharing build files.",
                        )
                    } else {
                        tr(
                            "递归查找 Cargo.toml。无法访问的目录与符号链接会跳过。切换范围会关闭自动清理。",
                            "Looks for Cargo.toml. Links and inaccessible folders are skipped. Scope changes turn off auto cleanup.",
                        )
                    },
                    13,
                    s.on_surface_variant,
                );
                let list = if white {
                    &mut self.c.protect
                } else {
                    &mut self.c.roots
                };
                let mut remove = None;
                for (i, path) in list.iter().enumerate() {
                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        badge(
                            ui,
                            if white { I::ShieldCheck } else { I::Folder },
                            s.primary,
                        );
                        line(ui, path.display(), 14, s.on_surface);
                        if ui
                            .add(
                                m.icon_button(I::Close)
                                    .disabled(busy || (!white && list.len() == 1)),
                            )
                            .aria_label(tf!("移除 {}", "Remove {}", path.display()))
                            .clicked()
                        {
                            remove = Some(i)
                        }
                    });
                }
                if list.is_empty() {
                    label(
                        ui,
                        tr("尚未添加保护目录", "No protected folders yet"),
                        14,
                        s.outline,
                    )
                }
                if let Some(i) = remove {
                    list.remove(i);
                    if !white {
                        self.c.auto = false
                    }
                    self.save();
                    if !white {
                        self.start(None)
                    }
                }
            });
        }
    }
    fn history(&self, ui: &mut Ui, m: &Material) {
        let s = m.scheme;
        card(ui, m, |ui| {
            title(
                ui,
                tr("最近 60 次操作", "Last 60 actions"),
                17,
                s.on_surface,
            );
            if self.c.history.is_empty() {
                label(
                    ui,
                    tr(
                        "还没有执行过清理或卸载。",
                        "No cleanup or uninstall actions yet.",
                    ),
                    14,
                    s.on_surface_variant,
                )
            }
            for event in &self.c.history {
                if let Some((stamp, msg)) = event.split_once('|') {
                    let elapsed = now().saturating_sub(stamp.parse().unwrap_or(0));
                    let when = if elapsed < 60 {
                        tr("刚刚", "Just now").into()
                    } else if elapsed < 3600 {
                        tf!("{} 分钟前", "{} min ago", elapsed / 60)
                    } else if elapsed < DAY {
                        tf!("{} 小时前", "{} h ago", elapsed / 3600)
                    } else {
                        tf!("{} 天前", "{} d ago", elapsed / DAY)
                    };
                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        badge(ui, I::History, s.primary);
                        ui.column().w_fill().gap(4).children(|ui| {
                            label(ui, rustspace_core::i18n::history(msg), 14, s.on_surface);
                            label(ui, when, 12, s.on_surface_variant)
                        });
                    });
                }
            }
        });
    }
}
impl App for Window {
    fn close_requested(&mut self, _: cpui::Window) -> bool {
        if self.updates.writing() || self.job.as_ref().is_some_and(|j| j.writing) {
            return false;
        }
        if self.save_after.take().is_some() {
            self.save()
        }
        true
    }
    fn ui(&mut self, ui: &mut Ui) {
        self.c.language.activate();
        ui.set_locale(if english() {
            cpui::Locale::en()
        } else {
            cpui::Locale::zh_cn()
        });
        if let Some(timer) = &mut self.refresh {
            self.page = timer.tick(ui)
        }
        if self.benchmark {
            let t = ui.elapsed().as_millis();
            if t > 4800 {
                ui.quit();
                return;
            }
            self.page = ((t / 400) as usize).min(7);
            if t >= 3200 {
                self.page = 0
            }
            ui.request_repaint_after(Duration::from_millis(150));
        }
        self.check(ui);
        if self.live && self.updates.poll(ui, self.c.auto_update) {
            self.message = tr(
                "新版本已安装，重开应用生效。",
                "Update installed. Reopen RustSpace to use it.",
            )
            .into();
        }
        self.compact = ui.window_size().0 < 1000.;
        if self.c.visual.accent {
            self.accent.poll(ui)
        }
        let (m, pair) = self.c.theme(self.accent.color).apply_with_previews(ui);
        let s = m.scheme;
        ui.row().fill().bg(s.surface_container_low).children(|ui|{
            self.sidebar(ui,&m);
            ui.column().fill().px(if self.compact{16}else{26}).pb(20).gap(14).bg(s.surface).children(|ui|{
                ui.row().w_fill().h(86).pt(10).gap(10).items_center().children(|ui|{
                    ui.column().w_fill().gap(5).children(|ui|{
                        title(ui,nav()[self.page].label,25,s.on_surface);
                        if let Some(job)=&self.job{
                            line(ui,tf!("{} · {} 个目录 · {} 项","{} · Folders {} · Items {}",if job.writing{tr("正在校验和处理","Processing")}else{tr("扫描中","Scanning")},job.progress.dirs.load(Relaxed),job.progress.found.load(Relaxed)),13,s.primary)
                        }else{
                            line(ui,tf!("{} 个项目  ·  {} 个目录  ·  {:.1} 秒  ·  {} 处读取异常","Projects {}  ·  Folders {}  ·  {:.1} s  ·  Errors {}",self.r.projects.len(),self.r.scanned,self.r.elapsed,self.r.errors),13,s.on_surface_variant)
                        }
                    });
                    if icon(ui,&m,if m.dark{I::Sun}else{I::Moon},tr("切换明暗","Toggle theme")){self.c.visual.follow=false;self.c.dark= !m.dark;self.appearance_changed(ui)}
                    if let Some(job)=&self.job{
                        if ui.add(m.button(if job.writing{tr("处理中","Working")}else{tr("停止扫描","Stop scan")}).tonal().disabled(job.writing)).clicked(){job.progress.stopped.store(true,Relaxed)}
                    }else if ui.add(m.button(tr("重新扫描","Rescan")).icon(I::Refresh)).clicked(){self.start(None)}
                });
                if self.job.is_some(){widgets::indeterminate_linear_progress(ui,&m,Sizing::FILL)}
                if !self.message.is_empty(){
                    ui.row().w_fill().rounded(15).px(14).bg(s.secondary_container).items_center().children(|ui|{
                        line(ui,&self.message,14,s.on_secondary_container);
                        if icon(ui,&m,I::Close,tr("关闭提示","Dismiss")){self.message.clear()}
                    });
                }
                ui.key((self.page,self.detail),|ui|{
                    if self.page==1 && self.detail.is_none(){self.projects(ui,&m);return}
                    ui.scroll().fill().children(|ui|{
                        ui.column().w_fill().gap(16).pb(16).children(|ui|match self.page{
                            0=>self.overview(ui,&m),1=>self.detail(ui,&m,self.detail.unwrap()),2|3=>self.resources(ui,&m,self.page==3),
                            4=>self.policy(ui,&m),5=>self.directories(ui,&m),6=>self.history(ui,&m),_=>self.settings(ui,&m,&pair)
                        });
                    });
                });
            });
        });
        self.dialog(ui, &m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    fn harness() -> Harness<Window> {
        let projects = (0..4000)
            .map(|i| Project {
                root: format!("/work/demo-{i}").into(),
                target: format!("/work/demo-{i}/target").into(),
                parts: [123456, 876543, 102400, 8],
                updated: now() - 20 * DAY,
                blocked: None,
            })
            .collect();
        let r = Report {
            projects,
            caches: vec![800; 5],
            ..Default::default()
        };
        Harness::with(
            Setup::new().size(1120, 760).motion(false),
            Window::new(
                Config {
                    language: Language::Zh,
                    ..Config::default()
                },
                Arc::new(r),
            ),
        )
    }
    #[test]
    fn navigation_search_protect_and_dark() {
        let mut h = harness();
        h.settle();
        h.click(Role::Button, "全部项目");
        h.settle();
        assert_eq!(h.app.page, 1);
        assert!(h.all(Role::Label).len() < 200);
        h.click(Role::Button, "详情 demo-0");
        h.settle();
        assert_eq!(h.app.detail, Some(0));
        h.click(Role::Button, "加入白名单");
        h.settle();
        assert_eq!(h.app.c.protect.len(), 1);
        h.click(Role::Button, "移出白名单");
        h.settle();
        h.click(Role::Button, "返回项目");
        h.settle();
        h.click(Role::TextInput, "搜索项目名称或路径");
        h.type_text("demo-3999");
        h.settle();
        assert!(h.find(Role::Button, "详情 demo-3999").is_some());
        assert!(h.find(Role::Button, "详情 demo-0").is_none());
        h.click(Role::Button, "切换明暗");
        h.settle();
        assert!(h.ctx.theme().is_dark());
    }
    #[test]
    fn policy_and_confirmation() {
        let mut h = harness();
        h.settle();
        h.click(Role::Tab, "清理策略");
        h.settle();
        assert_eq!(h.app.page, 4);
        h.click(Role::Button, "增加增量缓存");
        h.settle();
        assert_eq!(h.app.c.days, [8, 15, 30]);
        h.click(Role::Switch, "自动分级清理");
        h.settle();
        assert!(h.app.open);
        h.click(Role::Button, "取消");
        h.settle();
        assert!(!h.app.c.auto);
        h.scroll_at((460., 550.), 0., 460.);
        h.settle();
        h.click(Role::Button, "立即清理");
        h.settle();
        assert!(h.app.open);
        h.click(Role::Button, "取消");
        h.settle();
        assert!(!h.app.open);
        h.resize(760, 560);
        h.settle();
        for (i, d) in nav().iter().enumerate() {
            h.click(Role::Tab, d.label);
            h.settle();
            assert_eq!(h.app.page, i)
        }
    }
}
pub mod perf;
#[cfg(test)]
mod showcase;
