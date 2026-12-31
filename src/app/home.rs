use super::*;
use diskglint_engine::Phase;

// A small side profile with a status light, kept sharp at desktop scales.
fn drive(ui: &Ui, center: Pos2, p: Colors, full: bool) {
    let b = Rect::from_center_size(center, vec2(32., 19.));
    let face = slot(b.left(), b.top() + 7., b.width(), 12.);
    let metal = if p.dark { rgb(0x8e969f) } else { rgb(0xc5cbd0) };
    let front = if p.dark { rgb(0x555e68) } else { rgb(0x717d88) };
    ui.painter().add(Shape::convex_polygon(
        vec![
            b.left_top() + vec2(4., 0.),
            b.right_top() - vec2(4., 0.),
            face.right_top() + vec2(0., 3.),
            face.left_top() + vec2(0., 3.),
        ],
        metal,
        Stroke::NONE,
    ));
    ui.painter().rect_filled(face, 2.5, front);
    hline(
        ui,
        face.left() + 4.,
        face.right() - 11.,
        face.center().y,
        blend(front, Color32::BLACK, 0.48),
    );
    ui.painter().circle_filled(
        pos2(face.right() - 6., face.center().y),
        1.65,
        if full { rgb(0xffcb69) } else { rgb(0x91f2cd) },
    );
}

