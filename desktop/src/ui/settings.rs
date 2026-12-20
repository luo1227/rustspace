//! Persist the choice of system color, not the result of sampling it.
use super::*;
use cpui_material::{ColorScheme, ColorSource, ColorVariant, ThemePreset};
fn names() -> [&'static str; 16] {
    [
        tr("默认蓝", "Default blue"),
        tr("默认灰", "Default grey"),
        tr("蓝色", "Blue"),
        tr("冷灰", "Cool grey"),
        tr("灰色", "Grey"),
        tr("水绿", "Aqua"),
        tr("绿色", "Green"),
        tr("翠绿", "Viridian"),
        tr("柠檬黄", "Citron"),
        tr("橙色", "Orange"),
        tr("杏色", "Apricot"),
        tr("玫瑰红", "Rose"),
        tr("粉色", "Pink"),
        tr("紫红", "Fuchsia"),
        tr("紫罗兰", "Violet"),
        tr("自定义颜色", "Custom color"),
    ]
}
fn modes() -> [&'static str; 3] {
    [
        tr("浅色", "Light"),
        tr("深色", "Dark"),
        tr("跟随系统", "System"),
    ]
}

fn rgb(c: Color) -> u32 {
    [c.r, c.g, c.b].into_iter().fold(0, |code, f| {
        (code << 8) | ((f.clamp(0., 1.) * 255.).round() as u32)
    })
}
#[cfg(target_os = "macos")]
fn native_accent() -> Option<Color> {
    use objc2_app_kit::{NSColor, NSColorSpace};
    let c = NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    Some(Color {
        r: c.redComponent() as f32,
        g: c.greenComponent() as f32,
        b: c.blueComponent() as f32,
        a: 1.,
    })
}
#[cfg(windows)]
fn native_accent() -> Option<Color> {
    let mut argb = 0;
    let mut opaque = 0;
    // SAFETY: the two independent out pointers point to initialized DWORD and BOOL values.
    let ok = unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmGetColorizationColor(&mut argb, &mut opaque)
    };
    (ok == 0).then(|| Color::hex(argb & 0xffffff))
}
#[cfg(not(any(windows, target_os = "macos")))]
fn desktop_accent() -> Option<Color> {
    if std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase()
        .contains("kde")
    {
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| home().join(".config"));
        let s = std::fs::read_to_string(dir.join("kdeglobals")).ok()?;
        let mut values = s
            .lines()
            .find_map(|line| line.strip_prefix("AccentColor="))?
            .split(',')
            .map(|s| s.trim().parse::<u8>().ok().map(u32::from));
        return Some(Color::hex(
            (values.next()?? << 16) | (values.next()?? << 8) | values.next()??,
        ));
    }
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "accent-color"])
        .output()
        .ok()?;
    Some(Color::hex(
        match String::from_utf8_lossy(&out.stdout)
            .trim()
            .trim_matches('\'')
        {
            "blue" => 0x3584e4,
            "teal" => 0x2190a4,
            "green" => 0x3a944a,
            "yellow" => 0xc88800,
            "orange" => 0xed5b00,
            "red" => 0xe62d42,
            "pink" => 0xd56199,
            "purple" => 0x9141ac,
            "slate" => 0x6f8396,
            _ => return None,
        },
    ))
}

