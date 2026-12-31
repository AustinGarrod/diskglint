use super::*;
use crate::preferences::Appearance;
use diskglint_engine::Index;

fn subtitle(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.5).color(Colors::of(ui).dim));
}

fn field(ui: &mut Ui, name: &str, value: impl Into<String>) {
    let p = Colors::of(ui);
    ui.horizontal(|ui| {
        ui.set_min_height(18.);
        ui.add_sized(
            [131., 18.],
            Label::new(RichText::new(name).color(p.dim)).halign(Align::Min),
        );
        ui.label(RichText::new(value.into()).font(bold(13.)));
    });
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(4.);
    ui.label(RichText::new(text).font(bold(14.)));
}

fn control(ui: &mut Ui, text: &str, kind: Kind) -> bool {
    let w = ui
        .painter()
        .layout_no_wrap(text.into(), bold(13.), Color32::WHITE)
        .size()
        .x;
    let (r, _) = ui.allocate_exact_size(vec2((w + 29.).max(82.), 33.), Sense::hover());
    button(ui, r, ("dialog", text), "", text, "", kind).clicked()
}

fn buttons(ui: &mut Ui, primary: &str, cancel: bool, kind: Kind) -> (bool, bool) {
    ui.add_space(5.);
    ui.separator();
    ui.add_space(3.);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let yes = control(ui, primary, kind);
        let no = cancel && control(ui, "Cancel", Kind::Outline);
        (yes, no)
    })
    .inner
}

fn path_block(ui: &mut Ui, path: &std::path::Path) {
    let p = Colors::of(ui);
    Frame::new()
        .inner_margin(10)
        .fill(p.base)
        .corner_radius(5.)
        .stroke(Stroke::new(1., p.line))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt("path")
                .max_height(70.)
                .show(ui, |ui| {
                    ui.add(
                        Label::new(
                            RichText::new(display_name(&UserPath(path).to_string())).size(13.),
                        )
                        .wrap()
                        .selectable(true),
                    );
                });
        });
}

fn choice<T: Copy + Eq>(ui: &mut Ui, title: &str, value: &mut T, options: &[(T, &str, &str)]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
    label(
        ui,
        slot(rect.left(), rect.top(), 124., 30.),
        title,
        regular(13.),
        Colors::of(ui).ink,
        Align::Min,
    );
    let group = slot(
        rect.left() + 130.,
        rect.top(),
        rect.width() - 130.,
        rect.height(),
    );
    if let Some(new) = segments(ui, group, title, *value, options) {
        *value = new;
    }
}

fn settings(ui: &mut Ui, draft: &mut Preferences) {
    let short = ui.ctx().content_rect().height() < 560.;
    ui.spacing_mut().item_spacing = vec2(8., if short { 5. } else { 8. });
    choice(
        ui,
        "Appearance",
        &mut draft.appearance,
        &[
            (Appearance::System, "System", "Follow the system theme"),
            (Appearance::Light, "Light", ""),
            (Appearance::Dark, "Dark", ""),
        ],
    );
    choice(
        ui,
        "Size units",
        &mut draft.binary,
        &[
            (false, "Decimal (GB)", "1 GB = 1,000,000,000 bytes"),
            (true, "Binary (GiB)", "1 GiB = 1,073,741,824 bytes"),
        ],
    );
    choice(
        ui,
        "Row spacing",
        &mut draft.compact,
        &[(false, "Standard", ""), (true, "Compact", "")],
    );
    ui.horizontal(|ui| {
        ui.add_space(130.);
        ui.checkbox(&mut draft.reduced_motion, "Reduce motion");
    });
    ui.separator();
    if !short {
        section(ui, "Scanning");
    }
    choice(
        ui,
        "Scan workers",
        &mut draft.threads,
        &[
            (0, "Auto", "Let Diskglint choose the number of workers"),
            (1, "1", ""),
            (2, "2", ""),
            (4, "4", ""),
            (8, "8", ""),
            (16, "16", ""),
        ],
    );
    ui.label("Excluded names and paths");
    ui.add(
        TextEdit::multiline(&mut draft.exclusions)
            .desired_rows(3)
            .desired_width(f32::INFINITY)
            .hint_text("node_modules\n*.tmp\nProjects/cache")
            .char_limit(8192)
            .margin(7),
    );
    subtitle(
        ui,
        "One pattern per line. Names match anywhere. Paths with / start at the scan root. Changes apply on the next scan.",
    );
    ui.add_space(2.);
}

