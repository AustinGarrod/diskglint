//! Filesystem work never executes in the paint loop. Edits to a query are
//! coalesced so a large sort cannot create an unbounded queue of stale views.
use crate::{native, preferences::Preferences};
use diskglint_engine::{
    self as engine, Id, Index, Listing, Metric, Progress, Query, ROOT, Tree, Volume,
};
use eframe::egui;
use std::{
    io,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

pub struct Data {
    pub index: Arc<Index>,
    pub list: Listing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Recycle,
    Permanent,
}

impl Removal {
    pub fn action(self) -> &'static str {
        match self {
            Self::Recycle => native::TRASH,
            Self::Permanent => "Delete permanently",
        }
    }
}

pub enum RemovalResult {
    Complete(Removal),
    Partial(String),
}

impl RemovalResult {
    pub fn message(&self) -> &str {
        match self {
            Self::Complete(Removal::Recycle) if cfg!(windows) => "Moved to Recycle Bin",
            Self::Complete(Removal::Recycle) => "Moved to Trash",
            Self::Complete(Removal::Permanent) => "Permanently deleted",
            Self::Partial(message) => message,
        }
    }
}

pub struct Ready {
    pub data: Arc<Data>,
    pub selected: Id,
    pub elapsed: Duration,
    pub removal: Option<RemovalResult>,
}

pub enum Event {
    Preferences(io::Result<Preferences>, time::UtcOffset),
    Volumes(Vec<Volume>),
    Picked(Option<PathBuf>),
    SavePanelClosed,
    Finished(Arc<Progress>, Result<Option<Ready>, String>),
    View(u64, Arc<Data>),
    Message(String),
    Error(String),
    Idle,
}

pub enum Target {
    Open(PathBuf),
    Refresh {
        data: Arc<Data>,
        folder: Id,
        selected: Id,
        query: Query,
    },
    Remove {
        data: Arc<Data>,
        id: Id,
        mode: Removal,
    },
}

struct Request {
    serial: u64,
    current: Arc<Index>,
    scope: Id,
    metric: Metric,
    query: Query,
}
#[derive(Clone)]
struct Emitter {
    ctx: egui::Context,
    events: Sender<Event>,
}
impl Emitter {
    fn send(&self, event: Event) {
        if self.events.send(event).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

pub struct Workers {
    pub events: Receiver<Event>,
    views: Sender<Request>,
    saves: Sender<Preferences>,
    notify: Emitter,
}

impl Workers {
    pub fn new(ctx: &egui::Context) -> Self {
        let (tx, events) = mpsc::channel();
        let notify = Emitter {
            ctx: ctx.clone(),
            events: tx,
        };
        let (views, requests) = mpsc::channel::<Request>();
        let emit = notify.clone();
        thread::spawn(move || {
            while let Ok(mut task) = requests.recv() {
                while let Ok(next) = requests.try_recv() {
                    task = next;
                }
                let Request {
                    serial,
                    current,
                    scope,
                    metric,
                    query,
                } = task;
                let index = if current.scope == scope && current.metric == metric {
                    current
                } else {
                    Arc::new(Index::new(current.tree.clone(), scope, metric))
                };
                let list = index.list(query);
                emit.send(Event::View(serial, Arc::new(Data { index, list })));
            }
        });
        let (saves, queue) = mpsc::channel::<Preferences>();
        let emit = notify.clone();
        thread::spawn(move || {
            emit.send(Event::Preferences(
                if cfg!(test) {
                    Ok(Preferences::default())
                } else {
                    Preferences::read()
                },
                time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC),
            ));
            while let Ok(mut prefs) = queue.recv() {
                while let Ok(next) = queue.try_recv() {
                    prefs = next;
                }
                if !cfg!(test)
                    && let Err(e) = prefs.write()
                {
                    emit.send(Event::Error(format!("Could not save preferences. {e}")));
                }
            }
        });
        let result = Self {
            events,
            views,
            saves,
            notify,
        };
        if !cfg!(test) {
            result.volumes();
        }
        result
    }

    fn background(&self, f: impl FnOnce() -> Event + Send + 'static) {
        let emit = self.notify.clone();
        thread::spawn(move || {
            let event =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
                    Event::Error(
                        "The operation could not finish. Try again with a smaller folder.".into(),
                    )
                });
            emit.send(event);
        });
    }
    pub fn volumes(&self) {
        self.background(|| Event::Volumes(engine::volumes()));
    }
    pub fn save(&self, prefs: &Preferences) {
        let _ = self.saves.send(prefs.clone());
    }

    pub fn view(&self, serial: u64, current: Arc<Index>, scope: Id, metric: Metric, query: Query) {
        let _ = self.views.send(Request {
            serial,
            current,
            scope,
            metric,
            query,
        });
    }
    pub fn select_folder(&self) {
        // On macOS, construct the sheet on the AppKit thread. Only its
        // completion is awaited by the worker. Other platforms use a
        // blocking native panel on the worker as before.
        #[cfg(target_os = "macos")]
        let sheet = rfd::AsyncFileDialog::new()
            .set_title("Choose a folder or volume to scan")
            .pick_folder();
        self.background(move || {
            #[cfg(target_os = "macos")]
            let path = pollster::block_on(sheet).map(|f| f.path().to_owned());
            #[cfg(not(target_os = "macos"))]
            let path = rfd::FileDialog::new()
                .set_title("Choose a folder or drive to scan")
                .pick_folder();
            Event::Picked(path)
        });
    }
    pub fn reveal(&self, tree: Arc<Tree>, id: Id) {
        self.background(move || {
            match tree
                .verify(id, false)
                .and_then(|path| native::reveal(&path))
            {
                Ok(()) => Event::Idle,
                Err(e) => Event::Error(format!("Could not reveal this item. {e}")),
            }
        });
    }
    pub fn export(&self, index: Arc<Index>) {
        let emit = self.notify.clone();
        #[cfg(target_os = "macos")]
        let panel = rfd::AsyncFileDialog::new();
        #[cfg(not(target_os = "macos"))]
        let panel = rfd::FileDialog::new();
        let panel = panel
            .set_title("Export all items in this folder")
            .set_file_name("Diskglint.csv")
            .add_filter("CSV report", &["csv"]);
        #[cfg(target_os = "macos")]
        let sheet = panel.save_file();
        self.background(move || {
            #[cfg(target_os = "macos")]
            let path = pollster::block_on(sheet).map(|f| f.path().to_owned());
            #[cfg(not(target_os = "macos"))]
            let path = panel.save_file();
            emit.send(Event::SavePanelClosed);
            let Some(path) = path else {
                return Event::Idle;
            };
            match crate::report::save(&index.tree, index.scope, &path, true) {
                Ok(()) => Event::Message("CSV report saved".into()),
                Err(e) => Event::Error(format!("Could not save the report. {e}")),
            }
        });
    }

    pub fn scan(&self, target: Target, prefs: Preferences, progress: Arc<Progress>) {
        self.background(move || {
            let mut removal = None;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                build(target, &prefs, &progress, &mut removal)
            }));
            let result = match result {
                Ok(Ok(ready)) if !progress.cancelled() => Ok(Some(ready)),
                Ok(Ok(_)) => Ok(None),
                Ok(Err(e)) if removal.is_some() => Err(format!(
                    "{}. Refresh failed. Rescan before taking further action. {e}",
                    removal.unwrap().message()
                )),
                Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted && progress.cancelled() => {
                    Ok(None)
                }
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => {
                    Err("Processing stopped unexpectedly. Try scanning a smaller folder.".into())
                }
            };
            Event::Finished(progress, result)
        });
    }
}

