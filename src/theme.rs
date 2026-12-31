use crate::preferences::{Appearance, Preferences};
use diskglint_engine::{Category, FileType};
use eframe::egui::{self, *};
pub use egui_phosphor::regular as icon;

pub const CONTROL_RADIUS: f32 = if cfg!(target_os = "macos") { 8. } else { 4. };
pub const PANEL_RADIUS: u8 = if cfg!(target_os = "macos") { 13 } else { 7 };

pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |a: u8, b: u8| (a as f32 * (1. - t) + b as f32 * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub paper: Color32,
    pub base: Color32,
    pub muted: Color32,
    pub ink: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub edge: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub accent: Color32,
    pub action: Color32,
    pub warn: Color32,
    pub red: Color32,
    pub green: Color32,
}

impl Colors {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                paper: rgb(0x202225),
                base: rgb(0x292c30),
                muted: rgb(0x17191c),
                ink: rgb(0xf2f3f5),
                dim: rgb(0xb1b7bf),
                line: rgb(0x35393f),
                edge: rgb(0x474c52),
                hover: rgb(0x30353b),
                selected: rgb(0x24405c),
                accent: rgb(0x8ec8ff),
                action: if cfg!(target_os = "macos") {
                    rgb(0x006bd6)
                } else {
                    rgb(0x1264ad)
                },
                warn: rgb(0xffc974),
                red: rgb(0xff8b91),
                green: rgb(0x59ddbb),
            }
        } else {
            Self {
                dark,
                paper: Color32::WHITE,
                base: rgb(0xf5f6f7),
                muted: rgb(0xe9ebee),
                ink: rgb(0x1b1d20),
                dim: rgb(0x545b64),
                line: rgb(0xe4e6e9),
                edge: rgb(0xcfd3d8),
                hover: rgb(0xedf0f3),
                selected: rgb(0xdcecff),
                accent: rgb(0x075da8),
                action: if cfg!(target_os = "macos") {
                    rgb(0x006bd6)
                } else {
                    rgb(0x0965b3)
                },
                warn: rgb(0x99600d),
                red: rgb(0xc73546),
                green: rgb(0x007e65),
            }
        }
    }
    pub fn of(ui: &Ui) -> Self {
        Self::new(ui.visuals().dark_mode)
    }
}

pub fn category(ty: Category) -> Color32 {
    rgb(match ty {
        Category::Video => 0x5285b9,
        Category::Images => 0x309689,
        Category::Audio => 0x9474b1,
        Category::Documents => 0xcb9a45,
        Category::Archives => 0xc46d56,
        Category::Apps => 0x398eab,
        Category::Code => 0x7f9b51,
        Category::Other => 0x82909c,
    })
}

