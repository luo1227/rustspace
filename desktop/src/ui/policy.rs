use super::*;

impl Window {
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
    pub(super) fn policy(&mut self, ui: &mut Ui, m: &Material) {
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
}
