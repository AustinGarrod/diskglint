//! Feedback for the foreground scan. Only the clock and recent throughput
//! use elapsed time. Bar widths always come from completed work.
use super::*;
use diskglint_engine::{ActiveFolder, Phase, Stage};

#[derive(Default)]
pub(super) struct Activity {
    last: Stage,
    units: u64,
    changed: Duration,
    sampled: Duration,
    baseline: u64,
    rate: Option<u64>,
}

impl Activity {
    fn observe(&mut self, now: Duration, stage: Stage, entries: u64) {
        let units = if stage.phase == Phase::Reading {
            entries
        } else {
            stage.completed
        };
        if stage.phase != self.last.phase || units < self.units {
            self.sampled = now;
            self.baseline = units;
            self.rate = None;
        }
        if self.last != stage || self.units != units {
            self.changed = now;
            self.last = stage;
            self.units = units;
        }
        let window = now.saturating_sub(self.sampled);
        if window >= Duration::from_millis(500) {
            self.rate =
                Some(((units - self.baseline) as f64 / window.as_secs_f64()).round() as u64);
            self.baseline = units;
            self.sampled = now;
        }
    }

    fn status(&self, now: Duration, folder: Option<&ActiveFolder>) -> (String, bool) {
        let quiet = now.saturating_sub(self.changed);
        if quiet >= Duration::from_secs(2) {
            let elapsed = elapsed_time(quiet);
            let text = match folder {
                Some(active) if active.readers == 1 => {
                    format!("1 folder read pending   ·   No change for {elapsed}")
                }
                Some(active) => format!(
                    "{} folder reads pending   ·   No change for {elapsed}",
                    active.readers
                ),
                None => format!("No new progress for {elapsed}"),
            };
            return (text, true);
        }
        let mut parts = Vec::new();
        if let Some(folder) = folder {
            if folder.elapsed >= Duration::from_secs(1) {
                parts.push(format!(
                    "In this folder for {}",
                    elapsed_time(folder.elapsed)
                ));
            } else if folder.readers == 1 {
                parts.push("1 folder active".to_owned());
            } else {
                parts.push(format!("{} folders active", folder.readers));
            }
        }
        if let Some(rate) = self.rate.filter(|r| *r > 0) {
            parts.push(format!("{} items/s", number(rate)));
        }
        (parts.join("   ·   "), false)
    }
}

fn phase_label(phase: Phase) -> &'static str {
    match phase {
        Phase::Reading => "Reading folders",
        Phase::Merging => "Updating folders",
        Phase::HardLinks => "Checking hard links",
        Phase::Accounting => "Adding up sizes",
        Phase::Verifying => "Verifying contents",
        Phase::Deleting => "Deleting permanently",
        Phase::Sorting => "Sorting folders",
        Phase::Indexing => "Building the map",
        Phase::Listing => "Preparing the list",
    }
}

fn counts(stage: Stage) -> String {
    let unit = if stage.phase == Phase::Reading {
        "known folder"
    } else {
        "item"
    };
    format!(
        "{} of {}   ·   {}%",
        number(stage.completed),
        count_label(stage.total, unit),
        stage.percent()
    )
}

// Preserve the changing end of long paths. Bound the shaping cost even for
// very deep paths, and prefer starting at a whole folder when one fits.
fn tail(ui: &Ui, value: &str, width: f32, font: FontId) -> String {
    let start = value.char_indices().rev().nth(255).map_or(0, |(i, _)| i);
    let text = &value[start..];
    let layout = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.into(), font.clone(), Color32::WHITE)
    };
    let line = layout(text);
    if start == 0 && line.size().x <= width {
        return text.to_owned();
    }
    let available = width - layout("…").size().x - 2.;
    let cutoff = line.size().x - available;
    let skip = line.rows[0]
        .glyphs
        .partition_point(|glyph| glyph.pos.x < cutoff);
    let suffix = text
        .char_indices()
        .nth(skip)
        .map_or("", |(i, _)| &text[i..]);
    let boundary = suffix
        .find(std::path::MAIN_SEPARATOR)
        .filter(|&i| i <= suffix.len() / 2)
        .unwrap_or(0);
    format!("…{}", &suffix[boundary..])
}

struct ScanView {
    stage: Stage,
    elapsed: Duration,
    files: u64,
    folders: u64,
    bytes: u64,
    path: Option<String>,
    status: String,
    quiet: bool,
}

impl Running {
    fn sample(&mut self) -> ScanView {
        let g = &self.progress;
        let elapsed = self.started.elapsed();
        let stage = g.stage();
        let files = g.files();
        let folders = g.folders();
        self.activity
            .observe(elapsed, stage, files + folders + g.skipped());
        let active = if stage.phase == Phase::Reading {
            g.active_folder()
        } else {
            None
        };
        let (status, quiet) = self.activity.status(elapsed, active.as_ref());
        ScanView {
            stage,
            elapsed,
            files,
            folders,
            bytes: g.bytes(),
            path: active.map(|a| display_name(&UserPath(&a.path).to_string())),
            status,
            quiet,
        }
    }
}

