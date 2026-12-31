use super::*;
use diskglint_engine::Phase;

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
        let (x, y, w, h) = (r.left(), r.top(), r.width(), r.height());
        ui.painter().rect_filled(r, 0., p.base);
        ui.painter().rect_filled(slot(x, y, w, 57.), 0., p.paper);
        self.mark(ui, slot(x + 19., y + 12., 32., 32.));
        label(
            ui,
            slot(x + 61., y, 170., 57.),
            "Diskglint",
            bold(18.5),
            p.ink,
            Align::Min,
        );
        hline(ui, x, r.right(), y + 57., p.line);
        if button(
            ui,
            slot(r.right() - 94., y + 11., 34., 34.),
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
            slot(r.right() - 53., y + 11., 34., 34.),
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
        let width = (w - 88.).min(720.);
        let left = r.center().x - width / 2.;
        let top = y + 57. + ((h - 525.) * 0.32).clamp(30., 150.);
        label(
            ui,
            slot(left, top, width - 200., 37.),
            "Scan a drive or folder",
            bold(26.),
            p.ink,
            Align::Min,
        );
        label(
            ui,
            slot(left, top + 39., width - 170., 25.),
            "Select a volume below or drop a folder anywhere in this window.",
            regular(13.5),
            p.dim,
            Align::Min,
        );
        if button(
            ui,
            slot(left + width - 162., top + 11., 162., 38.),
            "browse",
            icon::FOLDER_OPEN,
            "Choose folder…",
            "Open folder picker",
            Kind::Primary,
        )
        .clicked()
        {
            self.pick();
        }
        let header = top + 94.;
        label(
            ui,
            slot(left, header, width - 140., 33.),
            "Drives and volumes",
            bold(14.),
            p.ink,
            Align::Min,
        );
        if button(
            ui,
            slot(left + width - 100., header, 100., 31.),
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
        let list_y = header + 41.;
        let n = self.volumes.as_ref().map_or(0, Vec::len);
        let list_h = (r.bottom() - list_y - 64.)
            .min((n.max(1) * 76) as f32 + 2.)
            .max(76.);
        let bounds = slot(left, list_y, width, list_h);
        ui.painter().rect(
            bounds,
            8.,
            p.paper,
            Stroke::new(1., p.edge),
            StrokeKind::Inside,
        );
        let mut cards = child(ui, "volumes", bounds.shrink(1.));
        cards.spacing_mut().item_spacing = Vec2::ZERO;
        if n == 0 {
            let line = if self.volumes.is_some() {
                "No volumes found. Choose a folder to start a scan."
            } else {
                "Looking for drives…"
            };
            label(&cards, bounds, line, regular(14.), p.dim, Align::Center);
        }
        let mut open = None;
        ScrollArea::vertical()
            .id_salt("volumes")
            .auto_shrink([false, false])
            .show(&mut cards, |ui| {
                for (i, vol) in self.volumes.iter().flatten().enumerate() {
                    let (area, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 76.), Sense::hover());
                    let l = area.left();
                    let mid = area.center().y;
                    let text_w = area.width() * 0.38;
                    if i != 0 {
                        hline(ui, l + 16., area.right() - 16., area.top(), p.line);
                    }
                    let title = if cfg!(windows) {
                        format!(
                            "{} ({})",
                            vol.label,
                            vol.path.display().to_string().trim_end_matches('\\')
                        )
                    } else if vol.label.is_empty() {
                        vol.path.display().to_string()
                    } else {
                        vol.label.clone()
                    };
                    glyph(ui, pos2(l + 33., mid), icon::HARD_DRIVE, 27., p.dim);
                    label(
                        ui,
                        slot(l + 60., mid - 23., text_w - 70., 23.),
                        &title,
                        bold(14.),
                        p.ink,
                        Align::Min,
                    );
                    let description = format!("{}  ·  {}", vol.format, self.prefs.bytes(vol.total));
                    label(
                        ui,
                        slot(l + 60., mid + 2., text_w - 70., 21.),
                        description,
                        regular(12.5),
                        p.dim,
                        Align::Min,
                    );
                    let fraction = 1. - vol.free as f64 / vol.total.max(1) as f64;
                    let bar = slot(l + text_w, mid - 13., area.width() - text_w - 131., 6.);
                    ui.painter().rect_filled(bar, 3., p.line);
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            bar.min,
                            vec2(bar.width() * fraction.clamp(0., 1.) as f32, 6.),
                        ),
                        3.,
                        if fraction >= 0.92 { p.warn } else { p.action },
                    );
                    let info = slot(bar.left(), mid - 1., bar.width(), 23.);
                    label(
                        ui,
                        info,
                        format!("{} free", self.prefs.bytes(vol.free)),
                        regular(12.5),
                        p.dim,
                        Align::Min,
                    );
                    label(
                        ui,
                        info,
                        percent(fraction),
                        regular(12.5),
                        p.dim,
                        Align::Max,
                    );
                    if button(
                        ui,
                        slot(area.right() - 100., mid - 16., 80., 32.),
                        ("drive", i),
                        icon::ARROW_RIGHT,
                        "Scan",
                        &format!(
                            "Scan {title}, {} free of {}",
                            self.prefs.bytes(vol.free),
                            self.prefs.bytes(vol.total)
                        ),
                        Kind::Outline,
                    )
                    .clicked()
                    {
                        open = Some(vol.path.clone());
                    }
                }
            });
        if let Some(path) = open {
            self.start(Target::Open(path));
        }
        let foot = bounds.bottom() + 11.;
        glyph(
            ui,
            pos2(left + 9., foot + 13.),
            icon::SHIELD_CHECK,
            17.,
            p.dim,
        );
        label(
            ui,
            slot(left + 24., foot, width - 24., 26.),
            "Scans stay on this device. Diskglint reads file metadata without opening file contents.",
            regular(12.5),
            p.dim,
            Align::Min,
        );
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
