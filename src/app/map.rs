use super::*;
use diskglint_engine::Index;
use std::sync::Weak;

#[derive(Debug, Clone, Copy)]
struct Tile {
    rect: Rect,
    id: Item,
    header: bool,
    more: usize,
    bytes: u64,
    color: Color32,
}

#[derive(Default)]
pub(super) struct Treemap {
    tiles: Vec<Tile>,
    index: Weak<Index>,
    area: Option<Rect>,
    wheel: Option<Instant>,
    menu: Option<Item>,
}

#[derive(Clone, Copy)]
struct Part {
    id: Item,
    bytes: u64,
    more: usize,
}
const HEAD: f32 = 20.;

fn weight(size: u64, unit: f64) -> f64 {
    size as f64 * unit
}

/// Squarified treemap. Grow the current strip while its worst aspect ratio
/// improves. Work in f64 until the last step to avoid gaps at very large sizes.
fn pack(parts: &[Part], mut rect: Rect, total: u64, mut place: impl FnMut(Part, Rect)) {
    if parts.is_empty() || total == 0 || !rect.is_positive() {
        return;
    }
    let scale = rect.area() as f64 / total as f64;
    let mut offset = 0;
    while offset < parts.len() && rect.is_positive() {
        let along_y = rect.width() >= rect.height();
        let side = rect.width().min(rect.height()) as f64;
        let mut sum = 0.;
        let mut largest = 0f64;
        let mut smallest = f64::INFINITY;
        let mut worst = f64::INFINITY;
        let mut end = offset;
        while end < parts.len() {
            let area = weight(parts[end].bytes, scale);
            let hi = largest.max(area);
            let lo = smallest.min(area);
            let next = sum + area;
            let ratio = (side * side * hi / (next * next)).max(next * next / (side * side * lo));
            if ratio > worst && end > offset {
                break;
            }
            worst = ratio;
            largest = hi;
            smallest = lo;
            sum = next;
            end += 1;
        }
        let length = if along_y { rect.width() } else { rect.height() };
        let thickness = if end == parts.len() {
            length
        } else {
            ((sum / side) as f32).min(length)
        };
        let mut used = 0.;
        for (i, part) in parts[offset..end].iter().enumerate() {
            let from = used;
            used += weight(part.bytes, scale);
            let a = side * from / sum;
            let b = if i + 1 == end - offset {
                side
            } else {
                side * used / sum
            };
            let item = if along_y {
                slot(
                    rect.left(),
                    rect.top() + a as f32,
                    thickness,
                    (b - a) as f32,
                )
            } else {
                slot(
                    rect.left() + a as f32,
                    rect.top(),
                    (b - a) as f32,
                    thickness,
                )
            };
            place(*part, item.intersect(rect));
        }
        if along_y {
            rect.min.x += thickness;
        } else {
            rect.min.y += thickness;
        }
        offset = end;
    }
}

fn representative(index: &Index, mut id: Item, p: Colors) -> Color32 {
    for _ in 0..24 {
        if let Some(ty) = index.file_type(id) {
            return type_color(ty);
        }
        if let Some(first) = index.children(id).first() {
            id = *first;
        } else {
            break;
        }
    }
    blend(p.dim, p.paper, 0.25)
}