#[derive(Default)]
pub(super) struct Accent {
    pub color: Option<Color>,
    next: Duration,
    #[cfg(not(any(windows, target_os = "macos")))]
    task: Option<mpsc::Receiver<Option<Color>>>,
}
impl Accent {
    pub fn poll(&mut self, ui: &mut Ui) {
        let t = ui.elapsed();
        let interval = if cfg!(any(windows, target_os = "macos")) {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(15)
        };
        if t >= self.next {
            self.next = t + interval;
            #[cfg(any(windows, target_os = "macos"))]
            {
                self.color = native_accent();
            }
            #[cfg(not(any(windows, target_os = "macos")))]
            if self.task.is_none() {
                let (tx, rx) = mpsc::channel();
                self.task = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(desktop_accent());
                });
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        if let Some(task) = &self.task {
            match task.try_recv() {
                Ok(c) => {
                    self.color = c;
                    self.task = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.request_repaint_after(Duration::from_millis(100))
                }
                Err(_) => self.task = None,
            }
        }
        ui.request_repaint_after(self.next.saturating_sub(t));
    }
}
pub(super) trait VisualTheme {
    fn mode(&self) -> Appearance;
    fn theme(&self, accent: Option<Color>) -> MaterialTheme;
}
impl VisualTheme for Config {
    fn mode(&self) -> Appearance {
        if self.visual.follow {
            Appearance::System
        } else if self.dark {
            Appearance::Dark
        } else {
            Appearance::Light
        }
    }
    fn theme(&self, accent: Option<Color>) -> MaterialTheme {
        let p = self.visual;
        let preset = p.preset.and_then(|i| ThemePreset::ALL.get(i).copied());
        let color = if p.accent { accent } else { None };
        let source = if let Some(c) = color {
            ColorSource::Custom(c, ColorVariant::TonalSpot)
        } else if let Some(p) = preset {
            ColorSource::Preset(p)
        } else {
            ColorSource::Custom(
                Color::hex(p.seed),
                if p.soft {
                    ColorVariant::Neutral
                } else {
                    ColorVariant::TonalSpot
                },
            )
        };
        MaterialTheme::new()
            .source(source)
            .expressive()
            .appearance(self.mode())
    }
}
fn panel(ui: &mut Ui, m: &Material, body: impl FnOnce(&mut Ui)) {
    ui.column()
        .w_fill()
        .px(20)
        .py(14)
        .gap(10)
        .rounded(22)
        .bg(m.scheme.surface_container_lowest)
        .children(body);
}