impl App {
    pub(super) fn scanning(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(job) = &mut self.running else { return };
        let view = job.sample();
        ui.ctx().request_repaint_after(Duration::from_millis(60));
        self.draw_scan(ui, rect, &view);
    }

    fn draw_scan(&mut self, ui: &mut Ui, rect: Rect, view: &ScanView) {
        let job = self.running.as_ref().unwrap();
        let p = Colors::of(ui);
        let card = Rect::from_center_size(rect.center(), vec2(578., 274.));
        let (x, y) = (card.left() + 26., card.top() + 24.);
        let width = card.width() - 52.;
        if self.data.is_some() {
            ui.painter()
                .rect_filled(rect, 0., Color32::from_black_alpha(115));
            ui.painter().rect(
                card,
                10.,
                p.paper,
                Stroke::new(1., p.edge),
                StrokeKind::Inside,
            );
        } else {
            ui.painter().rect_filled(rect, 0., p.paper);
        }
        self.mark(ui, slot(x, y, 37., 37.));
        let title = display_name(&job.title);
        let heading = slot(x + 50., y + 4., width - 166., 28.);
        let shown = if let Some((verb, target)) = title.split_once(' ') {
            let prefix = format!("{verb} ");
            let available = heading.width()
                - ui.painter()
                    .layout_no_wrap(prefix.clone(), bold(17.), p.ink)
                    .size()
                    .x;
            prefix + &tail(ui, target, available, bold(17.))
        } else {
            title.clone()
        };
        label(ui, heading, shown, bold(17.), p.ink, Align::Min);
        let elapsed = elapsed_time(view.elapsed);
        let heading_response =
            ui.interact(heading, ui.scope_id().with("scan title"), Sense::hover());
        heading_response.widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, format!("{title}, elapsed {elapsed}"))
        });
        heading_response.on_hover_text(title);
        label(
            ui,
            slot(x + width - 114., y + 4., 114., 28.),
            elapsed,
            regular(14.),
            p.dim,
            Align::Max,
        );

        let stage = view.stage;
        let phase = if job.progress.cancelled() {
            "Cancelling…"
        } else {
            phase_label(stage.phase)
        };
        let details = counts(stage);
        label(
            ui,
            slot(x, y + 54., 158., 22.),
            phase,
            regular(13.),
            p.ink,
            Align::Min,
        );
        label(
            ui,
            slot(x + 160., y + 54., width - 160., 22.),
            &details,
            regular(13.),
            p.dim,
            Align::Max,
        );
        let bar = slot(x, y + 83., width, 6.);
        let fraction = stage.fraction();
        ui.painter().rect_filled(bar, 3., p.line);
        if fraction > 0. {
            ui.painter().rect_filled(
                slot(x, bar.top(), width * fraction as f32, bar.height()),
                3.,
                p.action,
            );
        }
        let bar_response = ui.interact(
            slot(x, y + 51., width, 42.),
            ui.scope_id().with("scan progress"),
            Sense::hover(),
        );
        bar_response.widget_info(|| {
            let mut info =
                WidgetInfo::labeled(Role::ProgressIndicator, true, format!("{phase}, {details}"));
            info.value = Some(stage.percent() as f64);
            info
        });
        if stage.phase == Phase::Reading {
            bar_response.on_hover_text("Folders checked so far, including the scan root. The total grows as more folders are found.");
        }

        for (i, (title, text)) in [
            ("Files", number(view.files)),
            ("Folders", number(view.folders)),
            ("Logical size", self.prefs.bytes(view.bytes)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = x + 182. * i as f32;
            ui.interact(
                slot(x, y + 109., 162., 47.),
                ui.scope_id().with(("scan counter", title)),
                Sense::hover(),
            )
            .widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{title} {text}")));
            label(
                ui,
                slot(x, y + 109., 162., 26.),
                text,
                bold(19.),
                p.ink,
                Align::Min,
            );
            label(
                ui,
                slot(x, y + 135., 162., 21.),
                title,
                regular(12.5),
                p.dim,
                Align::Min,
            );
        }
        hline(ui, x, x + width, y + 173., p.line);
        let status_w = if job.removing { width } else { width - 114. };
        let status = slot(x, y + 185., status_w, 42.);
        if let Some(location) = &view.path {
            label(
                ui,
                slot(x, y + 185., status_w, 21.),
                tail(ui, location, status_w, regular(13.)),
                regular(13.),
                p.ink,
                Align::Min,
            );
        }
        let line = if view.path.is_some() {
            slot(x, y + 206., status_w, 21.)
        } else {
            status
        };
        label(
            ui,
            line,
            &view.status,
            regular(12.5),
            if view.quiet { p.warn } else { p.dim },
            Align::Min,
        );
        let info = ui.interact(status, ui.scope_id().with("scan activity"), Sense::hover());
        let path = view.path.as_deref().unwrap_or_default();
        info.widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, format!("{path} {}", view.status))
        });
        if !path.is_empty() {
            info.on_hover_text(path);
        }
        if !job.removing
            && !job.progress.cancelled()
            && (button(
                ui,
                slot(x + width - 99., y + 190., 99., 34.),
                "cancel",
                icon::X,
                "Cancel",
                "Cancel scan (Esc)",
                Kind::Outline,
            )
            .clicked()
                || ui.input(|i| i.key_pressed(Key::Escape)))
        {
            job.progress.cancel();
            self.running = None;
            self.toast("Scan cancelled");
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    #[test]
    fn elapsed_time_cannot_advance_the_bar_and_activity_recovers() {
        let mut activity = Activity::default();
        let mut stage = Stage {
            phase: Phase::Reading,
            completed: 25,
            total: 100,
        };
        let seconds = Duration::from_secs;
        activity.observe(seconds(1), stage, 3_000);
        assert_eq!(counts(stage), "25 of 100 known folders   ·   25%");
        assert_eq!(
            activity.status(seconds(1), None),
            ("3,000 items/s".into(), false)
        );
        activity.observe(seconds(64), stage, 3_000);
        assert_eq!(
            activity.status(seconds(64), None),
            ("No new progress for 1m 03s".into(), true)
        );
        assert_eq!(activity.last.fraction(), 0.25);
        let pending = ActiveFolder {
            path: "test".into(),
            elapsed: seconds(64),
            readers: 12,
        };
        assert_eq!(
            activity.status(seconds(64), Some(&pending)).0,
            "12 folder reads pending   ·   No change for 1m 03s"
        );
        // More entries in a single large folder still count as activity.
        activity.observe(seconds(65), stage, 3_128);
        assert!(!activity.status(seconds(65), None).1);
        stage.phase = Phase::Accounting;
        activity.observe(seconds(78), stage, 3_128);
        assert_eq!(activity.rate, None);
        assert!(!activity.status(seconds(78), None).1);
        stage.total = 1_000_000;
        stage.completed = 999_999;
        assert!(counts(stage).ends_with("99%"));
    }

    #[test]
    fn path_keeps_the_changing_end_and_full_short_names() {
        let mut h = Harness::builder().allow_missing_glyphs().build_ui(|ui| {
            assert_eq!(tail(ui, "Short", 112., regular(13.)), "Short");
            for leaf in ["one", "two", "é🌻三"] {
                let full = format!("{}{leaf}", "a-long-name/".repeat(200));
                let shown = tail(ui, &full, 156., regular(13.));
                assert!(shown.starts_with('…') && shown.ends_with(leaf), "{shown}");
                assert!(
                    ui.painter()
                        .layout_no_wrap(shown, regular(13.), Color32::WHITE)
                        .size()
                        .x
                        <= 156.
                );
            }
        });
        h.run_steps(2);
    }

    #[test]
    #[ignore = "renders example scan states using a local GPU"]
    fn render_progress() {
        struct Preview(App, ScanView);
        impl eframe::App for Preview {
            fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
                self.0.draw_scan(ui, ui.max_rect(), &self.1);
            }
        }
        let output = PathBuf::from(std::env::var_os("DISKGLINT_IMAGES").unwrap());
        std::fs::create_dir_all(&output).unwrap();
        for (theme, name, quiet) in [
            (Theme::Light, "scanning", false),
            (Theme::Dark, "waiting", true),
        ] {
            let (location, readers) = if cfg!(target_os = "macos") {
                ("/Volumes/Studio", 8)
            } else {
                (r"C:\", 12)
            };
            let mut h = Harness::builder()
                .with_theme(theme)
                .with_size(vec2(780., 500.))
                .wgpu()
                .with_render_cursor(false)
                .build_eframe(|cc| {
                    let mut app = App::new(cc, None);
                    app.prefs.reduced_motion = true;
                    app.running = Some(Running {
                        progress: Default::default(),
                        activity: Default::default(),
                        started: Instant::now(),
                        title: format!("Scanning {location}"),
                        removing: false,
                        refreshed: None,
                    });
                    let path = PathBuf::from(location)
                        .join("Media/Archive/Recordings from the spring session/Instrumentals/Strings/Cello/Take 04");
                    let view = ScanView {
                        stage: Stage { phase: Phase::Reading, completed: 182_517, total: 342_960 },
                        elapsed: Duration::from_secs(if quiet { 3_905 } else { 92 }),
                        files: 1_289_216, folders: 182_517, bytes: 121_384_021_219,
                        path: Some(path.display().to_string().replace('/', std::path::MAIN_SEPARATOR_STR)),
                        status: if quiet {
                            format!("{readers} folder reads pending   ·   No change for 8.9 s")
                        } else {
                            format!("{readers} folders active   ·   228,530 items/s")
                        },
                        quiet,
                    };
                    Preview(app, view)
                });
            h.run_steps(4);
            h.render()
                .unwrap()
                .save(output.join(format!("{name}.png")))
                .unwrap();
        }
    }
}