impl Treemap {
    fn prepare(&mut self, index: &Arc<Index>, area: Rect, p: Colors) {
        if self.area == Some(area) && self.index.ptr_eq(&Arc::downgrade(index)) {
            return;
        }
        self.tiles.clear();
        self.index = Arc::downgrade(index);
        self.area = Some(area);
        self.layout(index, index.scope, area, 0, p);
    }
    fn layout(&mut self, index: &Index, folder: Item, bounds: Rect, depth: u8, p: Colors) {
        let total = index.size(folder);
        if total == 0 || !bounds.is_positive() {
            return;
        }
        let sorted = index.children(folder);
        let nonzero = sorted.partition_point(|&id| index.size(id) > 0);
        let mut entries = Vec::new();
        let mut remaining = total;
        let unit = bounds.area() as f64 / total as f64;
        for (i, &id) in sorted[..nonzero].iter().enumerate() {
            let bytes = index.size(id);
            if i >= 4096 || (weight(bytes, unit) < 32. && nonzero - i > 1) {
                if remaining > 0 {
                    entries.push(Part {
                        id: folder,
                        more: nonzero - i,
                        bytes: remaining,
                    });
                }
                break;
            }
            entries.push(Part { id, bytes, more: 0 });
            remaining = remaining.saturating_sub(bytes);
        }
        // The aggregate can be larger than the final individual file.
        if entries.last().is_some_and(|e| e.more > 0) {
            entries.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.bytes));
        }
        pack(&entries, bounds, total, |part, rect| {
            let id = part.id;
            let header = part.more == 0
                && index.tree[id].is_dir()
                && depth < 7
                && rect.width() > 78.
                && rect.height() > 52.
                && rect.area() > 5800.;
            let color = if part.more > 0 {
                rgb(0x9caec5)
            } else {
                representative(index, id, p)
            };
            self.tiles.push(Tile {
                rect,
                id,
                header,
                more: part.more,
                bytes: part.bytes,
                color,
            });
            if header {
                let inside = slot(
                    rect.left() + 2.,
                    rect.top() + HEAD,
                    rect.width() - 4.,
                    rect.height() - HEAD - 2.,
                );
                self.layout(index, id, inside, depth + 1, p);
            }
        });
    }
}

// Keep the same hue as the extension swatch, but give text a stable
// light or dark surface. There is no extra quantity encoded in shading.
fn tile_colors(base: Color32, dark: bool) -> (Color32, Color32) {
    if dark {
        (blend(base, rgb(0x101620), 0.42), rgb(0xf8fbff))
    } else {
        (blend(base, Color32::WHITE, 0.33), rgb(0x101921))
    }
}