impl App {
    fn summary(&self, ui: &mut Ui, index: &Index) {
        let tree = &index.tree;
        let root = tree[ROOT];
        let omitted = tree.omissions();
        path_block(ui, tree.root());
        if let Some(change) = &self.change {
            section(ui, "Last rescan");
            field(ui, "Rescanned", &change.folder);
            if change.rules_changed {
                subtitle(
                    ui,
                    "Exclusion rules changed. The new totals use a different set of items.",
                );
            } else {
                for (metric, field_name) in [
                    (Metric::Logical, "Logical change"),
                    (Metric::Allocated, "On disk change"),
                ] {
                    field(
                        ui,
                        field_name,
                        self.prefs
                            .delta(change.before.size(metric), root.size(metric)),
                    );
                }
                field(
                    ui,
                    "File count change",
                    format!(
                        "{:+}",
                        i64::from(root.files()) - i64::from(change.before.files())
                    ),
                );
                if root.partial() || change.before.partial() {
                    subtitle(
                        ui,
                        "Some items were skipped. Changes only reflect the items counted in each scan.",
                    );
                }
            }
            ui.separator();
        }
        section(ui, "Entire scan");
        field(
            ui,
            "Last scan time",
            if self.elapsed.as_secs() < 60 {
                format!(
                    "{}.{:03} s",
                    self.elapsed.as_secs(),
                    self.elapsed.subsec_millis()
                )
            } else {
                elapsed_time(self.elapsed)
            },
        );
        field(
            ui,
            "Contents",
            format!(
                "{} and {}",
                count_label(root.files(), "file"),
                count_label(root.folders(), "folder")
            ),
        );
        field(
            ui,
            "Logical size",
            format!("{} bytes", number(root.size(Metric::Logical))),
        );
        field(
            ui,
            "On disk",
            format!("{} bytes", number(root.size(Metric::Allocated))),
        );
        field(ui, "Extra hard links", number(tree.aliases()));
        field(ui, "Estimated sizes", number(tree.estimates()));
        subtitle(
            ui,
            "Logical size counts each name. On disk counts shared allocations once. These numbers can differ from space freed.",
        );
        ui.separator();
        section(ui, "Skipped items");
        field(ui, "Excluded", number(omitted.excluded));
        field(ui, "Links and mounts", number(omitted.links));
        field(ui, "Read errors", number(omitted.errors));
        subtitle(
            ui,
            if cfg!(target_os = "macos") {
                "Symbolic links, mounted volumes and special files are skipped. Permission errors leave the affected folder incomplete."
            } else {
                "Linked folders, reparse points and special files are skipped. Permission errors leave the affected folder incomplete."
            },
        );
        if !tree.patterns().is_empty() {
            subtitle(
                ui,
                &format!("Exclusions in this scan: {}", tree.patterns().join(", ")),
            );
        }
        if !tree.problems().is_empty() {
            ui.add_space(3.);
            section(ui, "Read errors");
            for issue in tree.problems() {
                ui.separator();
                ui.label(
                    RichText::new(display_name(
                        &UserPath(&tree.problem_path(issue)).to_string(),
                    ))
                    .font(bold(12.5)),
                );
                subtitle(ui, &issue.message);
            }
            if omitted.errors > tree.problems().len() as u64 {
                subtitle(ui, "Only a sample of the errors is shown.");
            }
        }
    }

    fn details(&self, ui: &mut Ui, index: &Index, id: Item) {
        let node = index.tree[id];
        path_block(ui, &index.tree.path(id));
        field(ui, "Kind", if node.is_dir() { "Folder" } else { "File" });
        field(
            ui,
            "Logical size",
            format!("{} bytes", number(node.size(Metric::Logical))),
        );
        field(
            ui,
            "On disk",
            format!("{} bytes", number(node.size(Metric::Allocated))),
        );
        field(ui, "Share of folder", percent(index.share(id)));
        field(ui, "Modified", self.format_date(node.modified()));
        if node.is_dir() {
            field(ui, "Files", number(node.files()));
            field(ui, "Folders", number(node.folders()));
        }
        if node.is_alias() {
            subtitle(
                ui,
                "This hard link shares its allocation with a name elsewhere in the scan. The other name carries the on-disk size.",
            );
        } else if node.is_linked() {
            subtitle(
                ui,
                "This item has other names in the scan. Its space is counted here once.",
            );
        }
        if node.partial() {
            ui.colored_label(
                Colors::of(ui).warn,
                "This folder includes skipped items. Cleanup is disabled.",
            );
        }
        if node.estimated() {
            subtitle(
                ui,
                "Logical sizes were substituted for unavailable allocation data.",
            );
        }
    }