pub fn type_color(ty: &FileType) -> Color32 {
    let shade = ty
        .extension
        .bytes()
        .fold(0u8, |state, byte| state.wrapping_mul(31).wrapping_add(byte))
        % 7;
    let base = category(ty.category);
    match shade {
        0..=2 => blend(base, rgb(0x10285b), (3 - shade) as f32 * 0.043),
        _ => blend(base, Color32::WHITE, (shade - 3) as f32 * 0.065),
    }
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
pub fn pictogram(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("phosphor".into()))
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        (
            "Inter",
            include_bytes!("../assets/fonts/Inter-Regular.ttf").as_slice(),
        ),
        (
            "Inter Display",
            include_bytes!("../assets/fonts/Inter-SemiBold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
    }
    let base = fonts.families.entry(FontFamily::Proportional).or_default();
    base.insert(0, "Inter".into());
    let mut strong = base.clone();
    strong.insert(0, "Inter Display".into());
    fonts
        .families
        .insert(FontFamily::Name("strong".into()), strong);
    egui_phosphor::add_font_bytes_as_family(
        &mut fonts,
        "phosphor",
        egui_phosphor::bytes::regular::FONT,
    );
    // Inter uses private-use code points too. Resolve icons only through Phosphor.
    fonts
        .families
        .insert(FontFamily::Name("phosphor".into()), vec!["phosphor".into()]);
    ctx.set_fonts(fonts);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let p = Colors::new(theme == egui::Theme::Dark);
        ctx.style_mut_of(theme, |style| {
            style.text_styles.insert(TextStyle::Body, regular(13.5));
            style.text_styles.insert(TextStyle::Small, regular(12.));
            style.text_styles.insert(TextStyle::Button, bold(13.));
            style.text_styles.insert(TextStyle::Heading, bold(20.));
            style.spacing.item_spacing = vec2(7., 6.);
            style.spacing.interact_size = vec2(28., 28.);
            style.spacing.button_padding = vec2(9., 5.);
            let v = &mut style.visuals;
            v.window_fill = p.paper;
            v.panel_fill = p.paper;
            v.window_stroke = Stroke::new(1., p.edge);
            v.window_corner_radius = CornerRadius::same(PANEL_RADIUS);
            v.menu_corner_radius = CornerRadius::same(PANEL_RADIUS);
            v.hyperlink_color = p.accent;
            v.extreme_bg_color = p.base;
            v.selection.bg_fill = p.selected;
            v.selection.stroke = Stroke::new(1., p.accent);
            v.widgets.noninteractive.fg_stroke.color = p.ink;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1., p.line);
            v.widgets.inactive.fg_stroke.color = p.ink;
            v.widgets.inactive.weak_bg_fill = p.muted;
            v.widgets.inactive.bg_fill = p.muted;
            v.widgets.inactive.bg_stroke = Stroke::new(1., p.edge);
            v.widgets.hovered.fg_stroke.color = p.ink;
            v.widgets.hovered.weak_bg_fill = p.hover;
            v.widgets.hovered.bg_fill = p.hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1., p.accent);
            v.widgets.active.bg_fill = p.selected;
            v.widgets.active.weak_bg_fill = p.selected;
            v.widgets.active.fg_stroke.color = p.accent;
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.corner_radius = CornerRadius::same(if cfg!(target_os = "macos") { 8 } else { 5 });
            }
        });
    }
}

pub fn apply(ctx: &Context, prefs: &Preferences) {
    ctx.set_theme(match prefs.appearance {
        Appearance::System => ThemePreference::System,
        Appearance::Light => ThemePreference::Light,
        Appearance::Dark => ThemePreference::Dark,
    });
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            style.animation_time = if prefs.reduced_motion { 0. } else { 0.11 }
        });
    }
}

