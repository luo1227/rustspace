//! Deterministic input stream, 120 Hz virtual time. Includes layout and rasterization.
use super::*;
use std::time::Instant;
pub fn frames(scale: f32, buffers: usize, paced: bool) -> Result<(), cpui::Error> {
    let r = Report {
        projects: (0..4000)
            .map(|i| Project {
                root: format!("/workspace/team-{}/project-{i}", i / 100).into(),
                target: format!("/workspace/team-{}/project-{i}/target", i / 100).into(),
                parts: [128 << 20, (4000 - i) << 19, 71 << 20, 1000],
                updated: now() - DAY * 19,
                blocked: None,
            })
            .collect(),
        caches: vec![80 << 20; 5],
        ..Default::default()
    };
    let mut app = Window::new(Config::default(), Arc::new(r));
    app.c.visual.follow = false;
    let mut screen = cpui::Offscreen::new(1024., 704., scale)?.with_buffers(buffers);
    let mut ctx = cpui::Context::new(cpui::Theme::light());
    let mut clock = Instant::now();
    let interval = Duration::from_nanos(8_333_333);
    for scenario in [
        "hover",
        "scroll",
        "sorted-filter",
        "navigate",
        "appearance",
        "theme-grid",
    ] {
        app.page = if matches!(scenario, "scroll" | "sorted-filter") {
            1
        } else {
            0
        };
        if scenario == "theme-grid" {
            app.page = 7;
        }
        app.sort = if scenario == "sorted-filter" { 2 } else { 0 };
        app.query = if app.sort == 2 {
            "project".into()
        } else {
            String::new()
        };
        let mut timings = Vec::with_capacity(360);
        let mut changes = 0;
        let mut late = 0;
        if paced {
            clock = Instant::now().max(clock);
        }

        for tick in 0..420 {
            clock += interval;
            if paced {
                std::thread::sleep(clock.saturating_duration_since(Instant::now()));
            }
            ctx.input.time = Some(clock);
            match scenario {
                "hover" => ctx.input.pointer = Some((65., 115. + ((tick / 10) % 7) as f32 * 52.)),
                "scroll" | "sorted-filter" => {
                    ctx.input.pointer = Some((510., 385.));
                    ctx.input.scroll = 16.;
                }
                "navigate" => app.page = (tick / 12) % nav().len(),
                "theme-grid" => {
                    if tick % 24 == 0 {
                        app.c.visual.preset = Some((tick / 24) % 15);
                    }
                }
                _ => {
                    if tick % 30 == 0 {
                        app.c.dark = !app.c.dark;
                    }
                }
            }
            let start = Instant::now();
            let out = ctx.frame(&mut screen, &mut app);
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            if tick >= 60 {
                if paced && Instant::now() > clock + interval {
                    late += 1;
                }
                timings.push(elapsed);
                changes += usize::from(out.damaged > 0.);
            }
        }
        assert!(changes > 0, "{scenario} produced no visible changes");
        if paced {
            print!("missed={late} ");
        }
        timings.sort_by(f64::total_cmp);
        println!(
            "{scenario:14} scale={scale} buffers={buffers} frames={} changed={changes} median={:.3} p95={:.3} p99={:.3} max={:.3} ms over8.33={}",
            timings.len(),
            timings[179],
            timings[341],
            timings[356],
            timings[359],
            timings.iter().filter(|&&v| v > 1000. / 120.).count()
        );
    }
    Ok(())
}

/// Measures native frame callbacks separately from the software rendering budget.
/// ui() can run multiple layout passes per tick. Only count distinct frame times.
#[derive(Default)]
pub(super) struct Refresh {
    last: Option<Duration>,
    samples: Vec<f64>,
    done: bool,
    pub duration: u64,
}
impl Refresh {
    pub fn new(duration: u64) -> Self {
        Self {
            duration,
            ..Self::default()
        }
    }
    pub fn tick(&mut self, ui: &mut Ui) -> usize {
        let t = ui.elapsed();
        if self.last != Some(t) {
            if let Some(last) = self.last
                && last >= Duration::from_secs(1)
                && !self.done
            {
                self.samples.push((t - last).as_secs_f64() * 1000.);
            }
            self.last = Some(t);
        }
        if t >= Duration::from_secs(self.duration) && !self.done && !self.samples.is_empty() {
            self.done = true;
            self.samples.sort_by(f64::total_cmp);
            let n = self.samples.len();
            let median = self.samples[n / 2];
            println!(
                "native frames={n} rate={:.2}/s median={median:.3}ms p95={:.3}ms p99={:.3}ms long_intervals={}",
                1000. * n as f64 / self.samples.iter().sum::<f64>(),
                self.samples[n * 95 / 100],
                self.samples[n * 99 / 100],
                self.samples.iter().filter(|&&v| v > median * 1.5).count()
            );
        }
        if self.done {
            ui.quit()
        } else {
            ui.request_repaint()
        }
        ((t.as_millis() / 500) as usize) % nav().len()
    }
}
