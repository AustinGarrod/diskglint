use super::*;

fn short(key: &'static str) -> String {
    format!(
        "{}{}",
        if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        },
        key
    )
}

pub(super) fn menu(ui: &mut Ui, width: f32) {
    ui.set_width(width);
    ui.spacing_mut().item_spacing.y = 1.;
}

fn active(enabled: bool) -> Kind {
    if enabled { Kind::Plain } else { Kind::Disabled }
}

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut Ui, r: Rect, data: &Data) {
        let x = r.left();
        let y = r.top() + 11.;
        let height = 34.;
        let p = Colors::of(ui);
        let wide = r.width() >= 990.;
        let scan_w = if wide { 113. } else { 76. };
        let folder = button(
            ui,
            slot(x + 14., y, scan_w, height),
            "choose",
            icon::FOLDER_OPEN,
            if wide { "Scan folder" } else { "Scan" },
            "Choose a folder to scan",
            Kind::Primary,
        );
        if folder.clicked() {
            self.pick();
        }
        let drives = button(
            ui,
            slot(x + 16. + scan_w, y, 28., height),
            "drives",
            icon::CARET_DOWN,
            "",
            "Scan a drive",
            Kind::Primary,
        );
        Popup::menu(&drives).show(|ui| {
            menu(ui, 270.);
            let mut target = None;
            for volume in self.volumes.iter().flatten() {
                let name = format!("{}  ({})", volume.label, volume.path.display());
                if action(ui, icon::HARD_DRIVE, &name, "", false) {
                    target = Some(volume.path.clone());
                }
            }
            if let Some(path) = target {
                self.start(Target::Open(path));
            }
            ui.separator();
            if action(ui, icon::ARROW_CLOCKWISE, "Refresh volumes", "", false) {
                self.workers.volumes();
            }
            if action(ui, icon::HOUSE, "Return to drives", "", false) {
                self.data = None;
                self.revision += 1;
                self.requested = None;
                self.map_max = false;
                self.query = Query::default();
                self.workers.volumes();
            }
        });
        let mut at = x + scan_w + 52.;
        if button(
            ui,
            slot(at, y, 33., height),
            "refresh",
            icon::ARROW_CLOCKWISE,
            "",
            "Rescan the entire location (F5)",
            Kind::Plain,
        )
        .clicked()
        {
            self.refresh(ROOT);
        }
        at += 43.;
        vline(ui, at, y + 5., y + 29., p.line);
        at += 9.;
        if button(
            ui,
            slot(at, y, 30., height),
            "back",
            icon::ARROW_LEFT,
            "",
            "Back (Alt + Left)",
            active(!self.back.is_empty()),
        )
        .clicked()
        {
            self.history(true);
        }
        at += 31.;
        if button(
            ui,
            slot(at, y, 30., height),
            "forward",
            icon::ARROW_RIGHT,
            "",
            "Forward (Alt + Right)",
            active(!self.forward.is_empty()),
        )
        .clicked()
        {
            self.history(false);
        }
        at += 31.;
        if button(
            ui,
            slot(at, y, 30., height),
            "up",
            icon::ARROW_UP,
            "",
            "Parent folder (Alt + Up)",
            active(data.index.scope != ROOT),
        )
        .clicked()
        {
            self.up();
        }
        at += 41.;
        let last = r.right() - 14.;
        let search_w = (r.width() * 0.207).clamp(166., 304.);
        let search_x = last - 117. - search_w;
        self.breadcrumbs(ui, slot(at, y, search_x - at - 16., height), data);
        self.search(ui, slot(search_x, y, search_w, height));
        let filter = button(
            ui,
            slot(last - 111., y, 33., height),
            "filter",
            icon::FUNNEL,
            "",
            "Filter files and folders",
            if self.query.filtered() {
                Kind::Active
            } else {
                Kind::Plain
            },
        );
        Popup::menu(&filter).show(|ui| {
            menu(ui, 210.);
            ui.label(RichText::new("Minimum size").font(bold(12.)).color(p.dim));
            let k = if self.prefs.binary { 1024u64 } else { 1000 };
            for n in [0, k * k, 10 * k * k, 100 * k * k, k.pow(3), 10 * k.pow(3)] {
                let label = if n == 0 {
                    "Any size".into()
                } else {
                    format!("At least {}", self.prefs.bytes(n))
                };
                if action(
                    ui,
                    if self.query.minimum == n {
                        icon::CHECK
                    } else {
                        ""
                    },
                    &label,
                    "",
                    false,
                ) {
                    self.query.minimum = n;
                    self.update_view(true);
                }
            }
            ui.separator();
            if action(ui, icon::FUNNEL_X, "Clear all filters", "Esc", false) {
                self.clear();
            }
        });
        if button(
            ui,
            slot(last - 72., y, 33., height),
            "settings",
            icon::GEAR_SIX,
            "",
            "Preferences",
            Kind::Plain,
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Preferences(self.prefs.clone(), None));
        }
        let more = button(
            ui,
            slot(last - 33., y, 33., height),
            "more",
            icon::DOTS_THREE,
            "",
            "More actions",
            Kind::Plain,
        );
        Popup::menu(&more).show(|ui| {
            menu(ui, 242.);
            if action(
                ui,
                icon::FILE_CSV,
                "Export folder as CSV…",
                &short("E"),
                false,
            ) {
                self.workers.export(data.index.clone());
            }
            if action(ui, icon::WARNING_CIRCLE, "Scan details", "", false) {
                self.dialog = Some(Dialog::Issues);
            }
            ui.separator();
            if action(
                ui,
                icon::SIDEBAR,
                if self.prefs.show_types {
                    "Hide file types"
                } else {
                    "Show file types"
                },
                "",
                false,
            ) {
                self.prefs.show_types = !self.prefs.show_types;
                self.workers.save(&self.prefs);
            }
            if action(
                ui,
                icon::SQUARES_FOUR,
                if self.prefs.show_map {
                    "Hide treemap"
                } else {
                    "Show treemap"
                },
                "",
                false,
            ) {
                self.prefs.show_map = !self.prefs.show_map;
                self.map_max = false;
                self.workers.save(&self.prefs);
            }
            if action(ui, icon::CORNERS_IN, "Reset layout", "", false) {
                let d = Preferences::default();
                self.prefs.map_ratio = d.map_ratio;
                self.prefs.types_ratio = d.types_ratio;
                self.prefs.show_map = true;
                self.prefs.show_types = true;
                self.prefs.map_types = false;
                self.map_max = false;
                self.workers.save(&self.prefs);
            }
            ui.separator();
            if action(ui, icon::QUESTION, "Help and shortcuts", "F1", false) {
                self.dialog = Some(Dialog::Help);
            }
        });
        hline(ui, r.left(), r.right(), r.bottom(), p.edge);
    }

    fn breadcrumbs(&mut self, ui: &Ui, r: Rect, data: &Data) {
        let p = Colors::of(ui);
        let index = &data.index;
        let tree = &index.tree;
        let path = tree.lineage(index.scope);
        let mut left = r.left();
        glyph(
            ui,
            pos2(left + 9., r.center().y),
            if index.scope == ROOT {
                icon::HARD_DRIVE
            } else {
                icon::FOLDER_OPEN
            },
            19.,
            p.dim,
        );
        left += 20.;
        let max_parts = (((r.width() - 20.) / 106.).floor() as usize).clamp(1, 5);
        let skip = path.len().saturating_sub(max_parts);
        if skip != 0 {
            let more = button(
                ui,
                slot(left, r.top(), 25., r.height()),
                "crumb more",
                icon::DOTS_THREE,
                "",
                "Parent folders",
                Kind::Plain,
            );
            Popup::menu(&more).show(|ui| {
                menu(ui, 220.);
                ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                    for &id in &path[..skip] {
                        if action(ui, icon::FOLDER, &display_name(&tree.name(id)), "", false) {
                            self.navigate(id, true);
                        }
                    }
                });
            });
            left += 28.;
        }
        for (i, &id) in path.iter().enumerate().skip(skip) {
            if i > 0 {
                glyph(
                    ui,
                    pos2(left + 7., r.center().y),
                    icon::CARET_RIGHT,
                    12.,
                    p.dim,
                );
                left += 15.;
            }
            let title = display_name(&tree.name(id));
            let font = if id == index.scope {
                bold(14.)
            } else {
                regular(13.)
            };
            let full = ui
                .painter()
                .layout_no_wrap(title.clone(), font.clone(), p.ink)
                .size()
                .x
                + 13.;
            let n = (path.len() - i) as f32;
            let w = full.min((r.right() - left - 15. * (n - 1.)) / n);
            let bounds = slot(left, r.top(), w, r.height());
            let response = ui.interact(bounds, ui.scope_id().with(("crumb", id)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
            if response.hovered() {
                ui.painter().rect_filled(bounds, 4., p.hover);
            }
            label(
                ui,
                bounds.shrink2(vec2(5., 0.)),
                title,
                font,
                if id == index.scope { p.ink } else { p.dim },
                Align::Min,
            );
            focus(ui, &response);
            if response.clicked() {
                self.navigate(id, true);
            }
            response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_ui(|ui| {
                    ui.label(UserPath(&tree.path(id)).to_string());
                });
            left += w;
        }
    }

    fn search(&mut self, ui: &mut Ui, r: Rect) {
        let p = Colors::of(ui);
        let id = ui.scope_id().with("search");
        let is_focused = ui.memory(|m| m.has_focus(id));
        ui.painter().rect(
            r,
            6.,
            p.base,
            Stroke::new(1., if is_focused { p.accent } else { p.edge }),
            StrokeKind::Inside,
        );
        glyph(
            ui,
            pos2(r.left() + 17., r.center().y),
            icon::MAGNIFYING_GLASS,
            16.,
            p.dim,
        );
        let input = slot(
            r.left() + 31.,
            r.top() + 1.,
            r.width() - 62.,
            r.height() - 2.,
        );
        let mut edit = child(ui, "search field", input);
        let response = edit.add_sized(
            input.size(),
            TextEdit::singleline(&mut self.query.text)
                .frame(Frame::NONE)
                .id(id)
                .margin(0)
                .font(regular(13.))
                .hint_text("Search names")
                .align(Align2::LEFT_CENTER)
                .desired_width(input.width()),
        );
        if self.focus_search {
            response.request_focus();
            self.focus_search = false;
        }
        if response.changed() {
            self.delay = Some(Instant::now() + Duration::from_millis(110));
            ui.ctx().request_repaint_after(Duration::from_millis(112));
        }
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.update_view(true);
        }
        if !self.query.text.is_empty() {
            if button(
                ui,
                slot(r.right() - 30., r.top() + 4., 26., 26.),
                "clear query",
                icon::X,
                "",
                "Clear search",
                Kind::Plain,
            )
            .clicked()
            {
                self.query.text.clear();
                self.update_view(true);
            }
        } else if !is_focused && r.width() > 185. {
            label(
                ui,
                r.shrink2(vec2(10., 0.)),
                short("F"),
                regular(11.5),
                p.dim,
                Align::Max,
            );
        }
    }

    pub(super) fn clear(&mut self) {
        self.query.clear_filters();
        self.update_view(true);
    }

    pub(super) fn context(&mut self, r: &Response, id: Item, data: &Data) {
        r.context_menu(|ui| {
            menu(ui, 228.);
            let node = data.index.tree[id];
            let folder = if node.is_dir() { id } else { node.parent() };
            if folder != data.index.scope
                && action(
                    ui,
                    icon::MAGNIFYING_GLASS_PLUS,
                    if node.is_dir() {
                        "Zoom to folder"
                    } else {
                        "Go to folder"
                    },
                    "",
                    false,
                )
            {
                self.navigate(folder, true);
                self.selected = id;
                self.scroll_to = Some(id);
            }
            if action(ui, icon::FOLDER_OPEN, native::MANAGER, "", false) {
                self.reveal(id);
            }
            if action(ui, icon::COPY, "Copy path", &short("C"), false) {
                self.copy_path(ui.ctx(), id);
            }
            if action(ui, icon::INFO, "Details", "Space", false) {
                self.dialog = Some(Dialog::Details(id));
            }
            ui.separator();
            if action(
                ui,
                icon::ARROW_CLOCKWISE,
                if node.is_dir() {
                    "Rescan this folder"
                } else {
                    "Rescan parent folder"
                },
                "",
                false,
            ) {
                self.refresh(folder);
            }
            if id != ROOT {
                ui.separator();
                let shortcut = if cfg!(target_os = "macos") {
                    "⌘⌫"
                } else {
                    "Del"
                };
                if action(ui, icon::TRASH, native::TRASH, shortcut, true) {
                    self.confirm(id);
                }
            }
        });
    }

    pub(super) fn keys(&mut self, ctx: &Context) {
        if Popup::is_any_open(ctx) {
            return;
        }
        let pressed = |mods, key| ctx.input_mut(|i| i.consume_key(mods, key));
        if pressed(Modifiers::COMMAND, Key::O) {
            self.pick();
            return;
        }
        if pressed(Modifiers::COMMAND, Key::Comma) {
            self.dialog = Some(Dialog::Preferences(self.prefs.clone(), None));
            return;
        }
        if pressed(Modifiers::NONE, Key::F1) {
            self.dialog = Some(Dialog::Help);
            return;
        }
        if pressed(Modifiers::NONE, Key::F5) || pressed(Modifiers::COMMAND, Key::R) {
            self.refresh(ROOT);
            return;
        }
        let Some(data) = self.data.clone() else {
            return;
        };
        if pressed(Modifiers::COMMAND, Key::F) {
            self.focus_search = true;
            return;
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            if ctx.text_edit_focused() {
                ctx.memory_mut(|m| {
                    if let Some(focused) = m.focused() {
                        m.surrender_focus(focused)
                    }
                });
            }
            if self.query.filtered() {
                self.clear();
            } else {
                self.map_max = false;
            }
            return;
        }
        if ctx.text_edit_focused() {
            return;
        }
        if pressed(Modifiers::COMMAND, Key::E) {
            self.workers.export(data.index.clone());
            return;
        }
        if pressed(Modifiers::COMMAND, Key::C) {
            self.copy_path(ctx, self.selected);
            return;
        }
        if pressed(Modifiers::ALT, Key::ArrowLeft) {
            self.history(true);
            return;
        }
        if pressed(Modifiers::ALT, Key::ArrowRight) {
            self.history(false);
            return;
        }
        if pressed(Modifiers::ALT, Key::ArrowUp)
            || (ctx.input(|i| !i.modifiers.command) && pressed(Modifiers::NONE, Key::Backspace))
        {
            self.up();
            return;
        }
        if pressed(Modifiers::NONE, Key::Delete)
            || (cfg!(target_os = "macos") && pressed(Modifiers::COMMAND, Key::Backspace))
        {
            if self.requested.is_none() && data.list.position(self.selected).is_some() {
                self.confirm(self.selected);
            } else {
                self.toast("Select a file or folder first");
            }
            return;
        }
        let list = &data.list;
        let pos = list.position(self.selected);
        if !list.rows.is_empty() {
            let jump = if pressed(Modifiers::NONE, Key::ArrowDown) {
                Some(pos.map_or(0, |at| at + 1))
            } else if pressed(Modifiers::NONE, Key::ArrowUp) {
                Some(pos.map_or(0, |at| at.saturating_sub(1)))
            } else if pressed(Modifiers::NONE, Key::Home) {
                Some(0)
            } else if pressed(Modifiers::NONE, Key::End) {
                Some(list.rows.len() - 1)
            } else if pressed(Modifiers::NONE, Key::PageDown) {
                Some(pos.unwrap_or(0) + 10)
            } else if pressed(Modifiers::NONE, Key::PageUp) {
                Some(pos.unwrap_or(0).saturating_sub(10))
            } else {
                None
            };
            if let Some(at) = jump {
                ctx.memory_mut(|m| {
                    if let Some(focused) = m.focused() {
                        m.surrender_focus(focused)
                    }
                });
                self.selected = list.rows[at.min(list.rows.len() - 1)];
                self.scroll_to = Some(self.selected);
                return;
            }
        }
        let node = data.index.tree[self.selected];
        if pressed(Modifiers::NONE, Key::ArrowRight) && node.is_dir() && !node.children().is_empty()
        {
            if self.selected == data.index.scope || self.query.expanded.contains(&self.selected) {
                let next = if self.query.nested() {
                    list.rows.get(pos.map_or(0, |at| at + 1)).copied()
                } else {
                    data.index.children(self.selected).first().copied()
                };
                if let Some(child) = next {
                    self.select(child, true);
                }
            } else if self.query.nested() {
                self.toggle(self.selected);
            } else {
                self.navigate(self.selected, true);
            }
        } else if pressed(Modifiers::NONE, Key::ArrowLeft) {
            if self.query.expanded.contains(&self.selected) {
                self.toggle(self.selected);
            } else if self.selected == data.index.scope {
                self.up();
            } else {
                self.select(node.parent(), true);
            }
        }
        if ctx.memory(|m| m.focused().is_none()) {
            if pressed(Modifiers::NONE, Key::Space) {
                self.dialog = Some(Dialog::Details(self.selected));
            }
            if pressed(Modifiers::NONE, Key::Enter) {
                if node.is_dir() {
                    self.navigate(self.selected, true);
                } else {
                    self.reveal(self.selected);
                }
            }
        }
    }
}