impl App {
    pub(super) fn treemap(&mut self, ui: &mut Ui, r: Rect, data: &Data) {
        let p = Colors::of(ui);
        let index = &data.index;
        let tree = &index.tree;
        let (x, y, w) = (r.left(), r.top(), r.width());
        let title = slot(x, y, w, 41.);
        let end = r.right() - 48.;
        let area = slot(x + 6., title.bottom(), w - 12., r.height() - 47.);
        // If even the largest file is smaller than a useful tile, switch
        // to the extension overview instead of painting one giant remainder.
        let tiny = index.children(index.scope).first().is_some_and(|&id| {
            index.share(id) * f64::from(area.area()) < 32. && index.size(index.scope) > 0
        });
        let types = self.prefs.map_types || tiny;
        let modes = slot(x + 12., y + 6., 158., 29.);
        if tiny {
            label(ui, modes, "By type", bold(13.), p.ink, Align::Min);
            label(
                ui,
                slot(x + 78., y, w - 134., 41.),
                "Files are too small to draw separately",
                regular(12.),
                p.dim,
                Align::Min,
            );
        } else {
            if let Some(by_type) = segments(
                ui,
                modes,
                "grouping",
                types,
                &[
                    (false, "By folder", "Double-click a folder to zoom"),
                    (true, "By type", "Click an extension to filter the list"),
                ],
            ) {
                self.prefs.map_types = by_type;
                self.workers.save(&self.prefs);
            }
            let left = modes.right() + 16.;
            vline(ui, left, y + 11., y + 30., p.edge);
            let show_item = self.selected != index.scope && self.requested.is_none();
            let target = if show_item {
                self.selected
            } else {
                index.scope
            };
            let parent = tree[target].parent();
            let name = if show_item && parent != index.scope {
                format!(
                    "{}  /  {}",
                    display_name(&tree.name(parent)),
                    display_name(&tree.name(target))
                )
            } else {
                display_name(&tree.name(target))
            };
            let mid = title.center().y;
            if let Some(ty) = index.file_type(target) {
                ui.painter()
                    .rect_filled(slot(left + 16., mid - 5., 10., 10.), 1., type_color(ty));
            } else {
                glyph(ui, pos2(left + 21., mid), icon::FOLDER, 16., p.dim);
            }
            let text = slot(left + 34., y, end - left - 190., 41.);
            label(ui, text, &name, regular(13.), p.ink, Align::Min);
            ui.interact(text, ui.scope_id().with("map item"), Sense::hover())
                .on_hover_ui(|ui| {
                    ui.label(display_name(&UserPath(&tree.path(target)).to_string()));
                });
            if show_item
                && button(
                    ui,
                    slot(end - 144., y + 5., 144., 31.),
                    "reveal selection",
                    icon::FOLDER_OPEN,
                    native::MANAGER,
                    "Reveal the selected item",
                    Kind::Plain,
                )
                .clicked()
            {
                self.reveal(target);
            }
        }
        if button(
            ui,
            slot(end + 4., y + 5., 31., 29.),
            "expand map",
            if self.map_max {
                icon::CORNERS_IN
            } else {
                icon::CORNERS_OUT
            },
            "",
            if self.map_max {
                "Restore panels (Esc)"
            } else {
                "Expand treemap"
            },
            Kind::Plain,
        )
        .clicked()
        {
            self.map_max = !self.map_max;
        }
        if index.size(index.scope) == 0 {
            let text = if index.metric == Metric::Allocated
                && tree[index.scope].size(Metric::Logical) > 0
            {
                "No allocated bytes here. Switch to Logical to see file lengths."
            } else {
                "There are no non-empty files to map."
            };
            label(ui, area, text, regular(13.5), p.dim, Align::Center);
            return;
        }
        if types {
            self.type_map(ui, area, data);
            return;
        }
        self.map.prepare(index, area, p);
        let mut response = ui.interact(area, ui.scope_id().with("treemap"), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                "Treemap. Use the tree for keyboard navigation.",
            )
        });
        let under = response
            .hover_pos()
            .and_then(|at| self.map.tiles.iter().rev().find(|t| t.rect.contains(at)))
            .copied();
        if let Some(tile) = under {
            self.map_hover = Some(tile.id);
            response = response.on_hover_cursor(CursorIcon::PointingHand);
            // A remainder is a visual group, never a target for a file action.
            if response.secondary_clicked() {
                self.map.menu = (tile.more == 0).then_some(tile.id);
                if tile.more == 0 {
                    self.select(tile.id, true);
                }
            }
            if response.clicked() {
                self.select(tile.id, true);
                if response.double_clicked() {
                    let zoom = if tree[tile.id].is_dir() {
                        tile.id
                    } else {
                        tree[tile.id].parent()
                    };
                    if zoom != index.scope {
                        self.navigate(zoom, true);
                    } else if !tree[tile.id].is_dir() {
                        self.reveal(tile.id);
                    } else {
                        self.map_max = false;
                    }
                }
            }
            let wheel = ui.input(|i| {
                i.events
                    .iter()
                    .find_map(|event| match event {
                        egui::Event::MouseWheel {
                            delta, modifiers, ..
                        } if !modifiers.command => Some(delta.y),
                        _ => None,
                    })
                    .unwrap_or(0.)
            });
            if wheel != 0.
                && self
                    .map
                    .wheel
                    .is_none_or(|last| last.elapsed() > Duration::from_millis(320))
            {
                self.map.wheel = Some(Instant::now());
                if wheel > 0. {
                    let zoom = if tree[tile.id].is_dir() {
                        tile.id
                    } else {
                        tree[tile.id].parent()
                    };
                    if zoom != index.scope {
                        self.navigate(zoom, true);
                    }
                } else {
                    self.up();
                }
            }
        }
        let mut selected = None;
        let mut hovered = None;
        let mut best = None;
        let lineage = tree.lineage(self.selected);
        let background = p.paper;
        ui.painter().rect_filled(area, 1., background);
        for tile in &self.map.tiles {
            let bounds = tile.rect.shrink(0.55);
            if !bounds.is_positive() {
                continue;
            }
            let id = tile.id;
            let active = data.list.highlighted(id);
            if tile.more == 0 && lineage.contains(&id) {
                best = Some(bounds);
            }
            if id == self.selected && id != index.scope && tile.more == 0 {
                selected = Some(bounds);
            }
            if under.is_some_and(|t| t.rect == tile.rect)
                || self.row_hover == Some(id)
                || (under.is_none() && self.hover == Some(id) && tile.more == 0)
            {
                hovered = Some(bounds);
            }
            let strip = tile.header;
            let (mut color, ink) = if strip {
                (
                    blend(p.paper, tile.color, if p.dark { 0.14 } else { 0.12 }),
                    p.ink,
                )
            } else {
                tile_colors(tile.color, p.dark)
            };
            if !active {
                color = blend(p.paper, color, 0.20);
            }
            ui.painter().rect_filled(bounds, 0., color);
            if bounds.width() < 56. || bounds.height() < 17. || !active {
                continue;
            }
            let title = if tile.more > 0 {
                format!("{} smaller items", number(tile.more as u64))
            } else {
                display_name(&tree.name(id))
            };
            let size = self.prefs.bytes(tile.bytes);
            let is_folder = tree[id].is_dir() && tile.more == 0;
            if strip {
                let bar = slot(
                    bounds.left() + 7.,
                    bounds.top(),
                    bounds.width() - 14.,
                    HEAD - 1.,
                );
                glyph(
                    ui,
                    pos2(bar.left() + 6., bar.center().y - 0.5),
                    icon::FOLDER,
                    13.,
                    ink,
                );
                let right = if bar.width() > 156. { 58. } else { 0. };
                label(
                    ui,
                    slot(
                        bar.left() + 18.,
                        bar.top(),
                        bar.width() - 18. - right,
                        bar.height(),
                    ),
                    title,
                    bold(11.8),
                    ink,
                    Align::Min,
                );
                if right > 0. {
                    label(
                        ui,
                        slot(bar.right() - right, bar.top(), right, bar.height()),
                        size,
                        regular(11.3),
                        ink,
                        Align::Max,
                    );
                }
            } else {
                let big = bounds.width() > 131. && bounds.height() > 65.;
                let font = if big { bold(13.) } else { regular(12.) };
                let inset = if big { 9. } else { 5. };
                let row = slot(
                    bounds.left() + inset,
                    bounds.top() + if big { 6. } else { 1. },
                    bounds.width() - 2. * inset,
                    18.,
                );
                let mut text = row;
                if is_folder {
                    glyph(
                        ui,
                        pos2(row.left() + 6., row.center().y),
                        icon::FOLDER,
                        13.,
                        ink,
                    );
                    text.min.x += 16.;
                }
                let fits = |s: &str| {
                    ui.painter()
                        .layout_no_wrap(s.to_string(), font.clone(), ink)
                        .size()
                        .x
                        <= text.width()
                };
                let stem = if is_folder || tile.more > 0 {
                    title.as_str()
                } else {
                    title.rsplit_once('.').map_or(title.as_str(), |(name, _)| {
                        if name.is_empty() {
                            title.as_str()
                        } else {
                            name
                        }
                    })
                };
                let mut lines = 1.;
                if fits(&title) {
                    label(ui, text, title, font.clone(), ink, Align::Min);
                } else if fits(stem) || text.width() > 140. {
                    label(ui, text, stem, font.clone(), ink, Align::Min);
                } else if bounds.height() > 59.
                    && let Some((a, b)) = stem.split_once(' ')
                    && fits(a)
                    && fits(b)
                {
                    label(ui, text, a, font.clone(), ink, Align::Min);
                    label(
                        ui,
                        text.translate(vec2(0., 14.)),
                        b,
                        font.clone(),
                        ink,
                        Align::Min,
                    );
                    lines = 2.;
                } else if text.width() > 78. {
                    label(ui, text, stem, font.clone(), ink, Align::Min);
                } else {
                    let digits = regular(11.);
                    if ui
                        .painter()
                        .layout_no_wrap(size.clone(), digits.clone(), ink)
                        .size()
                        .x
                        <= text.width()
                    {
                        label(ui, text, &size, digits, ink, Align::Min);
                    } else if is_folder && bounds.height() >= 38. {
                        label(
                            ui,
                            row.translate(vec2(0., 16.)),
                            &size,
                            digits,
                            ink,
                            Align::Min,
                        );
                    }
                    continue;
                }
                if bounds.height() > if big { 49. } else { 38. } {
                    label(
                        ui,
                        row.translate(vec2(0., if big { 19. } else { 16. + 14. * (lines - 1.) })),
                        size,
                        regular(if big { 12. } else { 11. }),
                        ink,
                        Align::Min,
                    );
                }
            }
        }
        if self.selected != index.scope
            && let Some(bounds) = selected.or(best)
        {
            ui.painter().rect_stroke(
                bounds,
                2.,
                Stroke::new(3.5, rgb(0x102034)),
                StrokeKind::Inside,
            );
            ui.painter().rect_stroke(
                bounds.shrink(1.),
                1.,
                Stroke::new(1.8, Color32::WHITE),
                StrokeKind::Inside,
            );
        }
        if let Some(bounds) = hovered {
            ui.painter().rect_stroke(
                bounds,
                1.,
                Stroke::new(2., Color32::WHITE),
                StrokeKind::Inside,
            );
        }
        focus(ui, &response);
        if let Some(id) = self.map.menu {
            self.context(&response, id, data);
        }
        if let Some(tile) = under
            && !response.context_menu_opened()
        {
            response.on_hover_ui_at_pointer(|ui| {
                if tile.more > 0 {
                    ui.label(format!(
                        "{} small items  ·  {}",
                        number(tile.more as u64),
                        self.prefs.bytes(tile.bytes)
                    ));
                    ui.label("Inspect this folder in the tree to see each item.");
                } else {
                    self.hover_card(ui, index, tile.id);
                }
            });
        }
    }
}