    fn review(&self, ui: &mut Ui, index: &Index, id: Item, mode: Removal) {
        let tree = &index.tree;
        let node = tree[id];
        let permanent = mode == Removal::Permanent;
        if permanent {
            ui.colored_label(
                Colors::of(ui).red,
                if cfg!(windows) {
                    "This skips the Recycle Bin and can’t be undone."
                } else {
                    "This skips Trash and can’t be undone."
                },
            );
        }
        if node.is_dir() {
            let verb = if permanent {
                "Permanently delete"
            } else {
                "Move"
            };
            ui.label(format!("{verb} this folder and everything in it?"));
            ui.label(format!(
                "{}   ·   {}",
                count_label(node.files(), "file"),
                count_label(node.folders(), "subfolder")
            ));
        } else {
            ui.label(if permanent {
                "Permanently delete this file?"
            } else {
                "Move this file out of its current folder?"
            });
        }
        path_block(ui, &tree.path(id));
        field(
            ui,
            "Logical size",
            self.prefs.bytes(node.size(Metric::Logical)),
        );
        field(
            ui,
            "On disk",
            self.prefs.bytes(node.size(Metric::Allocated)),
        );
        if node.is_linked() {
            ui.colored_label(
                Colors::of(ui).warn,
                "This file has other names. Removing this one may free no space.",
            );
        }
        if permanent {
            if node.is_dir() {
                subtitle(
                    ui,
                    "If an item is busy or changes, deletion stops. Items already deleted can’t be recovered here.",
                );
            }
            return;
        }
        subtitle(
            ui,
            if cfg!(windows) {
                "Restore it from the Recycle Bin if needed. Diskglint won’t permanently delete it if recycling is unavailable."
            } else {
                "To restore it, select it in Finder’s Trash and choose File → Put Back. If Trash is unavailable, Diskglint leaves the item in place."
            },
        );
    }

    fn dialog_body(&self, ui: &mut Ui, dialog: &mut Dialog) {
        let index = self.data.as_ref().map(|data| &data.index);
        match dialog {
            Dialog::Preferences(draft, _) => settings(ui, draft),
            Dialog::Issues => {
                if let Some(index) = index {
                    self.summary(ui, index);
                }
            }
            Dialog::Details(id) => {
                if let Some(index) = index {
                    self.details(ui, index, *id);
                }
            }
            Dialog::Confirm(id, mode) => {
                if let Some(index) = index {
                    self.review(ui, index, *id, *mode);
                }
            }
            Dialog::Help => shortcuts(ui),
            Dialog::Error(e) => {
                ui.label(e.as_str());
                subtitle(
                    ui,
                    "Check that the location is available and you have access, then try again.",
                );
            }
        }
    }

    fn dialog_actions(&mut self, ctx: &Context, dialog: &mut Dialog) -> bool {
        match dialog {
            Dialog::Preferences(draft, error) => {
                if let Err(e) = draft.options().validate() {
                    *error = Some(format!("Invalid exclusion. {e}"));
                    return false;
                }
                let changed = self.prefs.options().patterns != draft.options().patterns;
                self.prefs = draft.clone();
                self.workers.save(&self.prefs);
                theme::apply(ctx, &self.prefs);
                if changed && self.data.is_some() {
                    self.toast("Exclusions saved. Rescan to apply them.");
                }
                self.map = map::Treemap::default();
            }
            Dialog::Confirm(id, mode) => {
                if let Some(data) = self.data.clone() {
                    self.start(Target::Remove {
                        data,
                        id: *id,
                        mode: *mode,
                    });
                }
            }
            _ => {}
        }
        true
    }

