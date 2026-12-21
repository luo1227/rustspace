use super::*;

impl Window {
    pub(super) fn resources(&mut self, ui: &mut Ui, m: &Material, tools: bool) {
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
}
