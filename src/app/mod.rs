mod dialogs;
mod home;
#[cfg(target_os = "macos")]
mod macos;
mod map;
mod scanning;
mod table;
#[cfg(test)]
mod tests;
mod toolbar;

use crate::{
    native,
    preferences::{Preferences, elapsed_time, number, percent, scan_time},
    theme::{self, Kind, *},
    work::{Data, Event, Panel, Removal, RemovalResult, Target, Workers},
};
use diskglint_engine::{Column, Id as Item, Metric, Progress, Query, ROOT, UserPath, View, Volume};
use eframe::egui::{self, *};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

const SETTINGS: &str = if cfg!(target_os = "macos") {
    "Settings"
} else {
    "Preferences"
};
const SCAN_VOLUME: &str = if cfg!(target_os = "macos") {
    "Scan a volume"
} else {
    "Scan a drive"
};
const SHOW_VOLUMES: &str = if cfg!(target_os = "macos") {
    "Return to volumes"
} else {
    "Return to drives"
};

fn count_label(n: impl Into<u64>, noun: &str) -> String {
    let n = n.into();
    format!("{} {noun}{}", number(n), if n == 1 { "" } else { "s" })
}

struct Running {
    progress: Arc<Progress>,
    activity: scanning::Activity,
    started: Instant,
    title: String,
    removing: bool,
    refreshed: Option<Item>,
}

struct Change {
    before: diskglint_engine::Node,
    folder: String,
    rules_changed: bool,
}

enum Dialog {
    Preferences(Preferences, Option<String>),
    Issues,
    Confirm(Item, Removal),
    Details(Item),
    Help,
    Error(String),
}

