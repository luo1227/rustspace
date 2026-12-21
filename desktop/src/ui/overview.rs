use super::*;

impl Window {
    pub(super) fn overview(&mut self, ui: &mut Ui, m: &Material) {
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
                                if i > 0 && self.job.as_ref().is_some_and(|j| j.preview.is_some()) {
                                    label(ui, tr("统计中", "Pending"), 13, s.on_surface_variant);
                                } else {
                                    title(ui, size(totals[i]), 14, s.on_surface);
                                }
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
}