impl App {
    /// An aggregate view for very flat directories where individual files are
    /// smaller than a pixel. It doubles as a clickable overview of file types.
    fn type_map(&mut self, ui: &Ui, area: Rect, data: &Data) {
        let index = &data.index;
        let p = Colors::of(ui);
        let total = index.size(index.scope);
        let mut parts = Vec::new();
        let mut rest = total;
        let mut unrepresented = 0;
        let count = index
            .type_order
            .partition_point(|&kind| index.types[kind].bytes > 0);
        for (pos, &slot) in index.type_order[..count].iter().enumerate() {
            let weight = index.types[slot].bytes;
            if pos > 0
                && (pos >= 2048 || weight as f64 * (area.area() as f64) / (total as f64) < 26.)
            {
                unrepresented = count - pos;
                break;
            }
            parts.push(Part {
                id: slot as u32,
                bytes: weight,
                more: 0,
            });
            rest = rest.saturating_sub(weight);
        }
        if rest > 0 && unrepresented > 0 {
            parts.push(Part {
                id: u32::MAX,
                bytes: rest,
                more: unrepresented,
            });
            parts.sort_unstable_by_key(|part| std::cmp::Reverse(part.bytes));
        }
        let response = ui.interact(area, ui.scope_id().with("type chart"), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Group,
                true,
                "File type map. Choose an extension in File types to filter.",
            )
        });
        let mut over = None;
        let mouse = response.hover_pos();
        let selected = index.file_type(self.selected);
        pack(&parts, area, total, |part, rect| {
            let bounds = rect.shrink(0.65);
            if !bounds.is_positive() {
                return;
            }
            let kind = part.id as usize;
            let ty = index.types.get(kind);
            let base = ty.map(type_color).unwrap_or(rgb(0x9cadc0));
            let hot = mouse.is_some_and(|pos| bounds.contains(pos));
            let active = ty.is_none() || data.list.type_highlighted(kind);
            let identified = ty.is_some_and(|t| {
                selected.is_some_and(|s| std::ptr::eq(t, s))
                    || self.query.extension.as_ref() == Some(&t.extension)
            });
            let (color, ink) = tile_colors(base, p.dark);
            ui.painter().rect_filled(
                bounds,
                0.,
                if active {
                    color
                } else {
                    blend(p.paper, color, 0.20)
                },
            );
            if hot {
                over = Some(part);
            }
            if hot || identified {
                ui.painter().rect_stroke(
                    bounds,
                    1.,
                    Stroke::new(2.5, Color32::WHITE),
                    StrokeKind::Inside,
                );
            }
            if !active || bounds.width() < 43. || bounds.height() < 20. {
                return;
            }
            let big = bounds.width() > 128. && bounds.height() > 91.;
            let name = ty.map_or_else(
                || format!("{} other types", number(part.more as u64)),
                |t| t.label(),
            );
            let width = bounds.width() - if big { 24. } else { 12. };
            let name_rect = slot(
                bounds.left() + if big { 12. } else { 6. },
                bounds.top() + if big { 9. } else { 2. },
                width,
                if big { 26. } else { 17. },
            );
            label(
                ui,
                name_rect,
                name,
                bold(if big { 17. } else { 12.5 }),
                ink,
                Align::Min,
            );
            if bounds.height() > 39. && width > 48. {
                let size = if big && width > 140. {
                    format!(
                        "{}  ·  {}",
                        self.prefs.bytes(part.bytes),
                        percent(part.bytes as f64 / total as f64)
                    )
                } else {
                    self.prefs.bytes(part.bytes)
                };
                label(
                    ui,
                    name_rect.translate(vec2(0., name_rect.height())),
                    size,
                    regular(if big { 14. } else { 11. }),
                    ink,
                    Align::Min,
                );
            }
            if let Some(ty) = ty
                && big
            {
                label(
                    ui,
                    slot(name_rect.left(), bounds.bottom() - 32., width, 23.),
                    format!("{} files", number(ty.count)),
                    regular(12.),
                    ink,
                    Align::Min,
                );
            }
        });
        if let Some(part) = over
            && let Some(ty) = index.types.get(part.id as usize)
        {
            if response.clicked() {
                self.type_jump = data.list.type_position(index, part.id as usize);
                self.filter_type(&ty.extension, index.scope);
            }
            response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text_at_pointer(format!(
                    "{}  ·  {} files  ·  {}  ·  {}\nClick to filter",
                    ty.label(),
                    number(ty.count),
                    self.prefs.bytes(ty.bytes),
                    percent(ty.bytes as f64 / total as f64)
                ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_labels_are_legible_for_every_extension_shade() {
        // WCAG 2.2 relative luminance, for opaque sRGB fills only.
        fn luminance(c: Color32) -> f64 {
            let linear = |value: u8| {
                let x = f64::from(value) / 255.;
                if x <= 0.04045 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
        }
        let mut swatches = vec![rgb(0x9caec5), rgb(0x9cadc0)];
        for category in diskglint_engine::Category::ALL {
            // Single-byte keys span all seven buckets in type_color.
            for letter in 'a'..='g' {
                swatches.push(type_color(&diskglint_engine::FileType {
                    category,
                    extension: letter.to_string(),
                    count: 1,
                    bytes: 1,
                }));
            }
        }
        for base in swatches {
            for dark in [true, false] {
                let (fill, ink) = tile_colors(base, dark);
                let (x, y) = (luminance(fill), luminance(ink));
                let ratio = (x.max(y) + 0.05) / (x.min(y) + 0.05);
                assert!(ratio >= 4.5, "{fill:?} with {ink:?} has contrast {ratio}");
            }
        }
    }

    #[test]
    fn layout_covers_area_without_overlap_or_size_drift() {
        let values = [
            1_000_000_000_000u64,
            710_000_000_000,
            32_000_000_000,
            1_000_000_000,
            1_000_000_000,
            1,
        ];
        for (w, h) in [(1000., 350.), (220., 840.), (400., 400.)] {
            let parts: Vec<_> = values
                .iter()
                .enumerate()
                .map(|(i, &bytes)| Part {
                    id: i as u32,
                    bytes,
                    more: 0,
                })
                .collect();
            let parent = slot(11., 19., w, h);
            let total = values.iter().sum();
            let mut placed: Vec<Rect> = vec![];
            pack(&parts, parent, total, |part, rect| {
                assert!(parent.expand(0.01).contains_rect(rect));
                assert!(
                    (f64::from(rect.area())
                        - f64::from(parent.area()) * part.bytes as f64 / total as f64)
                        .abs()
                        < 0.2
                );
                for other in &placed {
                    assert!(!other.shrink(0.01).intersect(rect).is_positive());
                }
                placed.push(rect);
            });
            assert!((placed.iter().map(Rect::area).sum::<f32>() - parent.area()).abs() < 0.5);
        }
    }
}