pub struct App {
    workers: Workers,
    #[cfg(target_os = "macos")]
    menu: Option<macos::MenuBar>,
    prefs: Preferences,
    loaded: bool,
    offset: time::UtcOffset,
    initial: Option<PathBuf>,
    logo: TextureHandle,
    data: Option<Arc<Data>>,
    volumes: Option<Vec<Volume>>,
    running: Option<Running>,
    dialog: Option<Dialog>,
    message: Option<(String, Instant)>,
    picking: bool,
    elapsed: Duration,
    change: Option<Change>,
    query: Query,
    revision: u64,
    requested: Option<Item>,
    delay: Option<Instant>,
    selected: Item,
    back: Vec<Item>,
    forward: Vec<Item>,
    scroll_to: Option<Item>,
    scroll_top: bool,
    last_type_selection: Option<Item>,
    visible_types: std::ops::Range<usize>,
    type_jump: Option<usize>,
    focus_search: bool,
    map_max: bool,
    map: map::Treemap,
    hover: Option<Item>,
    row_hover: Option<Item>,
    map_hover: Option<Item>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Option<PathBuf>) -> Self {
        let ctx = &cc.egui_ctx;
        theme::install(ctx);
        let mark = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/diskglint.png"))
            .unwrap();
        let logo = ctx.load_texture(
            "diskglint",
            ColorImage::from_rgba_unmultiplied(
                [mark.width as usize, mark.height as usize],
                &mark.rgba,
            ),
            TextureOptions::LINEAR,
        );
        let prefs = Preferences::default();
        theme::apply(ctx, &prefs);
        Self {
            workers: Workers::new(ctx),
            #[cfg(target_os = "macos")]
            menu: macos::MenuBar::install(ctx),
            prefs,
            loaded: false,
            offset: time::UtcOffset::UTC,
            initial,
            logo,
            data: None,
            volumes: None,
            running: None,
            dialog: None,
            message: None,
            picking: false,
            elapsed: Duration::ZERO,
            change: None,
            query: Query::default(),
            revision: 0,
            requested: None,
            delay: None,
            selected: ROOT,
            back: vec![],
            forward: vec![],
            scroll_to: None,
            scroll_top: false,
            last_type_selection: None,
            visible_types: 0..0,
            type_jump: None,
            focus_search: false,
            map_max: false,
            map: map::Treemap::default(),
            hover: None,
            row_hover: None,
            map_hover: None,
        }
    }

    fn event(&mut self, ctx: &Context, event: Event) {
        match event {
            Event::Preferences(prefs, offset) => {
                self.offset = offset;
                self.loaded = true;
                match prefs {
                    Ok(p) => {
                        self.prefs = p;
                        theme::apply(ctx, &self.prefs);
                    }
                    Err(e) => {
                        self.dialog = Some(Dialog::Error(format!(
                            "Could not read preferences. Defaults are in use. {e}"
                        )))
                    }
                }
                if let Some(path) = self.initial.take() {
                    self.start(Target::Open(path));
                }
            }
            Event::PanelClosed(panel, result) => {
                self.picking = false;
                match result {
                    Ok(Some(path)) => match panel {
                        Panel::Folder => self.start(Target::Open(path)),
                        Panel::Export(index) => self.workers.export(index, path),
                    },
                    Ok(None) => {}
                    Err(message) => self.dialog = Some(Dialog::Error(message.into())),
                }
            }
            Event::Volumes(list) => self.volumes = Some(list),
            Event::Finished(progress, result) => {
                // A cancelled worker can finish a slow OS call after the next
                // scan has started. It must never replace a newer snapshot.
                if !self
                    .running
                    .as_ref()
                    .is_some_and(|job| Arc::ptr_eq(&job.progress, &progress))
                {
                    return;
                }
                let job = self.running.take().unwrap();
                match result {
                    Err(e) => self.dialog = Some(Dialog::Error(e)),
                    Ok(None) => self.toast("Scan cancelled"),
                    Ok(Some(done)) => {
                        self.change = job.refreshed.zip(self.data.as_ref()).map(|(folder, old)| {
                            let previous = &old.index.tree;
                            let path = previous.path(folder);
                            let name = if folder == ROOT {
                                "Entire scan".to_owned()
                            } else {
                                UserPath(path.strip_prefix(previous.root()).unwrap_or(&path))
                                    .to_string()
                            };
                            Change {
                                before: previous[ROOT],
                                folder: display_name(&name),
                                rules_changed: previous.patterns()
                                    != done.data.index.tree.patterns(),
                            }
                        });
                        self.revision += 1;
                        self.requested = None;
                        self.delay = None;
                        self.hover = None;
                        self.row_hover = None;
                        self.map_hover = None;
                        self.selected = done.selected;
                        self.elapsed = done.elapsed;
                        self.query = done.data.list.query.clone();
                        self.scroll_top = true;
                        self.last_type_selection = None;
                        self.type_jump = Some(0);
                        self.scroll_to = Some(done.selected);
                        self.data = Some(done.data);
                        self.map = map::Treemap::default();
                        self.back.clear();
                        self.forward.clear();
                        if let Some(result) = done.removal {
                            match result {
                                RemovalResult::Partial(message) => {
                                    self.dialog = Some(Dialog::Error(message))
                                }
                                RemovalResult::Complete(_) => self.toast(result.message()),
                            }
                        } else if let Some(change) = self.change.as_ref() {
                            if change.rules_changed {
                                self.toast("Rescanned with new exclusions");
                            } else {
                                let metric = self.prefs.metric;
                                let bytes =
                                    self.data.as_ref().unwrap().index.tree[ROOT].size(metric);
                                let before = change.before.size(metric);
                                let size = match metric {
                                    Metric::Logical => "Logical size",
                                    Metric::Allocated => "Size on disk",
                                };
                                let delta = if before == bytes {
                                    "unchanged".to_owned()
                                } else {
                                    self.prefs.delta(before, bytes)
                                };
                                self.toast(format!("Rescan complete  ·  {size} {delta}"));
                            }
                        }
                    }
                }
            }
            Event::View(serial, data) if serial == self.revision => {
                self.requested = None;
                if data.list.position(self.selected).is_none()
                    && self.selected != data.index.scope
                    && !self.map_max
                {
                    self.selected = data.index.scope;
                }
                self.data = Some(data);
            }
            Event::Error(e) => self.dialog = Some(Dialog::Error(e)),
            Event::Message(text) => self.toast(text),
            Event::View(..) | Event::Idle => {}
        }
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), Instant::now() + Duration::from_millis(2900)));
    }

    fn begin_panel(&mut self) {
        self.picking = true;
        #[cfg(target_os = "macos")]
        if let Some(menu) = &self.menu {
            menu.set_panel(true);
        }
    }
    fn pick(&mut self) {
        if !self.picking && self.running.is_none() {
            self.begin_panel();
            self.workers.show_panel(Panel::Folder);
        }
    }
    fn export(&mut self) {
        if let Some(data) = &self.data
            && self.running.is_none()
            && !self.picking
        {
            let index = data.index.clone();
            self.begin_panel();
            self.workers.show_panel(Panel::Export(index));
        }
    }
    fn start(&mut self, target: Target) {
        if self.running.is_some() {
            return;
        }
        let title = match &target {
            Target::Open(path) => format!("Scanning {}", UserPath(path)),
            Target::Refresh { data, folder, .. } => {
                format!("Rescanning {}", data.index.tree.name(*folder))
            }
            Target::Remove {
                mode: Removal::Recycle,
                ..
            } => "Checking and moving item".to_owned(),
            Target::Remove {
                mode: Removal::Permanent,
                ..
            } => "Permanent deletion".to_owned(),
        };
        let progress = Arc::new(Progress::default());
        let refreshed = match &target {
            Target::Open(_) => None,
            Target::Refresh { folder, .. } => Some(*folder),
            Target::Remove { data, id, .. } => Some(data.index.tree[*id].parent()),
        };
        self.running = Some(Running {
            progress: progress.clone(),
            activity: Default::default(),
            started: Instant::now(),
            title,
            removing: matches!(target, Target::Remove { .. }),
            refreshed,
        });
        self.message = None;
        self.dialog = None;
        self.workers.scan(target, self.prefs.clone(), progress);
    }
    fn refresh(&mut self, folder: Item) {
        if let Some(data) = self.data.clone() {
            let folder = if data.index.tree.patterns() != self.prefs.options().patterns {
                ROOT
            } else {
                folder
            };
            self.start(Target::Refresh {
                data,
                folder,
                selected: self.selected,
                query: self.query.clone(),
            });
        } else {
            self.volumes = None;
            self.workers.volumes();
        }
    }
    fn submit(&mut self, scope: Item) {
        if let Some(data) = &self.data {
            self.revision += 1;
            self.requested = Some(scope);
            self.delay = None;
            self.workers.view(
                self.revision,
                data.index.clone(),
                scope,
                self.prefs.metric,
                self.query.clone(),
            );
        }
    }
    fn update_view(&mut self, top: bool) {
        self.scroll_top |= top;
        if let Some(data) = &self.data {
            self.submit(self.requested.unwrap_or(data.index.scope));
        }
    }
    fn navigate(&mut self, id: Item, record: bool) {
        let Some(data) = &self.data else { return };
        let scope = self.requested.unwrap_or(data.index.scope);
        if !data.index.tree[id].is_dir() {
            return;
        }
        if id != scope && record {
            self.back.push(scope);
            self.forward.clear();
        }
        self.selected = id;
        self.scroll_top = true;
        self.scroll_to = None;
        self.query = Query {
            type_column: self.query.type_column,
            type_ascending: self.query.type_ascending,
            ..Default::default()
        };
        self.type_jump = Some(0);
        self.last_type_selection = None;
        self.submit(id);
    }
    fn history(&mut self, back: bool) {
        let Some(data) = &self.data else {
            return;
        };
        let target = if back {
            self.back.pop()
        } else {
            self.forward.pop()
        };
        if let Some(target) = target {
            let current = self.requested.unwrap_or(data.index.scope);
            if back {
                self.forward.push(current)
            } else {
                self.back.push(current)
            }
            self.navigate(target, false);
        }
    }
    fn up(&mut self) {
        if let Some(data) = &self.data {
            let old = self.requested.unwrap_or(data.index.scope);
            if old != ROOT {
                self.navigate(data.index.tree[old].parent(), true);
                self.selected = old;
                self.scroll_to = Some(old);
            }
        }
    }
    fn select(&mut self, id: Item, from_map: bool) {
        self.selected = id;
        if !from_map {
            return;
        }
        let Some(data) = &self.data else { return };
        let tree = &data.index.tree;
        self.scroll_to = Some(id);
        if data.list.position(id).is_some() || id == data.index.scope {
            return;
        }
        self.query.view = View::Tree;
        self.query.clear_filters();
        let mut cursor = tree[id].parent();
        while cursor != data.index.scope && cursor != ROOT {
            self.query.expanded.insert(cursor);
            cursor = tree[cursor].parent();
        }
        self.update_view(false);
    }
    fn toggle(&mut self, id: Item) {
        if !self.query.expanded.remove(&id) {
            self.query.expanded.insert(id);
        }
        self.update_view(false);
    }
    fn metric(&mut self, metric: Metric) {
        if self.prefs.metric == metric {
            return;
        }
        self.prefs.metric = metric;
        self.last_type_selection = None;
        self.workers.save(&self.prefs);
        self.scroll_to = Some(self.selected);
        self.update_view(false);
    }

    fn filter_type(&mut self, extension: &str, scope: Item) {
        self.query.extension =
            (self.query.extension.as_deref() != Some(extension)).then(|| extension.to_owned());
        if self.query.view == View::Folders {
            self.query.view = View::Tree;
        }
        self.selected = scope;
        self.update_view(true);
    }
    fn copy_path(&mut self, ctx: &Context, id: Item) {
        if let Some(data) = &self.data {
            ctx.copy_text(UserPath(&data.index.tree.path(id)).to_string());
            self.toast("Path copied");
        }
    }
    fn reveal(&self, id: Item) {
        if let Some(data) = &self.data {
            self.workers.reveal(data.index.tree.clone(), id);
        }
    }
    fn confirm(&mut self, id: Item, mode: Removal) {
        let Some(data) = &self.data else {
            return;
        };
        if id == ROOT {
            self.toast("The scan root is protected");
        } else if data.index.tree[id].partial() {
            self.toast("Folders with skipped items are protected");
        } else {
            let path = data.index.tree.path(id);
            if let Err(e) = diskglint_engine::check_removal_path(&path) {
                self.dialog = Some(Dialog::Error(e.to_string()));
                return;
            }
            self.dialog = Some(Dialog::Confirm(id, mode));
        }
    }
    fn format_date(&self, stamp: i64) -> String {
        time::OffsetDateTime::from_unix_timestamp(stamp)
            .ok()
            .map(|d| {
                let date = d.to_offset(self.offset).date();
                format!(
                    "{} {:02}, {}",
                    &date.month().to_string()[..3],
                    date.day(),
                    date.year()
                )
            })
            .unwrap_or_else(|| "—".into())
    }
}

