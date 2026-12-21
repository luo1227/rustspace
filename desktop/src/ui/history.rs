use super::*;

impl Window {
    pub(super) fn history(&self, ui: &mut Ui, m: &Material) {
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