fn build(
    target: Target,
    prefs: &Preferences,
    progress: &Progress,
    removal: &mut Option<RemovalResult>,
) -> io::Result<Ready> {
    let mut start = Instant::now();
    let mut options = prefs.options();
    let (tree, old) = match target {
        Target::Open(path) => (engine::scan(&path, &options, progress)?, None),
        Target::Refresh {
            data,
            folder,
            selected,
            query,
        } => {
            let tree = engine::rescan(&data.index.tree, folder, &options, progress)?;
            (tree, Some((data, selected, query)))
        }
        Target::Remove { data, id, mode } => {
            let previous = &data.index.tree;
            let parent = previous[id].parent();
            *removal = Some(match mode {
                Removal::Recycle => {
                    let path = engine::verify_removal(previous, id, progress)?;
                    native::recycle(&path)?;
                    RemovalResult::Complete(mode)
                }
                Removal::Permanent => match engine::delete_permanently(previous, id, progress) {
                    Ok(()) => RemovalResult::Complete(mode),
                    Err(error) => {
                        let stage = progress.stage();
                        if stage.phase != engine::Phase::Deleting || stage.completed == 0 {
                            return Err(error);
                        }
                        RemovalResult::Partial(format!(
                            "Deletion stopped after {} of {} items. Those items were permanently deleted. {error}",
                            crate::preferences::number(stage.completed),
                            crate::preferences::number(stage.total)
                        ))
                    }
                },
            });
            start = Instant::now();
            options.patterns = previous.patterns().to_vec();
            let tree = engine::rescan(previous, parent, &options, progress)?;
            let query = data.list.query.clone();
            (tree, Some((data, parent, query)))
        }
    };
    let mut scope = ROOT;
    let mut selected = ROOT;
    let mut query = Query::default();
    if let Some((prev, old_selection, prior_query)) = old {
        let remap = |id| tree.find(&prev.index.tree.path(id));
        scope = remap(prev.index.scope)
            .filter(|&id| tree[id].is_dir())
            .unwrap_or(ROOT);
        selected = remap(old_selection).unwrap_or(scope);
        query = prior_query;
        query.expanded = query
            .expanded
            .iter()
            .filter_map(|&id| remap(id))
            .filter(|&id| tree[id].is_dir())
            .collect();
    }
    let index = Arc::new(Index::with_progress(
        Arc::new(tree),
        scope,
        prefs.metric,
        progress,
    )?);
    let list = index.list_with_progress(query, progress)?;
    if selected != scope && list.position(selected).is_none() {
        selected = scope;
    }
    Ok(Ready {
        data: Arc::new(Data { index, list }),
        selected,
        elapsed: start.elapsed(),
        removal: removal.take(),
    })
}
