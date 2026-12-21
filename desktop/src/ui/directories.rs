use super::*;

impl Window {
    pub(super) fn directories(&mut self, ui: &mut Ui, m: &Material) {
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
}
