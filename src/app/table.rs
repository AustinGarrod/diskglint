use super::*;
use diskglint_engine::{Category, FileType, Index, TypeColumn};

// AccessKit maps ListBoxOption to static text on macOS. Its boolean selection
// value then hides the name and size. A tree item exposes a named AXRow.
const ITEM_ROLE: Role = if cfg!(target_os = "macos") {
    Role::TreeItem
} else {
    Role::ListBoxOption
};

fn empty_message(data: &Data) -> &'static str {
    let query = &data.list.query;
    if query.filtered() {
        return "No matches in this folder";
    }
    let tree = &data.index.tree;
    let scope = data.index.scope;
    if tree[scope].partial() {
        if tree[scope].children().is_empty()
            && tree
                .folder_omissions(scope)
                .is_some_and(|counts| counts.excluded == counts.total())
        {
            return "All items excluded by scan rules";
        }
        return "Items were skipped. See scan details.";
    }
    match query.view {
        View::Tree => "This folder is empty",
        View::Folders => "No subfolders here",
        View::Files => "No files in this folder",
    }
}

#[derive(Clone, Copy)]
struct Columns {
    name: f32,
    size: f32,
    share: f32,
    files: f32,
    modified: f32,
    end: f32,
}
fn highlight(ui: &Ui, area: Rect, fill: Color32) {
    if cfg!(target_os = "macos") {
        ui.painter()
            .rect_filled(area.shrink2(vec2(5., 1.)), 6., fill);
    } else {
        ui.painter().rect_filled(area, 0., fill);
    }
}

impl Columns {
    fn new(r: Rect, show_count: bool) -> Self {
        let end = r.right() - 17.;
        let modified = if r.width() > 735. { end - 118. } else { end };
        let files = if show_count && r.width() > 556. {
            modified - 84.
        } else {
            modified
        };
        let share = files - (r.width() * 0.21).clamp(105., 195.);
        let size = share - 99.;
        Self {
            name: r.left() + 15.,
            size,
            share,
            files,
            modified,
            end,
        }
    }
    fn slice(&self, r: Rect, col: Column) -> Rect {
        let (a, b) = match col {
            Column::Name => (self.name, self.size),
            Column::Size => (self.size, self.share),
            Column::Files => (self.files, self.modified),
            Column::Modified => (self.modified, self.end),
        };
        slot(a, r.top(), (b - a - 5.).max(0.), r.height())
    }
    fn share_rect(&self, r: Rect) -> Rect {
        slot(
            self.share + 13.,
            r.top(),
            self.files - self.share - 18.,
            r.height(),
        )
    }
}

fn split(ui: &Ui, r: Rect, horizontal: bool) -> Response {
    let p = Colors::of(ui);
    let response = ui
        .interact(r, ui.scope_id().with(("split", horizontal)), Sense::drag())
        .on_hover_cursor(if horizontal {
            CursorIcon::ResizeVertical
        } else {
            CursorIcon::ResizeHorizontal
        });
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Splitter,
            true,
            if horizontal {
                "Resize treemap"
            } else {
                "Resize file types"
            },
        )
    });
    let hot = response.hovered() || response.dragged();
    let color = if hot { p.accent } else { p.edge };
    if horizontal {
        hline(ui, r.left(), r.right(), r.center().y, color);
        ui.painter()
            .rect_filled(Rect::from_center_size(r.center(), vec2(36., 3.)), 1., color);
    } else {
        vline(ui, r.center().x, r.top(), r.bottom(), color);
        ui.painter()
            .rect_filled(Rect::from_center_size(r.center(), vec2(3., 30.)), 1., color);
    }
    response
}