impl eframe::App for App {
    #[cfg(target_os = "macos")]
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        self.menu_input(ctx, input);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        while let Ok(event) = self.workers.events.try_recv() {
            self.event(&ctx, event);
        }
        if let Some(deadline) = self.delay {
            if Instant::now() >= deadline {
                self.update_view(true);
            } else {
                ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
            }
        }
        if self.dialog.is_none() && self.running.is_none() && self.loaded && !self.picking {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()))
            {
                self.start(Target::Open(path));
            } else {
                self.keys(&ctx);
            }
        }
        let p = Colors::of(ui);
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0., p.paper);
        let mut body = child(ui, "content", rect);
        if self.dialog.is_some() || self.running.is_some() || !self.loaded || self.picking {
            body.disable();
        }
        if let Some(data) = self.data.clone() {
            self.hover = self.row_hover.take().or(self.map_hover.take());
            let top = slot(rect.left(), rect.top(), rect.width(), 50.);
            self.toolbar(&mut body, top, &data);
            self.panels(
                &mut body,
                slot(
                    rect.left(),
                    top.bottom(),
                    rect.width(),
                    rect.height() - top.height() - 30.,
                ),
                &data,
            );
            self.status(
                &body,
                slot(rect.left(), rect.bottom() - 30., rect.width(), 30.),
                &data,
            );
        } else if self.running.is_none() {
            self.home(&mut body, rect);
        }
        if self.running.is_some() {
            self.scanning(ui, rect);
        }
        self.dialogs(&ctx);
        #[cfg(target_os = "macos")]
        self.update_menu(&ctx);
        if let Some((text, until)) = &self.message {
            if *until > Instant::now() {
                let width = (text.chars().count() as f32 * 7.8 + 42.).min(rect.width() - 24.);
                let bounds = Rect::from_center_size(
                    pos2(rect.center().x, rect.bottom() - 62.),
                    vec2(width, 34.),
                );
                ui.painter().rect_filled(bounds, 7., p.ink);
                ui.interact(bounds, ui.scope_id().with("notification"), Sense::hover())
                    .widget_info(|| WidgetInfo::labeled(Role::Status, true, text));
                label(ui, bounds, text, bold(13.), p.paper, Align::Center);
                ctx.request_repaint_after(until.saturating_duration_since(Instant::now()));
            } else {
                self.message = None;
            }
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty())
            && self.loaded
            && !self.picking
            && self.running.is_none()
            && self.dialog.is_none()
        {
            ui.painter()
                .rect_filled(rect, 0., p.paper.gamma_multiply(0.9));
            ui.painter().rect_stroke(
                rect.shrink(18.),
                10.,
                Stroke::new(2., p.accent),
                StrokeKind::Inside,
            );
            label(
                ui,
                rect,
                "Drop a folder to scan",
                bold(24.),
                p.accent,
                Align::Center,
            );
        }
    }
    fn on_exit(&mut self) {
        if let Some(scan) = &self.running {
            scan.progress.cancel();
        }
    }
}
