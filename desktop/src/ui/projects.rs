use super::*;

impl Window {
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
    pub(super) fn projects(&mut self, ui: &mut Ui, m: &Material) {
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
    pub(super) fn detail(&mut self, ui: &mut Ui, m: &Material, i: usize) {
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
            if ui
                .add(
                    m.button(tr("文件明细", "Files"))
                        .disabled(self.job.as_ref().is_some_and(|job| job.writing)),
                )
                .clicked()
            {
                self.browser = Some(files::Browser::new(&p.root, &self.c));
            }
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
}
