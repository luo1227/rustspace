//! File names and metadata are only collected while the user is inspecting a project.
use super::*;
use rustspace_core::files::{Advice, Catalog, Entry, walk_files};
use std::path::PathBuf;

enum Update {
    Rows(Vec<Entry>),
    Done(std::io::Result<usize>),
}
pub(super) struct Browser {
    root: PathBuf,
    progress: Arc<Progress>,
    rx: mpsc::Receiver<Update>,
    data: Catalog,
    loading: bool,
    failure: Option<String>,
    indexed: usize,
    filter: &'static str,
    query: String,
    key: Option<(&'static str, String)>,
    indices: Vec<usize>,
    bytes: u64,
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.progress.stopped.store(true, Relaxed);
    }
}

impl Browser {
    #[cfg(test)]
    pub(super) fn ready(&self) -> bool {
        !self.loading && self.failure.is_none()
    }
    pub(super) fn new(root: &Path, c: &Config) -> Self {
        let (tx, rx) = mpsc::sync_channel(12);
        let progress = Arc::new(Progress::default());
        let (dir, config, stop) = (root.to_owned(), c.clone(), progress.clone());
        std::thread::spawn(move || {
            config.language.activate();
            let mut batch = Vec::new();
            let mut tick = std::time::Instant::now();
            let mut first = true;
            let result = walk_files(&config, &dir, &stop, |row| {
                batch.push(row);
                if first || batch.len() >= 512 || tick.elapsed() >= Duration::from_millis(40) {
                    tx.send(Update::Rows(std::mem::take(&mut batch)))
                        .map_err(|_| std::io::Error::other("Browser closed"))?;
                    first = false;
                    tick = std::time::Instant::now();
                }
                Ok(())
            });
            if !batch.is_empty() {
                let _ = tx.send(Update::Rows(batch));
            }
            let _ = tx.send(Update::Done(result));
        });
        Self {
            root: root.to_owned(),
            progress,
            rx,
            data: Catalog::default(),
            loading: true,
            failure: None,
            indexed: 0,
            filter: "all",
            query: String::new(),
            key: None,
            indices: Vec::new(),
            bytes: 0,
        }
    }
    pub(super) fn refresh(&mut self, c: &Config) {
        let mut new = Self::new(&self.root, c);
        new.filter = self.filter;
        new.query = std::mem::take(&mut self.query);
        *self = new;
    }

