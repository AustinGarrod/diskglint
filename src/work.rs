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

pub struct Ready {
    pub data: Arc<Data>,
    pub selected: Id,
    pub elapsed: Duration,
    pub recycled: bool,
}

pub enum Event {
    Preferences(io::Result<Preferences>, time::UtcOffset),
    Volumes(Vec<Volume>),
    Picked(Option<PathBuf>),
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
    Recycle {
        data: Arc<Data>,
        id: Id,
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
        self.background(|| {
            Event::Picked(
                rfd::FileDialog::new()
                    .set_title("Choose a folder or drive to scan")
                    .pick_folder(),
            )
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
        self.background(move || {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Export all items in this folder")
                .set_file_name("Diskglint.csv")
                .add_filter("CSV report", &["csv"])
                .save_file()
            else {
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
            let mut recycled = false;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                build(target, &prefs, &progress, &mut recycled)
            }));
            let result = match result {
                Ok(Ok(ready)) if !progress.cancelled() => Ok(Some(ready)),
                Ok(Ok(_)) => Ok(None),
                Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted && !recycled => Ok(None),
                Ok(Err(e)) if recycled => Err(format!(
                    "Item moved, but refreshing failed. Rescan before taking further action. {e}"
                )),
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
    recycled: &mut bool,
) -> io::Result<Ready> {
    let start = Instant::now();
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
        Target::Recycle { data, id } => {
            let previous = &data.index.tree;
            let parent = previous[id].parent();
            let path = engine::verify_trash(previous, id, progress)?;
            native::recycle(&path)?;
            *recycled = true;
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
    if progress.cancelled() {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let index = Arc::new(Index::new(Arc::new(tree), scope, prefs.metric));
    if progress.cancelled() {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let list = index.list(query);
    if selected != scope && list.position(selected).is_none() {
        selected = scope;
    }
    Ok(Ready {
        data: Arc::new(Data { index, list }),
        selected,
        elapsed: start.elapsed(),
        recycled: *recycled,
    })
}