fn sort_header(ui: &Ui, cell: Rect, title: &str, types: bool, ascending: Option<bool>) -> bool {
    if cell.width() < 10. {
        return false;
    }
    let p = Colors::of(ui);
    let resp = ui
        .interact(
            cell,
            ui.scope_id().with(("sort", types, title)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let direction = match ascending {
        Some(true) => ", ascending",
        Some(false) => ", descending",
        None => "",
    };
    let target = if types { "Sort types by" } else { "Sort by" };
    resp.widget_info(|| {
        WidgetInfo::labeled(Role::Button, true, format!("{target} {title}{direction}"))
    });
    if resp.hovered() {
        ui.painter().rect_filled(cell, 3., p.hover);
    }
    let left = matches!(title, "Name" | "Extension");
    let mut rect = cell;
    if let Some(ascending) = ascending {
        let cx = if left {
            let text_width = ui
                .painter()
                .layout_no_wrap(title.to_owned(), bold(12.), p.ink)
                .size()
                .x;
            cell.left() + text_width + 11.
        } else {
            cell.right() - 6.
        };
        glyph(
            ui,
            pos2(cx, cell.center().y),
            if ascending {
                icon::CARET_UP
            } else {
                icon::CARET_DOWN
            },
            12.,
            p.accent,
        );
        if !left {
            rect.max.x -= 15.;
        }
    }
    label(
        ui,
        rect,
        title,
        bold(12.),
        if ascending.is_some() { p.accent } else { p.dim },
        if left { Align::Min } else { Align::Max },
    );
    focus(ui, &resp);
    resp.clicked()
}

fn type_icon(ty: &FileType) -> &'static str {
    match ty.category {
        Category::Video => icon::FILE_VIDEO,
        Category::Images => icon::FILE_IMAGE,
        Category::Audio => icon::FILE_AUDIO,
        Category::Archives => icon::FILE_ARCHIVE,
        Category::Apps => icon::APP_WINDOW,
        Category::Code => icon::FILE_CODE,
        Category::Documents => icon::FILE_TEXT,
        Category::Other => icon::FILE,
    }
}

impl App {
    fn row_height(&self) -> f32 {
        if self.prefs.compact { 24. } else { 30. }
    }

    pub(super) fn panels(&mut self, ui: &mut Ui, area: Rect, data: &Data) {
        let (x, y, w, h) = (area.left(), area.top(), area.width(), area.height());
        let mut top = area;
        let mut table_split = None;
        if self.prefs.show_map {
            let cut = if self.map_max {
                0.
            } else {
                let desired = h * (1. - self.prefs.map_ratio);
                // Open on whole rows. A dragged divider still tracks the pointer
                // pixel for pixel and retains its chosen proportion on resize.
                let height = if self.prefs.map_ratio == Preferences::DEFAULT_MAP_RATIO {
                    let row = self.row_height();
                    let headings = 41. + 27.;
                    headings + ((desired - headings) / row).round() * row
                } else {
                    desired.round()
                };
                height.clamp(177., (h - 116.).max(177.))
            };
            top.set_height(cut);
            let map = slot(x, y + cut, w, h - cut);
            self.treemap(ui, map, data);
            if !self.map_max {
                table_split = Some(slot(x, y + cut - 3., w, 6.));
            }
        }
        if !self.map_max {
            let mut left = top;
            let mut divider = None;
            if self.prefs.show_types && w >= 710. {
                let right_w = (w * self.prefs.types_ratio)
                    .round()
                    .clamp(231., (w - 474.).max(231.));
                left.max.x = top.right() - right_w;
                let right = slot(left.right() + 1., y, right_w - 1., top.height());
                self.types(ui, right, data);
                divider = Some(slot(left.right() - 3., y, 6., top.height()));
            }
            self.table(ui, left, data);
            if let Some(r) = divider {
                let s = split(ui, r, false);
                if s.dragged()
                    && let Some(p) = s.interact_pointer_pos()
                {
                    self.prefs.types_ratio = ((area.right() - p.x) / w).clamp(0.15, 0.6);
                }
                if s.drag_stopped() {
                    self.workers.save(&self.prefs);
                }
            }
        }
        if let Some(r) = table_split {
            let s = split(ui, r, true);
            if s.dragged()
                && let Some(p) = s.interact_pointer_pos()
            {
                self.prefs.map_ratio = ((area.bottom() - p.y) / h).clamp(0.1, 0.85);
            }
            if s.drag_stopped() {
                self.workers.save(&self.prefs);
            }
        }
    }

    fn table(&mut self, ui: &mut Ui, r: Rect, data: &Data) {
        let p = Colors::of(ui);
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let mut at = x + 8.;
        for (view, title, wide) in [
            (View::Tree, "Tree", 54.),
            (View::Files, "Largest files", 101.),
            (View::Folders, "Largest folders", 121.),
        ] {
            let hit = button(
                ui,
                slot(at, y, wide, 41.),
                ("tab", title),
                "",
                title,
                "",
                Kind::Tab(self.query.view == view),
            );
            if hit.clicked() {
                self.query.view = view;
                if view == View::Folders {
                    self.query.extension = None;
                }
                self.query.ascending = false;
                self.query.column = Column::Size;
                self.scroll_to = Some(self.selected);
                self.update_view(true);
            }
            at += wide + 1.;
        }
        let mode = slot(r.right() - 158., y + 6., 146., 29.);
        if let Some(metric) = segments(
            ui,
            mode,
            "metric",
            self.prefs.metric,
            &[
                (
                    Metric::Logical,
                    Metric::Logical.label(),
                    "Count each file’s logical length",
                ),
                (
                    Metric::Allocated,
                    Metric::Allocated.label(),
                    "Count allocated space once per file identity",
                ),
            ],
        ) {
            self.metric(metric);
        }
        let mut top = y + 41.;
        if self.query.filtered() {
            let strip = slot(x, top, w, 32.);
            ui.painter()
                .rect_filled(strip, 0., blend(p.paper, p.selected, 0.52));
            let mut details = vec![];
            if let Some(ref ext) = self.query.extension {
                details.push(if ext.is_empty() {
                    "No extension".into()
                } else {
                    format!(".{ext}")
                });
            }
            if self.query.minimum > 0 {
                details.push(format!("≥ {}", self.prefs.bytes(self.query.minimum)));
            }
            let count = data.list.rows.len();
            details.push(if self.requested.is_some() || self.delay.is_some() {
                "Updating…".into()
            } else {
                format!(
                    "{} {}",
                    number(count as u64),
                    if count == 1 { "match" } else { "matches" }
                )
            });
            glyph(ui, pos2(x + 24., top + 16.), icon::FUNNEL, 15., p.accent);
            let summary = details.join("   ·   ");
            let bounds = slot(x + 41., top, w - 156., 32.);
            ui.interact(bounds, ui.scope_id().with("filter summary"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, &summary));
            label(ui, bounds, summary, bold(12.5), p.accent, Align::Min);
            if button(
                ui,
                slot(r.right() - 103., top + 2., 92., 28.),
                "clear filter",
                icon::X,
                "Clear",
                "Clear filters (Esc)",
                Kind::Plain,
            )
            .clicked()
            {
                self.clear();
            }
            top += 32.;
        }
        let header = slot(x, top, w, 27.);
        ui.painter().rect_filled(header, 0., p.base);
        hline(ui, x, r.right(), header.bottom(), p.line);
        let cols = Columns::new(r, self.query.view != View::Files);
        for (col, title) in [
            (Column::Name, "Name"),
            (Column::Size, "Size"),
            (Column::Files, "Files"),
            (Column::Modified, "Modified"),
            (Column::Size, "Share"),
        ] {
            let cell = if title == "Share" {
                cols.share_rect(header)
            } else {
                cols.slice(header, col)
            };
            let active = col == self.query.column && title != "Share";
            if sort_header(
                ui,
                cell,
                title,
                false,
                active.then_some(self.query.ascending),
            ) {
                self.query.sort(col);
                self.scroll_to = Some(self.selected);
                self.update_view(true);
            }
        }
        let main = slot(
            x,
            header.bottom(),
            w,
            (r.bottom() - header.bottom()).max(0.),
        );
        let mut rows = child(ui, "listing", main);
        rows.spacing_mut().item_spacing.y = 0.;
        let height = self.row_height();
        let mut scroll = ScrollArea::vertical()
            .id_salt("tree scroll")
            .auto_shrink([false, false]);
        if self.requested.is_none() {
            if self.scroll_top {
                scroll = scroll.vertical_scroll_offset(0.);
                self.scroll_top = false;
            }
            if let Some(id) = self.scroll_to.take()
                && let Some(at) = data.list.position(id)
            {
                scroll = scroll.vertical_scroll_offset(
                    ((at as f32 + 0.5) * height - main.height() * 0.5).max(0.),
                );
            }
        }
        if data.list.rows.is_empty() {
            let msg = empty_message(data);
            rows.interact(main, rows.scope_id().with("empty list"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, msg));
            label(&rows, main, msg, regular(14.), p.dim, Align::Center);
        } else {
            scroll.show_rows(&mut rows, height, data.list.rows.len(), |ui, range| {
                for row in range {
                    let (rect, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
                    self.item(ui, rect, data, cols, row);
                }
            });
        }
    }

    fn item(&mut self, ui: &mut Ui, r: Rect, data: &Data, cols: Columns, row: usize) {
        let p = Colors::of(ui);
        let index = &data.index;
        let tree = &index.tree;
        let id = data.list.rows[row];
        let node = tree[id];
        let selected = id == self.selected;
        let name = display_name(&tree.name(id));
        let q = &data.list.query;
        let size = self.prefs.bytes(index.size(id));
        let share = index.share(id);
        let hot = ui.interact(r, ui.scope_id().with(("node", id)), Sense::click());
        hot.widget_info(|| {
            WidgetInfo::selected(
                ITEM_ROLE,
                true,
                selected,
                format!(
                    "{name}, {}, {size}, {}",
                    if node.is_dir() { "folder" } else { "file" },
                    percent(share)
                ),
            )
        });
        let mut name_rect = cols.slice(r, Column::Name);
        let depth = (data.list.depth(row) as f32 * 17.).min((name_rect.width() - 93.).max(0.));
        let caret = slot(name_rect.left() + depth - 5., r.top(), 21., r.height());
        let expands = node.is_dir() && !node.children().is_empty() && q.nested();
        let on_caret = expands
            && hot
                .interact_pointer_pos()
                .is_some_and(|point| caret.contains(point));
        if hot.secondary_clicked() {
            self.selected = id;
        }
        if hot.clicked() {
            self.select(id, false);
            if on_caret {
                self.toggle(id);
            } else if hot.double_clicked() {
                if node.is_dir() {
                    self.navigate(id, true);
                } else {
                    self.reveal(id);
                }
            }
        }
        if hot.hovered() {
            self.row_hover = Some(id);
        }
        if selected || hot.hovered() || Some(id) == self.hover {
            highlight(ui, r, if selected { p.selected } else { p.hover });
            if selected && !cfg!(target_os = "macos") {
                ui.painter()
                    .rect_filled(slot(r.left(), r.top(), 3., r.height()), 0., p.accent);
            }
        } else if row % 2 == 1 {
            ui.painter()
                .rect_filled(r, 0., blend(p.paper, p.base, 0.44));
        }
        let expanded = q.expanded.contains(&id);
        if expands {
            if hot.hovered() && ui.rect_contains_pointer(caret) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            glyph(
                ui,
                caret.center(),
                if expanded {
                    icon::CARET_DOWN
                } else {
                    icon::CARET_RIGHT
                },
                13.,
                p.dim,
            );
        }
        let mark = pos2(
            if q.nested() {
                caret.right() + 12.
            } else {
                name_rect.left() + 10.
            },
            r.center().y,
        );
        if node.is_dir() {
            folder(ui, mark, expanded && q.nested());
        } else if let Some(ty) = index.file_type(id) {
            let color = if p.dark {
                type_color(ty)
            } else {
                blend(type_color(ty), rgb(0x0f2244), 0.25)
            };
            glyph(ui, mark, type_icon(ty), 17., color);
        }
        name_rect.min.x = mark.x + 16.;
        let flag = if node.partial() {
            Some((icon::WARNING_CIRCLE, p.warn))
        } else if node.is_linked() {
            Some((icon::LINK, p.dim))
        } else if node.estimated() {
            Some((icon::INFO, p.dim))
        } else {
            None
        };
        if let Some((icon, color)) = flag {
            name_rect.max.x -= 18.;
            glyph(
                ui,
                pos2(name_rect.right() + 8., r.center().y),
                icon,
                15.,
                color,
            );
        }
        if !q.nested() && node.parent() != index.scope {
            let title_width = ui
                .painter()
                .layout_no_wrap(name.clone(), regular(13.5), p.ink)
                .size()
                .x;
            if name_rect.width() - title_width > 76. {
                let mut path = name_rect;
                path.min.x += title_width + 13.;
                label(
                    ui,
                    path,
                    {
                        let parent = tree.path(node.parent());
                        let relative = parent
                            .strip_prefix(tree.path(index.scope))
                            .unwrap_or(&parent);
                        display_name(&UserPath(relative).to_string())
                    },
                    regular(12.),
                    p.dim,
                    Align::Min,
                );
            }
        }
        label(ui, name_rect, name, regular(13.5), p.ink, Align::Min);
        label(
            ui,
            cols.slice(r, Column::Size),
            size,
            if selected { bold(13.) } else { regular(13.) },
            p.ink,
            Align::Max,
        );
        let percent_cell = cols.share_rect(r);
        if percent_cell.width() > 88. {
            let bar = slot(
                percent_cell.left(),
                r.center().y - 2.5,
                percent_cell.width() - 61.,
                5.,
            );
            let color = index.file_type(id).map(type_color).unwrap_or(if p.dark {
                rgb(0x83b8e1)
            } else {
                rgb(0x487ea6)
            });
            ui.painter().rect_filled(
                bar,
                1.,
                if selected {
                    blend(p.selected, p.paper, 0.7)
                } else {
                    p.line
                },
            );
            let fill = if share > 0. {
                (bar.width() * share as f32).max(1.)
            } else {
                0.
            };
            ui.painter()
                .rect_filled(slot(bar.left(), bar.top(), fill, bar.height()), 1., color);
        }
        label(
            ui,
            percent_cell,
            percent(share),
            regular(13.),
            p.ink,
            Align::Max,
        );
        if node.is_dir() {
            label(
                ui,
                cols.slice(r, Column::Files),
                number(node.files()),
                regular(13.),
                p.dim,
                Align::Max,
            );
        }
        if cols.modified != cols.end {
            label(
                ui,
                cols.slice(r, Column::Modified),
                self.format_date(node.modified()),
                regular(12.5),
                p.dim,
                Align::Max,
            );
        }
        focus(ui, &hot);
        self.context(&hot, id, data);
        if !hot.context_menu_opened() {
            hot.on_hover_ui_at_pointer(|ui| self.hover_card(ui, index, id));
        }
    }

    pub(super) fn hover_card(&self, ui: &mut Ui, index: &Index, id: Item) {
        let node = index.tree[id];
        let p = Colors::of(ui);
        ui.set_max_width(410.);
        ui.label(RichText::new(display_name(&index.tree.name(id))).font(bold(14.)));
        ui.label(
            RichText::new(display_name(&UserPath(&index.tree.path(id)).to_string()))
                .size(12.)
                .color(p.dim),
        )
        .on_hover_cursor(CursorIcon::Default);
        ui.separator();
        ui.label(format!(
            "{} logical   ·   {} on disk   ·   {} of folder",
            self.prefs.bytes(node.size(Metric::Logical)),
            self.prefs.bytes(node.size(Metric::Allocated)),
            percent(index.share(id))
        ));
        if node.is_dir() {
            ui.label(format!(
                "{}   ·   {}",
                count_label(node.files(), "file"),
                count_label(node.folders(), "folder")
            ));
        } else if let Some(ty) = index.file_type(id) {
            ui.label(format!("{}   ·   {}", ty.category.label(), ty.label()));
        }
        if node.is_alias() {
            ui.label("Shared allocation counted at another hard link.");
        } else if node.is_linked() {
            ui.label("Allocation shared with another name.");
        }
        if node.estimated() {
            ui.label("Some on-disk sizes use logical bytes.");
        }
        if node.partial() {
            ui.colored_label(p.warn, "Some items were skipped. See scan details.");
        }
    }

    fn types(&mut self, ui: &mut Ui, r: Rect, data: &Data) {
        let p = Colors::of(ui);
        let index = &data.index;
        let (x, y, w) = (r.left(), r.top(), r.width());
        let end = r.right() - 17.;
        let percent_x = if w > 321. { end - 64. } else { end };
        let size_x = percent_x - 81.;
        let count_x = if w > 275. { size_x - 61. } else { size_x };
        let title = slot(x + 16., y, w - 85., 41.);
        label(ui, title, "File types", bold(13.), p.ink, Align::Min);
        if self.query.extension.is_some() {
            if button(
                ui,
                slot(end - 80., y + 6., 84., 29.),
                "types reset",
                "",
                "Clear type",
                "Show all file types",
                Kind::Plain,
            )
            .clicked()
            {
                self.query.extension = None;
                self.update_view(true);
            }
        } else {
            label(
                ui,
                slot(x + 102., y, end - x - 102., 41.),
                count_label(index.types.len() as u64, "extension"),
                regular(12.5),
                p.dim,
                Align::Max,
            );
        }
        let hdr = slot(x, y + 41., w, 27.);
        ui.painter().rect_filled(hdr, 0., p.base);
        hline(ui, x, r.right(), hdr.bottom(), p.line);
        for (l, right, title, col) in [
            (x + 16., count_x, "Extension", TypeColumn::Extension),
            (count_x, size_x, "Files", TypeColumn::Files),
            (size_x, percent_x, "Size", TypeColumn::Size),
            (percent_x, end, "Share", TypeColumn::Size),
        ] {
            let cell = slot(l, hdr.top(), right - l, hdr.height());
            let active = self.query.type_column == col && title != "Share";
            if sort_header(
                ui,
                cell,
                title,
                true,
                active.then_some(self.query.type_ascending),
            ) {
                self.query.sort_types(col);
                self.last_type_selection = None;
                self.type_jump = Some(0);
                self.update_view(false);
            }
        }
        let bound = slot(x, hdr.bottom(), w, r.bottom() - hdr.bottom());
        let mut body = child(ui, "extensions", bound);
        body.spacing_mut().item_spacing.y = 0.;
        let height = self.row_height();
        let selected = index.file_type(self.selected);
        if index.types.is_empty() {
            label(&body, bound, "No files", regular(13.), p.dim, Align::Center);
        }
        let mut scroll = ScrollArea::vertical()
            .id_salt("types")
            .auto_shrink([false, false]);
        if self.last_type_selection != Some(self.selected) && self.requested.is_none() {
            self.last_type_selection = Some(self.selected);
            if let Some(pos) = data.list.type_row(index, self.selected) {
                self.type_jump = Some(pos);
            }
        }
        if self.requested.is_none()
            && let Some(pos) = self.type_jump.take()
            && (!self.visible_types.contains(&pos) || pos == 0)
        {
            scroll = scroll.vertical_scroll_offset(
                ((pos as f32 + 0.5) * height - bound.height() / 2.).max(0.),
            );
        }
        let order = data.list.type_order(index);
        scroll.show_rows(&mut body, height, order.len(), |ui, range| {
            self.visible_types = range.clone();
            for row in range {
                let kind = order[row];
                let ty = &index.types[kind];
                let (area, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
                let resp = ui
                    .interact(area, ui.scope_id().with(("ext", kind)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let active = self.query.extension.as_ref() == Some(&ty.extension);
                let related = selected.is_some_and(|selected| std::ptr::eq(selected, ty));
                resp.widget_info(|| {
                    WidgetInfo::selected(
                        ITEM_ROLE,
                        true,
                        active,
                        format!(
                            "{}, {}, {}",
                            ty.label(),
                            count_label(ty.count, "file"),
                            self.prefs.bytes(ty.bytes)
                        ),
                    )
                });
                if active || related || resp.hovered() {
                    highlight(
                        ui,
                        area,
                        if active || related {
                            p.selected
                        } else {
                            p.hover
                        },
                    );
                } else if row % 2 == 1 {
                    ui.painter()
                        .rect_filled(area, 0., blend(p.paper, p.base, 0.44));
                }
                ui.painter().rect_filled(
                    slot(x + 16., area.center().y - 5., 10., 10.),
                    1.,
                    type_color(ty),
                );
                let cell = |l: f32, right: f32| slot(l, area.top(), (right - l).max(0.), height);
                label(
                    ui,
                    cell(x + 36., count_x - 2.),
                    ty.label(),
                    regular(13.),
                    p.ink,
                    Align::Min,
                );
                if count_x != size_x {
                    label(
                        ui,
                        cell(count_x, size_x),
                        number(ty.count),
                        regular(12.5),
                        p.dim,
                        Align::Max,
                    );
                }
                label(
                    ui,
                    cell(size_x, percent_x),
                    self.prefs.bytes(ty.bytes),
                    if active || related {
                        bold(13.)
                    } else {
                        regular(13.)
                    },
                    p.ink,
                    Align::Max,
                );
                if percent_x != end {
                    label(
                        ui,
                        cell(percent_x, end),
                        percent(ty.bytes as f64 / index.size(index.scope).max(1) as f64),
                        regular(12.5),
                        p.dim,
                        Align::Max,
                    );
                }
                focus(ui, &resp);
                if resp.clicked() {
                    self.filter_type(&ty.extension, index.scope);
                }
                resp.on_hover_text(format!(
                    "{}  ·  {}  ·  Click to filter",
                    ty.label(),
                    ty.category.label()
                ));
            }
        });
    }

    pub(super) fn status(&mut self, ui: &Ui, r: Rect, data: &Data) {
        let p = Colors::of(ui);
        let tree = &data.index.tree;
        let scope = data.index.scope;
        let total = tree[scope];
        let selected = self.hover.unwrap_or(self.selected);
        let y = r.top();
        ui.painter().rect_filled(r, 0., p.base);
        hline(ui, r.left(), r.right(), y, p.edge);
        let mut x = r.left() + 14.;
        let issue = tree.omissions().total();
        let text = if issue > 0 {
            format!("{} skipped", number(issue))
        } else if self.requested.is_some() {
            "Updating…".into()
        } else {
            "Scan details".into()
        };
        let w = ui
            .painter()
            .layout_no_wrap(text.clone(), regular(12.), p.dim)
            .size()
            .x
            + 29.;
        let detail = slot(x - 4., y + 2., w, 26.);
        let response = ui
            .interact(detail, ui.scope_id().with("scan details"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            let title = if issue > 0 {
                format!("Scan details, {text}")
            } else {
                "Scan details".to_owned()
            };
            WidgetInfo::labeled(Role::Button, true, title)
        });
        if response.clicked() {
            self.dialog = Some(Dialog::Issues);
        }
        if response.hovered() {
            ui.painter().rect_filled(detail, 4., p.hover);
        }
        focus(ui, &response);
        response.on_hover_text(format!(
            "Scan details and skipped items  ·  {}",
            scan_time(self.elapsed)
        ));
        glyph(
            ui,
            pos2(x + 6., r.center().y),
            if issue == 0 {
                icon::CHECK_CIRCLE
            } else {
                icon::WARNING_CIRCLE
            },
            16.,
            if issue == 0 { p.green } else { p.warn },
        );
        label(
            ui,
            slot(x + 19., y, w - 21., r.height()),
            text,
            regular(12.),
            if issue == 0 { p.dim } else { p.warn },
            Align::Min,
        );
        x += w + 8.;
        vline(ui, x, y + 8., r.bottom() - 8., p.edge);
        x += 12.;
        let stats = format!(
            "{}   ·   {}   ·   {} {}   ·   Scan time {}",
            count_label(total.files(), "file"),
            count_label(total.folders(), "folder"),
            self.prefs.bytes(data.index.size(scope)),
            data.index.metric.label().to_lowercase(),
            scan_time(self.elapsed)
        );
        let sw = ui
            .painter()
            .layout_no_wrap(stats.clone(), regular(12.), p.dim)
            .size()
            .x
            + 8.;
        let right = r.right() - 16.;
        let stats_rect = slot(right - sw, y, sw, r.height());
        ui.interact(
            stats_rect,
            ui.scope_id().with("scan statistics"),
            Sense::hover(),
        )
        .widget_info(|| WidgetInfo::labeled(Role::Label, true, &stats));
        label(ui, stats_rect, stats, regular(12.), p.dim, Align::Max);
        let name = if selected == scope {
            let other = match data.index.metric {
                Metric::Logical => Metric::Allocated,
                Metric::Allocated => Metric::Logical,
            };
            format!(
                "{} {}",
                self.prefs.bytes(total.size(other)),
                other.label().to_lowercase()
            )
        } else {
            format!(
                "{}   ·   {}   ·   {}",
                display_name(&tree.name(selected)),
                self.prefs.bytes(data.index.size(selected)),
                percent(data.index.share(selected))
            )
        };
        label(
            ui,
            slot(x, y, right - sw - x - 12., r.height()),
            name,
            regular(12.),
            p.dim,
            Align::Min,
        );
    }
}