    fn show(&mut self, ui: &mut Ui, m: &Material, busy: bool) -> Option<Task> {
        let s = m.scheme;
        if self.loading {
            for _ in 0..16 {
                match self.rx.try_recv() {
                    Ok(Update::Rows(mut rows)) => self.data.entries.append(&mut rows),
                    Ok(Update::Done(result)) => {
                        self.loading = false;
                        match result {
                            Ok(errors) => {
                                self.data.errors = errors;
                                self.data.sort();
                                self.key = None
                            }
                            Err(e) => self.failure = Some(e.to_string()),
                        }
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        self.loading = false;
                        self.failure = Some(tr("读取中断", "Read interrupted").into());
                        break;
                    }
                }
            }
        }
        if self.loading {
            ui.request_repaint_after(Duration::from_millis(20));
        }
        if let Some(e) = &self.failure {
            label(ui, e, 14, s.error);
            return None;
        }
        let data = &self.data;
        let busy = busy || self.loading;
        ui.add(m.search_bar(&mut self.query).placeholder(tr(
            "搜索文件名或相对路径",
            "Search file name or relative path",
        )));
        ui.row().w_fill().items_center().gap(6).children(|ui| {
            for (key, name) in [
                ("all", tr("全部", "All")),
                ("target", "target"),
                ("image", tr("图片", "Images")),
                ("video", tr("视频", "Videos")),
                ("audio", tr("音频", "Audio")),
                ("other", tr("归档与输出", "Other")),
            ] {
                if ui.add(m.chip(name).selected(self.filter == key)).clicked() {
                    self.filter = key;
                    ui.request_repaint()
                }
            }
        });
        if self
            .key
            .as_ref()
            .is_none_or(|(f, q)| *f != self.filter || *q != self.query)
        {
            self.indexed = 0;
            self.key = Some((self.filter, self.query.clone()));
            self.indices.clear();
            self.bytes = 0;
        }
        if self.indexed < data.entries.len() {
            let query = self.query.trim().to_lowercase();
            for (i, row) in data.entries.iter().enumerate().skip(self.indexed) {
                if row.matches(self.filter, &query) {
                    self.indices.push(i);
                    self.bytes += row.bytes
                }
            }
            self.indexed = data.entries.len();
        }
        ui.row().w_fill().items_center().gap(12).children(|ui| {
            title(
                ui,
                tf!(
                    "{} 个文件 · {}",
                    "{} files · {}",
                    self.indices.len(),
                    size(self.bytes)
                ),
                15,
                s.primary,
            );
            if data.errors > 0 {
                label(
                    ui,
                    tf!("{} 项读取失败", "{} read errors", data.errors),
                    13,
                    s.error,
                )
            }
            ui.spacer();
            label(
                ui,
                if self.loading {
                    tr(
                        "正在读取 · 完成后按大小排序",
                        "Reading · sorts by size when complete",
                    )
                } else {
                    tr(
                        "按文件大小排序 · 不等于可回收空间",
                        "By size · logical bytes, not reclaimable space",
                    )
                },
                12,
                s.on_surface_variant,
            )
        });
        if self.indices.is_empty() {
            label(
                ui,
                if self.loading {
                    tr("正在查找文件…", "Looking for files…")
                } else {
                    tr("没有匹配的文件", "No matching files")
                },
                14,
                s.on_surface_variant,
            );
            return None;
        }
        let mut task = None;
        ui.column()
            .fill()
            .rounded(20)
            .bg(s.surface_container_lowest)
            .overflow_hidden()
            .children(|ui| {
                ui.key(&self.key, |ui| {
                    ui.list(self.indices.len())
                        .fill()
                        .row_height(86)
                        .show(|ui, k| {
                            let row = &data.entries[self.indices[k]];
                            let allowed = row.advice.removable();
                            ui.row()
                                .w_fill()
                                .h(86)
                                .px(16)
                                .items_center()
                                .gap(14)
                                .children(|ui| {
                                    ui.column()
                                        .w(54)
                                        .children(|ui| label(ui, row.kind.label(), 13, s.primary));
                                    ui.column().w_fill().gap(3).children(|ui| {
                                        let name = row.path.file_name().unwrap().to_string_lossy();
                                        ui.text(&name)
                                            .text_size(15)
                                            .font_semibold()
                                            .w_fill()
                                            .truncate()
                                            .text_color(s.on_surface)
                                            .tooltip(&name)
                                            .response();
                                        ui.text(row.path.display())
                                            .text_size(12)
                                            .w_fill()
                                            .truncate()
                                            .text_color(s.on_surface_variant)
                                            .tooltip(self.root.join(&row.path).display())
                                            .response();
                                        line(
                                            ui,
                                            row.advice.message(),
                                            12,
                                            if !allowed || row.advice == Advice::Rebuild {
                                                s.on_surface_variant
                                            } else {
                                                s.tertiary
                                            },
                                        );
                                    });
                                    ui.column().w(118).gap(3).children(|ui| {
                                        title(ui, size(row.bytes), 14, s.on_surface);
                                        line(
                                            ui,
                                            format!("{} B", row.bytes),
                                            12,
                                            s.on_surface_variant,
                                        )
                                    });
                                    if allowed {
                                        if ui
                                            .add(
                                                m.button(tr("删除…", "Delete…"))
                                                    .tonal()
                                                    .disabled(busy),
                                            )
                                            .aria_label(tf!(
                                                "删除 {}",
                                                "Delete {}",
                                                row.path.display()
                                            ))
                                            .clicked()
                                        {
                                            task = Some(Task::File(self.root.clone(), row.clone()))
                                        }
                                    } else {
                                        ui.column().w(80).children(|ui| {
                                            label(
                                                ui,
                                                tr("只读", "Read only"),
                                                13,
                                                s.on_surface_variant,
                                            )
                                        });
                                    }
                                });
                        })
                });
            });
        task
    }
}
impl Window {
    pub(super) fn file_list(&mut self, ui: &mut Ui, m: &Material, i: usize) {
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        let mut back = false;
        ui.row().w_fill().gap(12).items_center().children(|ui| {
            back = icon(ui, m, I::ArrowLeft, tr("返回详情", "Back to details"));
            line(
                ui,
                tf!("{} · 文件明细", "{} · Files", self.r.projects[i].name()),
                20,
                m.scheme.on_surface,
            );
            if ui
                .add(
                    m.button(tr("刷新", "Refresh"))
                        .tonal()
                        .disabled(self.job.is_some()),
                )
                .clicked()
            {
                browser.refresh(&self.c)
            }
        });
        if back {
            self.browser = None;
            return;
        }
        if let Some(task) = browser.show(ui, m, self.job.is_some()) {
            self.confirm(task)
        }
    }
}