    pub(super) fn dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let title = match dialog {
            Dialog::Preferences(..) => SETTINGS,
            Dialog::Issues => "Scan details",
            Dialog::Confirm(_, mode) => mode.action(),
            Dialog::Details(_) => "Item details",
            Dialog::Help => "Using Diskglint",
            Dialog::Error(_) => "Couldn’t finish this operation",
        };
        let style = ctx.global_style();
        let frame = Frame::popup(&style)
            .inner_margin(20)
            .corner_radius(PANEL_RADIUS);
        let result = Modal::new(Id::unique(("dialog", title)))
            .frame(frame)
            .show(ctx, |ui| {
                let p = Colors::of(ui);
                let w = (ctx.content_rect().width() - 86.).clamp(290., 484.);
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 6.;
                let (header, _) = ui.allocate_exact_size(vec2(w, 29.), Sense::hover());
                label(ui, header, title, bold(19.), p.ink, Align::Min);
                let close = button(
                    ui,
                    slot(header.right() - 28., header.top(), 28., 28.),
                    "close",
                    icon::X,
                    "",
                    "Close",
                    Kind::Plain,
                );
                ui.add_space(4.);
                let has_error = matches!(dialog, Dialog::Preferences(_, Some(_)));
                let reserve = if has_error { 224. } else { 170. };
                let space = (ctx.content_rect().height() - reserve).max(110.);
                ScrollArea::vertical()
                    .id_salt(("body", title))
                    .auto_shrink([false, true])
                    .max_height(space)
                    .show(ui, |ui| {
                        ui.set_width(w);
                        self.dialog_body(ui, &mut dialog);
                    });
                if let Dialog::Preferences(_, Some(message)) = &dialog {
                    ui.add(Label::new(RichText::new(message).color(p.warn)).truncate())
                        .on_hover_text(message);
                }
                let (primary, cancel, kind) = match &dialog {
                    Dialog::Preferences(..) => ("Save", true, Kind::Primary),
                    Dialog::Confirm(_, mode) => (mode.action(), true, Kind::Danger),
                    _ => ("Done", false, Kind::Primary),
                };
                let (yes, no) = buttons(ui, primary, cancel, kind);
                (yes, no || close.clicked())
            });
        let (accept, dismiss) = result.inner;
        if !(dismiss || result.should_close() || accept && self.dialog_actions(ctx, &mut dialog)) {
            self.dialog = Some(dialog);
        }
    }
}

fn shortcuts(ui: &mut Ui) {
    ui.label(format!(
        "Diskglint {}  ·  Open source under the MIT license",
        env!("CARGO_PKG_VERSION")
    ));
    subtitle(
        ui,
        "Click a tile to find it in the tree. Double-click a folder or scroll over the map to zoom. Choose By type to group files by extension. Right-click for file actions.",
    );
    subtitle(
        ui,
        "The map uses size for area and file type for color. Share is a percentage of the current folder. Scan details lists skipped items.",
    );
    section(ui, "Keyboard shortcuts");
    let (open, trash) = if cfg!(target_os = "macos") {
        ("Choose a folder or volume", "Review a move to Trash")
    } else {
        ("Choose a drive or folder", "Review before moving to trash")
    };
    for (keys, mac, what) in [
        ("Ctrl+O", "⌘O", open),
        ("Ctrl+F", "⌘F", "Find by name"),
        ("F5 / Ctrl+R", "⌘R", "Rescan the full location"),
        ("Up / Down", "↑ / ↓", "Select a row"),
        ("Left / Right", "← / →", "Collapse or expand a folder"),
        ("Enter", "Return", "Zoom to folder or reveal file"),
        ("Space", "Space", "Inspect details"),
        ("Alt+Left / Right", "⌥← / ⌥→", "Back or forward"),
        ("Alt+Up", "⌥↑", "Go to parent"),
        ("Ctrl+C", "⌘C", "Copy selected path"),
        ("Ctrl+E", "⌘E", "Export current folder to CSV"),
        ("Ctrl+,", "⌘,", SETTINGS),
        ("Esc", "Esc", "Clear filters, close or cancel"),
        ("Delete", "⌘⌫", trash),
    ] {
        field(ui, if cfg!(target_os = "macos") { mac } else { keys }, what);
    }
    if cfg!(windows) {
        field(ui, "Shift+Delete", "Review permanent deletion");
    }
}
