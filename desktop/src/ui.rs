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

mod directories;
mod files;
mod history;
mod overview;
mod policy;
mod projects;
mod resources;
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
struct Preview {
    previous: Arc<Report>,
    rows: mpsc::Receiver<Project>,
}
struct Job {
    preview: Option<Preview>,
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
    browser: Option<files::Browser>,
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
            browser: None,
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
        let (rows, batches) = mpsc::sync_channel(512);
        // Manual rescans inside a detail view keep that view until it is
        // refreshed. A write always waits for its verified final report.
        let stream = task.is_none() && self.detail.is_none();
        let preview = stream.then(|| Preview {
            previous: std::mem::take(&mut self.r),
            rows: batches,
        });
        self.rows = None;
        self.stats = None;
        self.job = Some(Job {
            preview,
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
            let r = if stream {
                scan_stream(&c, &progress, |p| {
                    if rows.send(p.clone()).is_err() {
                        progress.stopped.store(true, Relaxed)
                    }
                })
            } else {
                scan(&c, &progress)
            }
            .map_err(|e| e.to_string());
            let _ = tx.send((c, r, msg));
        });
    }
    // Keep navigation anchored to the same root as larger projects arrive.
    fn replace_report(&mut self, r: Arc<Report>) {
        self.detail = self.detail.and_then(|i| {
            r.projects
                .iter()
                .position(|p| p.root == self.r.projects[i].root)
        });
        if self.detail.is_none() {
            self.browser = None;
        }
        self.r = r;
        self.rows = None;
        self.stats = None;
    }

    fn preview_projects(&mut self) {
        let Some(preview) = self.job.as_ref().and_then(|j| j.preview.as_ref()) else {
            return;
        };
        let mut incoming = preview.rows.try_iter().take(512).peekable();
        if incoming.peek().is_none() {
            return;
        }
        let active = self.detail.map(|i| self.r.projects[i].root.clone());
        let report = Arc::make_mut(&mut self.r);
        report.projects.extend(incoming);
        sort_projects(&mut report.projects);
        self.detail = active.and_then(|root| report.projects.iter().position(|p| p.root == root));
        self.stats = None;
        self.rows = None;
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
        self.preview_projects();
        if let Some(job) = &self.job {
            match job.rx.try_recv() {
                Ok((c, r, msg)) => {
                    let job = self.job.take().unwrap();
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
                            self.replace_report(Arc::new(r));
                            if job.preview.is_none()
                                && let Some(browser) = &mut self.browser
                            {
                                browser.refresh(&self.c);
                            }
                        }
                        Err(e) => {
                            if let Some(preview) = job.preview {
                                self.replace_report(preview.previous);
                            }
                            self.message = e;
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.request_repaint_after(Duration::from_millis(if job.preview.is_some() {
                        40
                    } else {
                        120
                    }))
                }
                Err(_) => {
                    if let Some(preview) = self.job.take().unwrap().preview {
                        self.replace_report(preview.previous);
                    }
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
            } else if matches!(task, Task::File(..)) {
                (
                    tr("仅删除这个文件？", "Delete this file only?"),
                    tr("永久删除", "Delete permanently"),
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
                    self.browser = None;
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
                            if job.preview.is_some(){
                                line(ui,tf!("扫描中 · 已完成 {} / 已发现 {} 个项目 · {} 个目录","Scanning · {} of {} projects measured · {} folders",self.r.projects.len(),job.progress.found.load(Relaxed),job.progress.dirs.load(Relaxed)),13,s.primary)
                            }else{
                            line(ui,tf!("{} · {} 个目录 · {} 项","{} · Folders {} · Items {}",if job.writing{tr("正在校验和处理","Processing")}else{tr("扫描中","Scanning")},job.progress.dirs.load(Relaxed),job.progress.found.load(Relaxed)),13,s.primary)}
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
                ui.key((self.page,self.detail,self.browser.is_some()),|ui|{
                    if self.page==1 && self.browser.is_some() && let Some(i)=self.detail {self.file_list(ui,&m,i);return}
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
    fn project_preview_resorts_keeps_selection_and_rolls_back_on_cancel() {
        let mut h = harness();
        let (tx, rx) = mpsc::channel();
        let (rows, read) = mpsc::sync_channel(8);
        let previous = std::mem::take(&mut h.app.r);
        let mut small = previous.projects[0].clone();
        small.parts = [1024, 0, 0, 0];
        let progress = Arc::new(Progress::default());
        progress.found.store(8, Relaxed);
        h.app.job = Some(Job {
            progress,
            rx,
            writing: false,
            preview: Some(Preview {
                previous: previous.clone(),
                rows: read,
            }),
        });
        h.app.page = 1;
        rows.send(small.clone()).unwrap();
        h.frame();
        assert_eq!(h.app.r.projects.len(), 1);
        assert_eq!(h.app.stats().totals[0], 1024);
        h.app.detail = Some(0);
        rows.send(previous.projects[1].clone()).unwrap();
        h.frame();
        assert_eq!(h.app.detail, Some(1));
        assert_eq!(h.app.r.projects[1].root, small.root);
        assert_eq!(h.app.stats().totals[0], previous.projects[1].total() + 1024);
        tx.send((h.app.c.clone(), Err("canceled".into()), String::new()))
            .unwrap();
        h.frame();
        assert!(h.app.job.is_none());
        assert_eq!(h.app.detail, Some(0));
        assert!(Arc::ptr_eq(&previous, &h.app.r));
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
    fn file_browser_filters_and_confirms_one_path() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap().join("rustspace");
        for (path, len) in [
            ("Cargo.toml", 0),
            ("docs/media/RustSpace.mp4", 6957076),
            ("docs/media/RustSpace.webp", 2952464),
            ("dist/RustSpace.zip", 4897390),
            (".work/frames/001.png", 318044),
            ("assets/icon.png", 28027),
            ("target/debug/.cargo-lock", 0),
        ] {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::File::create(path).unwrap().set_len(len).unwrap();
        }
        let mut h = harness();
        let r = Arc::make_mut(&mut h.app.r);
        r.projects.truncate(8);
        r.projects[0].root = root.clone();
        r.projects[0].target = root.join("target");
        h.app.page = 1;
        h.app.detail = Some(0);
        h.settle();
        h.click(Role::Button, "文件明细");
        let action = format!(
            "删除 {}",
            Path::new("docs")
                .join("media")
                .join("RustSpace.mp4")
                .display()
        );
        for _ in 0..60 {
            h.settle();
            if h.find(Role::Button, &action).is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(capture) = std::env::var_os("RUSTSPACE_FILE_CAPTURE") {
            showcase::save(&h, Path::new(&capture))
        }
        h.click(Role::TextInput, "搜索文件名或相对路径");
        h.type_text("mp4");
        h.settle();
        assert!(
            h.find(
                Role::Button,
                &format!("删除 {}", Path::new("assets").join("icon.png").display())
            )
            .is_none()
        );
        h.click(Role::Button, &action);
        h.settle();
        assert!(h.find(Role::Button, "永久删除").is_some());
        assert!(
            h.app
                .ask
                .as_ref()
                .unwrap()
                .description()
                .contains("6957076")
        );
        h.click(Role::Button, "取消");
        h.settle();
        assert!(root.join("docs/media/RustSpace.mp4").is_file());
        h.click(Role::Button, "返回详情");
        h.settle();
        assert!(h.app.browser.is_none());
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