impl Window {
    pub(super) fn settings(&mut self, ui: &mut Ui, m: &Material, pair: &[ColorScheme; 2]) {
        let s = m.scheme;
        self.preferences(ui, m);
        let previous = (self.c.dark, self.c.visual);
        let mut mode = self.c.mode();
        let prefs = &mut self.c.visual;
        ui.column().w_fill().gap(12).children(|ui| {
            title(ui, tr("显示模式", "Appearance"), 17, s.on_surface);
            if m.appearance_picker(ui, &mut mode, pair, &modes()).changed() {
                prefs.follow = mode == Appearance::System;
                self.c.dark = mode == Appearance::Dark;
            }
        });
        panel(ui, m, |ui| {
            ui.row().w_fill().items_center().gap(10).children(|ui| {
                title(ui, tr("主题颜色", "Theme color"), 17, s.on_surface);
                dot(ui, s.primary);
                let name = if prefs.accent {
                    if self.accent.color.is_some() {
                        tr("系统强调色", "System accent")
                    } else {
                        tr("使用下方配色", "Saved palette")
                    }
                } else {
                    names()[prefs.preset.filter(|v| *v < 15).unwrap_or(15)]
                };
                label(ui, name, 13, s.primary);
                ui.spacer();
                ui.add(
                    m.switch(&mut prefs.accent, tr("跟随系统强调色", "Use system accent"))
                        .toggle_on_label(true),
                )
                .aria_label(tr("跟随系统强调色", "Use system accent"))
                .response();
            });
            let mut preset = prefs.preset.and_then(|i| ThemePreset::ALL.get(i).copied());
            let mut seed = Color::hex(prefs.seed);
            if widgets::ThemeColorPicker::new(m, &mut preset, &mut seed)
                .labels(&names())
                .show(ui)
            {
                prefs.accent = false;
                prefs.preset = ThemePreset::ALL.iter().position(|&v| Some(v) == preset);
                prefs.seed = rgb(seed);
            }
            if prefs.accent {
                label(
                    ui,
                    tr(
                        "选择其他颜色可退出系统强调色。系统未提供强调色时使用已保存配色。",
                        "Choose another swatch to override. Falls back to your saved color if no accent is available.",
                    ),
                    13,
                    s.on_surface_variant,
                );
            } else if preset.is_none() {
                ui.row().w_fill().gap(16).items_center().children(|ui| {
                    title(ui, format!("#{:06X}", prefs.seed), 14, s.on_surface);
                    ui.column().w_fill().children(|ui| {
                        m.button_group(
                            ui,
                            &mut prefs.soft,
                            &[(false, tr("标准", "Standard")), (true, tr("柔和", "Soft"))],
                        );
                    });
                });
            }
        });
        if previous != (self.c.dark, self.c.visual) {
            self.appearance_changed(ui)
        }
    }
    pub(super) fn appearance_changed(&mut self, ui: &mut Ui) {
        // Sliders can update many times per frame. Coalesce durable writes.
        self.save_after = Some(ui.elapsed() + Duration::from_millis(250));
        ui.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    fn app() -> Harness<Window> {
        let mut h = Harness::with(
            Setup::new().size(1024, 1100).motion(false),
            Window::new(
                Config {
                    language: Language::Zh,
                    ..Config::default()
                },
                Arc::default(),
            ),
        );
        h.settle();
        h.click(Role::Tab, "设置");
        h.settle();
        h
    }
    #[test]
    fn every_palette_and_system_appearance() {
        let mut h = app();
        h.click(Role::RadioButton, "浅色");
        h.settle();
        for (i, preset) in ThemePreset::ALL.iter().enumerate() {
            h.click(Role::RadioButton, names()[i]);
            h.settle();
            assert_eq!(h.app.c.visual.preset, Some(i));
            assert_eq!(h.ctx.theme().accent, preset.material(false).scheme.primary);
        }
        h.click(Role::RadioButton, "深色");
        h.settle();
        assert!(h.ctx.theme().is_dark());
        h.click(Role::RadioButton, "跟随系统");
        h.settle();
        assert_eq!(h.ctx.appearance(), Appearance::System);
        for dark in [false, true, false] {
            h.ctx.set_system_dark(dark);
            h.settle();
            assert_eq!(h.ctx.theme().is_dark(), dark)
        }
        h.click(Role::Switch, "跟随系统强调色");
        h.frame();
        assert!(h.app.c.visual.accent);
        h.click(Role::RadioButton, "橙色");
        h.settle();
        assert!(!h.app.c.visual.accent);
        assert_eq!(h.app.c.visual.preset, Some(9));
    }
    #[test]
    fn settings_and_legacy_roundtrip() {
        let c: Config = serde_json::from_str(r#"{"dark":true}"#).unwrap();
        assert_eq!(c.mode(), Appearance::Dark);
        assert_eq!(c.visual.preset, None);
        let mut c = Config::default();
        c.visual.accent = true;
        assert_ne!(c.theme(Some(Color::hex(0x2857dd))), c.theme(None));
        c.visual.seed = 0x1234ee;
        c.visual.soft = true;

        let out: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(out.visual, c.visual);
    }
    #[test]
    fn custom_color_and_style() {
        let mut h = app();
        h.click(Role::RadioButton, "自定义颜色");
        h.settle();
        h.click(Role::ComboBox, "自定义颜色");
        h.settle();
        let edit = h.all(Role::TextInput)[0].center();
        h.click_at(edit);
        h.shortcut(cpui::Shortcut::command('a'));
        h.type_text("#AF2244");
        h.key(cpui::Key::Escape);
        h.settle();
        assert_eq!(h.app.c.visual.seed, 0xaf2244);
        h.click(Role::RadioButton, "柔和");
        h.settle();
        assert!(h.app.c.visual.soft);
    }
    #[test]
    fn obsolete_render_preferences_are_ignored() {
        let c: Config = serde_json::from_str(
            r#"{"visual":{"density":"Low","reduced_motion":true,"seed":1048575}}"#,
        )
        .unwrap();
        let saved = serde_json::to_string(&c).unwrap();
        assert!(!saved.contains("density") && !saved.contains("reduced_motion"));
        assert_eq!(c.visual.seed, 1048575);
        let h = app();
        assert!(h.find(Role::Switch, "减少动效").is_none());
        assert!(h.find(Role::RadioButton, "低内存").is_none());
    }
}