pub fn slot(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn child(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, rect: Rect) -> Ui {
    let mut area = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    area.set_clip_rect(rect.intersect(ui.clip_rect()));
    area
}
pub fn hline(ui: &Ui, x: f32, end: f32, y: f32, color: Color32) {
    ui.painter().hline(x..=end, y, Stroke::new(1., color));
}
pub fn vline(ui: &Ui, x: f32, top: f32, bottom: f32, color: Color32) {
    ui.painter().vline(x, top..=bottom, Stroke::new(1., color));
}

pub fn display_name(input: &str) -> String {
    input
        .chars()
        .map(|ch| match ch {
            '\r' | '\n' | '\t' => ' ',
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '�',
            _ if ch.is_control() => '�',
            _ => ch,
        })
        .collect()
}

pub fn label(
    ui: &Ui,
    rect: Rect,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
    align: Align,
) {
    if rect.width() < 4. || rect.height() < 4. || !ui.is_rect_visible(rect) {
        return;
    }
    let mut job = text::LayoutJob::single_section(text.into(), TextFormat::simple(font, color));
    job.wrap = text::TextWrapping::truncate_at_width(rect.width());
    job.break_on_newline = false;
    let galley = ui.painter().layout_job(job);
    let pos = Align2([align, Align::Center])
        .anchor_size(
            pos2(
                match align {
                    Align::Min => rect.left(),
                    Align::Center => rect.center().x,
                    Align::Max => rect.right(),
                },
                rect.center().y,
            ),
            galley.size(),
        )
        .min;
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(pos, galley, color);
}
pub fn glyph(ui: &Ui, at: Pos2, text: &str, size: f32, color: Color32) {
    ui.painter().text(
        at - vec2(0., size * 0.08),
        Align2::CENTER_CENTER,
        text,
        pictogram(size),
        color,
    );
}
pub fn folder(ui: &Ui, at: Pos2, open: bool) {
    let p = ui.painter();
    let x = at.x - 8.5;
    let y = at.y - 6.5;
    let (tab, back, paper, front) = if cfg!(target_os = "macos") {
        (
            0x2689ce,
            0x308ed1,
            0xdcf3ff,
            if open { 0x86d5ff } else { 0x55b7ef },
        )
    } else {
        (
            0xd78c1b,
            0xe6a130,
            0xffefca,
            if open { 0xffd475 } else { 0xffc451 },
        )
    };
    p.rect_filled(slot(x, y, 7.5, 5.), 1.3, rgb(tab));
    p.rect_filled(slot(x, y + 2., 16.5, 11.5), 1.6, rgb(back));
    if open {
        p.rect_filled(slot(x + 1.5, y + 3., 13.5, 7.), 1., rgb(paper));
    }
    p.rect_filled(
        slot(
            x,
            y + if open { 5. } else { 3.5 },
            if open { 18. } else { 16.5 },
            if open { 8.5 } else { 10. },
        ),
        1.6,
        rgb(front),
    );
}
pub fn focus(ui: &Ui, r: &Response) {
    if r.has_focus() {
        ui.painter().rect_stroke(
            r.rect.shrink(1.),
            CONTROL_RADIUS,
            Stroke::new(1.5, Colors::of(ui).accent),
            StrokeKind::Inside,
        );
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Outline,
    Primary,
    Danger,
    Active,
    Tab(bool),
    Segment(bool),
    Disabled,
}
pub fn button(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    icon: &str,
    title: &str,
    tip: &str,
    kind: Kind,
) -> Response {
    let p = Colors::of(ui);
    let enabled = kind != Kind::Disabled;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut r = ui.interact(rect, ui.make_persistent_id(id), sense);
    let name = if title.is_empty() || title == "Scan" && !tip.is_empty() {
        tip
    } else {
        title
    };
    r.widget_info(|| match kind {
        Kind::Tab(value) => WidgetInfo::selected(Role::Tab, enabled, value, name),
        Kind::Segment(value) => WidgetInfo::selected(Role::RadioButton, enabled, value, name),
        _ => WidgetInfo::labeled(Role::Button, enabled, name),
    });
    if enabled {
        r = r.on_hover_cursor(CursorIcon::PointingHand);
    }
    let hot = enabled && (r.hovered() || r.is_pointer_button_down_on());
    let strength =
        ui.ctx()
            .animate_bool_with_time(r.id.with("hover"), hot, ui.style().animation_time);
    let (fg, fill, edge) = match kind {
        Kind::Primary => (
            Color32::WHITE,
            blend(p.action, rgb(0x091934), 0.18 * strength),
            Color32::TRANSPARENT,
        ),
        Kind::Danger => (
            Color32::WHITE,
            if hot { rgb(0xab1f2e) } else { rgb(0xc63443) },
            Color32::TRANSPARENT,
        ),
        Kind::Active => (p.accent, p.selected, Color32::TRANSPARENT),
        Kind::Outline => (p.ink, blend(p.paper, p.hover, strength), p.edge),
        Kind::Disabled => (
            blend(p.dim, p.paper, 0.53),
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
        ),
        Kind::Segment(true) => (p.ink, if p.dark { p.edge } else { p.paper }, p.line),
        Kind::Segment(false) => (
            if hot { p.ink } else { p.dim },
            if hot { p.hover } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
        ),
        Kind::Tab(active) => (
            if active || hot { p.ink } else { p.dim },
            if hot { p.hover } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
        ),
        Kind::Plain => (
            if hot { p.ink } else { p.dim },
            if hot { p.hover } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
        ),
    };
    let bounds = if matches!(kind, Kind::Tab(_)) {
        rect.shrink2(vec2(1., 5.))
    } else {
        rect
    };
    ui.painter().rect(
        bounds,
        CONTROL_RADIUS,
        fill,
        Stroke::new(1., edge),
        StrokeKind::Inside,
    );
    if kind == Kind::Tab(true) {
        ui.painter().rect_filled(
            slot(rect.left() + 5., rect.bottom() - 2., rect.width() - 10., 2.),
            1.,
            p.accent,
        );
    }
    let font = match kind {
        Kind::Segment(true) => bold(12.5),
        Kind::Segment(false) => regular(12.5),
        Kind::Primary | Kind::Danger | Kind::Tab(true) => bold(13.),
        _ => regular(13.),
    };
    let offset = if icon.is_empty() { 0. } else { 22. };
    if !icon.is_empty() && !title.is_empty() {
        let width = ui
            .painter()
            .layout_no_wrap(title.to_string(), font.clone(), fg)
            .size()
            .x;
        let x = rect.center().x - (width + offset) / 2.;
        glyph(ui, pos2(x + 8., rect.center().y), icon, 17., fg);
        label(
            ui,
            slot(
                x + offset,
                rect.top(),
                rect.right() - x - offset,
                rect.height(),
            ),
            title,
            font,
            fg,
            Align::Min,
        );
    } else if !icon.is_empty() {
        glyph(ui, rect.center(), icon, 19., fg);
    } else {
        label(ui, rect, title, font, fg, Align::Center);
    }
    focus(ui, &r);
    if tip.is_empty() {
        r
    } else {
        r.on_hover_text(tip)
    }
}

/// One visible, mutually exclusive choice per segment. Keep the geometry
/// identical in the list, map and settings, including the keyboard focus ring.
pub fn segments<T: Copy + Eq>(
    ui: &Ui,
    rect: Rect,
    id: &str,
    current: T,
    choices: &[(T, &str, &str)],
) -> Option<T> {
    let p = Colors::of(ui);
    ui.painter().rect_filled(
        rect,
        if cfg!(target_os = "macos") { 10. } else { 5. },
        p.muted,
    );
    let inner = rect.shrink(2.);
    let width = inner.width() / choices.len() as f32;
    let mut picked = None;
    for (i, &(value, title, hint)) in choices.iter().enumerate() {
        let cell = slot(
            inner.left() + width * i as f32,
            inner.top(),
            width,
            inner.height(),
        );
        if button(
            ui,
            cell,
            (id, i),
            "",
            title,
            hint,
            Kind::Segment(current == value),
        )
        .clicked()
            && value != current
        {
            picked = Some(value);
        }
    }
    picked
}

pub fn action(ui: &mut Ui, icon: &str, text: &str, hint: &str, danger: bool) -> bool {
    let p = Colors::of(ui);
    let (rect, r) =
        ui.allocate_exact_size(vec2(ui.available_width().max(180.), 28.), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::MenuItem, true, text));
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 4., p.hover);
    }
    let color = if danger { p.red } else { p.ink };
    glyph(
        ui,
        pos2(rect.left() + 15., rect.center().y),
        icon,
        17.,
        if danger { p.red } else { p.dim },
    );
    label(
        ui,
        slot(
            rect.left() + 31.,
            rect.top(),
            rect.width() - 33.,
            rect.height(),
        ),
        text,
        regular(13.),
        color,
        Align::Min,
    );
    label(
        ui,
        rect.shrink2(vec2(7., 0.)),
        hint,
        regular(11.5),
        p.dim,
        Align::Max,
    );
    let pressed = r.on_hover_cursor(CursorIcon::PointingHand).clicked();
    if pressed {
        ui.close();
    }
    pressed
}
