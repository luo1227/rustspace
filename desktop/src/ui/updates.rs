use super::*;
use crate::update::{self, Failure, Release};

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Current,
    Available(Release),
    Installed(String),
    Failed(Failure),
}
type Response = Result<State, Failure>;
#[derive(Default)]
pub(super) struct Updates {
    pending: Option<mpsc::Receiver<Response>>,
    installing: bool,
    next: Duration,
    state: State,
}
impl Updates {
    pub(super) fn writing(&self) -> bool {
        self.installing && self.pending.is_some()
    }
    fn begin(&mut self, install: bool) {
        if self.pending.is_some() || matches!(self.state, State::Installed(_)) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let selected = if let State::Available(r) = &self.state {
            Some(r.clone())
        } else {
            None
        };
        self.installing = install;
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let r = match selected {
                    Some(r) if install => r,
                    _ => update::latest()?,
                };
                if !r.newer() {
                    return Ok(State::Current);
                }
                if !install {
                    return Ok(State::Available(r));
                }
                r.install()?;
                Ok(State::Installed(r.version))
            })();
            let _ = tx.send(result);
        });
    }
    pub(super) fn poll(&mut self, ui: &mut Ui, enabled: bool) -> bool {
        let mut installed = false;
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    self.state = result.unwrap_or_else(State::Failed);
                    installed = matches!(self.state, State::Installed(_));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.state = State::Failed(Failure::Network)
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if enabled && self.pending.is_none() && !matches!(self.state, State::Installed(_)) {
            let now = ui.elapsed();
            if now >= self.next {
                self.next = now + Duration::from_secs(DAY);
                self.begin(true)
            }
            ui.request_repaint_after(self.next.saturating_sub(now))
        }
        if self.pending.is_some() {
            ui.request_repaint_after(Duration::from_millis(150))
        }
        installed
    }
    fn text(&self) -> String {
        if self.pending.is_some() {
            return if self.installing {
                tr("正在检查并更新…", "Checking and updating…")
            } else {
                tr("正在检查…", "Checking…")
            }
            .into();
        }
        match &self.state {
            State::Idle => tr(
                "仅接收正式版，更新前校验签名和文件摘要。",
                "Stable releases only. Signatures and file digests are verified.",
            )
            .into(),
            State::Current => tr("已是最新正式版", "Up to date").into(),
            State::Available(r) => tf!("发现新版本 v{}", "Version {} is available", r.version),
            State::Installed(v) => tf!(
                "已更新至 v{v}，重开应用生效。",
                "Updated to v{v}. Reopen the app to use it."
            ),
            State::Failed(err) => err.message().into(),
        }
    }
}
impl Window {
    pub(super) fn preferences(&mut self, ui: &mut Ui, m: &Material) {
        let s = m.scheme;
        ui.column()
            .w_fill()
            .px(18)
            .py(14)
            .rounded(22)
            .gap(10)
            .bg(s.surface_container_lowest)
            .children(|ui| {
                ui.row().w_fill().gap(12).items_center().children(|ui| {
                    badge(ui, I::Globe, s.primary);
                    title(ui, tr("界面语言", "Language"), 16, s.on_surface);
                    ui.spacer();
                    let mut lang = self.c.language;
                    if m.button_group(
                        ui,
                        &mut lang,
                        &[
                            (Language::System, tr("系统语言", "Use system")),
                            (Language::Zh, "简体中文"),
                            (Language::En, "English"),
                        ],
                    )
                    .changed()
                    {
                        self.c.language = lang;
                        self.message.clear();
                        self.appearance_changed(ui);
                    }
                });
            });
        ui.column().w_fill().px(18).py(14).rounded(22).gap(8).bg(s.surface_container_lowest).children(|ui|{
            let installing=matches!(self.updates.state,State::Available(_));
            let button=if installing{tr("安装更新","Install update")}else{tr("检查更新","Check now")};
            let locked=self.updates.pending.is_some();
            ui.row().w_fill().gap(12).items_center().children(|ui|{
                badge(ui,I::Download,s.primary);
                ui.column().w_fill().gap(3).children(|ui|{
                    title(ui,format!("RustSpace  v{}   ·   GitHub Releases",update::VERSION),15,s.on_surface);
                    label(ui,self.updates.text(),13,if matches!(self.updates.state,State::Failed(_)){s.error}else{s.on_surface_variant});
                });
                if ui.add(m.button(button).tonal().disabled(locked||matches!(self.updates.state,State::Installed(_)))).clicked() && self.live{
                    self.updates.begin(installing);ui.request_repaint()
                }
            });
            ui.row().w_fill().gap(16).items_center().disabled(locked||self.job.as_ref().is_some_and(|j|j.writing)).children(|ui|{
                ui.column().w_fill().gap(3).children(|ui|{
                    title(ui,tr("自动更新","Automatic updates"),15,s.on_surface);
                    label(ui,tr("开启时、启动时及每隔 24 小时检查并安装，重开应用生效。","Check and install when enabled, at launch and every 24 hours. Reopen to apply."),13,s.on_surface_variant);
                });
                if ui.add(m.switch(&mut self.c.auto_update,"")).aria_label(tr("自动更新","Automatic updates")).changed(){
                    self.updates.next=Duration::ZERO;
                    self.save();ui.request_repaint()
                }
            });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    #[test]
    fn policy_is_visible_without_scan_results_and_survives_switch() {
        let c = Config {
            language: Language::En,
            ..Default::default()
        };
        let mut h = Harness::with(
            Setup::new().size(1024, 704).motion(false),
            Window::new(c, Arc::default()),
        );
        h.settle();
        h.click(Role::Tab, "Cleanup policy");
        h.settle();
        assert!(h.find(Role::Label, "Presets").is_some());
        assert!(h.find(Role::Label, "Active · Balanced").is_some());
        h.click(Role::Button, "Gentle");
        h.settle();
        assert_eq!(h.app.c.days, [14, 30, 60]);
        h.app.c.auto = true;
        h.click(Role::Button, "Aggressive");
        h.settle();
        assert_eq!(h.app.c.days, [3, 7, 14]);
        assert!(!h.app.c.auto);
        h.click(Role::Button, "Increase Incremental");
        h.settle();
        assert!(h.find(Role::Label, "Active · Custom").is_some());
        h.click(Role::Tab, "Settings");
        h.settle();
        h.click(Role::RadioButton, "简体中文");
        h.settle();
        assert_eq!(h.app.c.language, Language::Zh);
        h.click(Role::Switch, "自动更新");
        h.settle();
        assert!(h.app.c.auto_update);
        h.click(Role::Tab, "清理策略");
        h.settle();
        assert!(h.find(Role::Label, "当前 · 自定义").is_some());
        h.click(Role::Button, "均衡 · 推荐");
        h.settle();
        assert_eq!(h.app.c.days, [7, 15, 30]);
        h.click(Role::Tab, "设置");
        h.settle();
        h.click(Role::RadioButton, "English");
        h.settle();
        assert!(h.find(Role::Button, "Check now").is_some());
        assert!(h.app.updates.pending.is_none());
    }
}