impl App {
    fn mark(&self, ui: &Ui, rect: Rect) {
        ui.painter().image(
            self.logo.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }

    pub(super) fn home(&mut self, ui: &mut Ui, r: Rect) {
        let p = Colors::of(ui);
        let volumes = self.volumes.as_deref().unwrap_or_default();
        let width = (r.width() - 68.).min(848.);
        let left = r.center().x - width / 2.;
        let right = left + width;
        let row_h = if self.prefs.compact { 50. } else { 60. };
        let visible_rows = ((r.height() - 176.) / row_h).floor().max(1.) as usize;
        let list_h = volumes.len().clamp(1, visible_rows) as f32 * row_h;
        let top = r.top() + ((r.height() - list_h - 138.) * 0.37).max(20.);
        self.mark(ui, slot(left, top, 38., 38.));
        label(
            ui,
            slot(left + 50., top, width - 222., 38.),
            "Diskglint",
            bold(22.),
            p.ink,
            Align::Min,
        );
        let pick = button(
            ui,
            slot(right - 146., top + 2., 146., 34.),
            "browse",
            icon::FOLDER_OPEN,
            "Choose folder…",
            "Open folder picker",
            Kind::Primary,
        )
        .clicked();

        let head = slot(left, top + 60., width, 30.);
        ui.painter().rect_filled(head, 0., p.base);
        hline(ui, left, right, head.top(), p.line);
        hline(ui, left, right, head.bottom(), p.line);

        let usage_x = left + width * 0.36;
        let total_x = right - 208.;
        let free_x = right - 114.;
        let percent_x = total_x - 94.;
        for (column, stop, text, align) in [
            (
                left + 13.,
                usage_x,
                if cfg!(windows) { "Drive" } else { "Volume" },
                Align::Min,
            ),
            (usage_x, percent_x, "Used", Align::Min),
            (percent_x, total_x, "Capacity", Align::Max),
            (total_x, free_x, "Free", Align::Max),
        ] {
            label(
                ui,
                slot(column, head.top(), stop - column, head.height()),
                text,
                bold(12.),
                p.dim,
                align,
            );
        }
        let bounds = slot(left, head.bottom(), width, list_h);
        let mut list = child(ui, "volumes", bounds);
        list.spacing_mut().item_spacing = Vec2::ZERO;
        if volumes.is_empty() {
            let text = if self.volumes.is_some() {
                "No drives found. Choose a folder or refresh the list."
            } else {
                "Looking for drives…"
            };
            label(&list, bounds, text, regular(13.5), p.dim, Align::Center);
        }
        let mut open = None;
        ScrollArea::vertical()
            .id_salt("volumes")
            .auto_shrink([false, false])
            .show(&mut list, |ui| {
                for (i, vol) in volumes.iter().enumerate() {
                    let (area, row) =
                        ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                    if !ui.is_rect_visible(area) {
                        continue;
                    }
                    let mid = area.center().y;
                    let path = display_name(&vol.path.display().to_string());
                    let name = display_name(&vol.label);
                    let title = if name.is_empty() {
                        path.clone()
                    } else if cfg!(windows) {
                        format!("{} ({})", name, path.trim_end_matches('\\'))
                    } else {
                        name
                    };
                    let format = if cfg!(windows) {
                        display_name(&vol.format)
                    } else {
                        format!("{}   {}", display_name(&vol.format), path)
                    };
                    let total = self.prefs.bytes(vol.total);
                    let free = self.prefs.bytes(vol.free);
                    let usage = (1. - vol.free as f64 / vol.total.max(1) as f64).clamp(0., 1.);
                    let full = usage >= 0.92;
                    let hot = row.hovered() || row.has_focus();
                    row.widget_info(|| {
                        WidgetInfo::labeled(
                            Role::Button,
                            true,
                            format!("Scan {title}, {free} free of {total}, {format}"),
                        )
                    });
                    if hot {
                        ui.painter().rect_filled(area, 0., p.hover);
                    }
                    if i > 0 {
                        hline(ui, area.left(), area.right(), area.top(), p.line);
                    }
                    drive(ui, pos2(left + 29., mid), p, full);
                    let col = |x: f32, end: f32| slot(x, area.top(), end - x, row_h);
                    let name_w = usage_x - left - 71.;
                    label(
                        ui,
                        slot(left + 58., mid - 20., name_w, 21.),
                        &title,
                        bold(14.),
                        p.ink,
                        Align::Min,
                    );
                    label(
                        ui,
                        slot(left + 58., mid + 1., name_w, 19.),
                        format,
                        regular(12.),
                        p.dim,
                        Align::Min,
                    );
                    let bar = slot(usage_x, mid - 3., percent_x - usage_x - 59., 6.);
                    ui.painter().rect_filled(bar, 1.5, p.line);
                    if usage > 0. {
                        ui.painter().rect_filled(
                            slot(
                                bar.left(),
                                bar.top(),
                                bar.width() * usage as f32,
                                bar.height(),
                            ),
                            1.5,
                            if full {
                                p.warn
                            } else if p.dark {
                                rgb(0x83b8e1)
                            } else {
                                rgb(0x487ea6)
                            },
                        );
                    }
                    label(
                        ui,
                        col(bar.right(), percent_x),
                        percent(usage),
                        regular(12.5),
                        p.dim,
                        Align::Max,
                    );
                    label(
                        ui,
                        col(percent_x, total_x),
                        total,
                        regular(13.),
                        p.ink,
                        Align::Max,
                    );
                    label(
                        ui,
                        col(total_x, free_x),
                        free,
                        regular(13.),
                        if full { p.warn } else { p.ink },
                        Align::Max,
                    );
                    label(
                        ui,
                        col(right - 89., right - 43.),
                        "Scan",
                        bold(13.),
                        p.accent,
                        Align::Center,
                    );
                    glyph(ui, pos2(right - 31., mid), icon::ARROW_RIGHT, 16., p.accent);
                    focus(ui, &row);
                    if row
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("Scan {path}"))
                        .clicked()
                    {
                        open = Some(vol.path.clone());
                    }
                }
            });
        if pick {
            self.pick();
        } else if let Some(path) = open {
            self.start(Target::Open(path));
        }
        hline(ui, left, right, bounds.bottom(), p.edge);
        let footer = bounds.bottom() + 10.;
        label(
            ui,
            slot(left, footer, width - 248., 31.),
            "Drop a folder here to scan it.",
            regular(12.5),
            p.dim,
            Align::Min,
        );
        if button(
            ui,
            slot(right - 183., footer, 93., 31.),
            "refresh",
            icon::ARROW_CLOCKWISE,
            "Refresh",
            "Refresh volume list",
            Kind::Plain,
        )
        .clicked()
        {
            self.refresh(ROOT);
        }
        vline(ui, right - 84., footer + 7., footer + 24., p.edge);
        if button(
            ui,
            slot(right - 76., footer, 34., 31.),
            "help",
            icon::QUESTION,
            "",
            "Keyboard shortcuts and help",
            Kind::Plain,
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Help);
        }
        if button(
            ui,
            slot(right - 35., footer, 34., 31.),
            "prefs",
            icon::GEAR_SIX,
            "",
            "Preferences",
            Kind::Plain,
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Preferences(self.prefs.clone(), None));
        }
    }

    pub(super) fn scanning(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(job) = &self.running else { return };
        let p = Colors::of(ui);
        ui.ctx().request_repaint_after(Duration::from_millis(45));
        let g = &job.progress;
        let seconds = job.started.elapsed().as_secs_f32();
        let card = Rect::from_center_size(rect.center(), vec2(544., 252.));
        let (x, y) = (card.left() + 26., card.top() + 24.);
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
        self.mark(ui, slot(x, y, 39., 39.));
        label(
            ui,
            slot(x + 52., y - 3., 437., 25.),
            &job.title,
            bold(17.),
            p.ink,
            Align::Min,
        );
        let phase = match g.phase() {
            Phase::Reading => "Reading folders",
            Phase::Merging => "Updating folders",
            Phase::Accounting => "Building the space map",
        };
        let phase = if g.cancelled() {
            "Cancelling…"
        } else {
            phase
        };
        label(
            ui,
            slot(x + 52., y + 21., 437., 21.),
            format!("{phase}   ·   {seconds:.1} s"),
            regular(12.5),
            p.dim,
            Align::Min,
        );
        let bar = slot(x, y + 62., 492., 5.);
        ui.painter().rect_filled(bar, 3., p.line);
        let t = if self.prefs.reduced_motion {
            0.
        } else {
            (1. - (seconds * 2.8).cos()) * 0.5
        };
        ui.painter().rect_filled(
            slot(x + t * 370., bar.top(), 122., bar.height()),
            3.,
            p.action,
        );
        for (i, (title, text)) in [
            ("Files", number(g.files())),
            ("Folders", number(g.folders())),
            ("Logical size", self.prefs.bytes(g.bytes())),
        ]
        .into_iter()
        .enumerate()
        {
            let x = x + 171. * i as f32;
            label(
                ui,
                slot(x, y + 89., 140., 25.),
                text,
                bold(19.),
                p.ink,
                Align::Min,
            );
            label(
                ui,
                slot(x, y + 114., 140., 21.),
                title,
                regular(12.5),
                p.dim,
                Align::Min,
            );
        }
        let location = g
            .location()
            .map(|path| UserPath(&path).to_string())
            .unwrap_or_default();
        let status = slot(x, y + 166., if job.recycle { 492. } else { 378. }, 36.);
        label(ui, status, &location, regular(12.), p.dim, Align::Min);
        ui.interact(status, ui.scope_id().with("scanning path"), Sense::hover())
            .on_hover_text(location);
        if !job.recycle
            && !g.cancelled()
            && (button(
                ui,
                slot(x + 393., y + 167., 99., 34.),
                "cancel",
                icon::X,
                "Cancel",
                "Cancel scan (Esc)",
                Kind::Outline,
            )
            .clicked()
                || ui.input(|i| i.key_pressed(Key::Escape)))
        {
            g.cancel();
            self.running = None;
            self.toast("Scan cancelled");
            ui.ctx().request_repaint();
        }
    }
}
