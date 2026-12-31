//! Live, path-local scan telemetry. The bar describes one measured pass at
//! a time. Reading is the only pass whose denominator grows with discovery.
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

pub(crate) const MAX_WORKERS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Reading,
    Verifying,
    Deleting,
    Merging,
    HardLinks,
    Accounting,
    Sorting,
    Indexing,
    Listing,
}

/// Exact work in a single pass. While reading, total includes all folders
/// discovered so far, including the selected root, queued jobs and active jobs.
/// Other passes have a fixed number of entries once they start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    pub phase: Phase,
    pub completed: u64,
    pub total: u64,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            phase: Phase::Reading,
            completed: 0,
            total: 1,
        }
    }
}

impl Stage {
    /// Whole percentages always round down until every item has been processed.
    pub fn percent(self) -> u64 {
        self.completed
            .saturating_mul(100)
            .checked_div(self.total)
            .unwrap_or(100)
            .min(100)
    }

    pub fn fraction(self) -> f64 {
        if self.total == 0 {
            1.
        } else {
            self.completed.min(self.total) as f64 / self.total as f64
        }
    }
}

#[derive(Default)]
struct Reading {
    since: Option<Instant>,
    path: PathBuf,
}

/// A momentary sample of one real, outstanding folder read.
pub struct ActiveFolder {
    pub path: PathBuf,
    pub elapsed: Duration,
    pub readers: usize,
}

/// One handle per operation. Locks protect small counter updates or a single
/// worker's path copy. No guard is held over any filesystem call.
#[derive(Default)]
pub struct Progress {
    cancel: AtomicBool,
    stage: Mutex<Stage>,
    folders: AtomicU64,
    files: AtomicU64,
    bytes: AtomicU64,
    skipped: AtomicU64,
    active: [Mutex<Reading>; MAX_WORKERS],
}

impl Progress {
    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
    pub fn files(&self) -> u64 {
        self.files.load(Relaxed)
    }
    /// Finished folder visits including the root and attempted unreadable folders.
    pub fn folders(&self) -> u64 {
        self.folders.load(Relaxed)
    }
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Relaxed)
    }
    pub fn skipped(&self) -> u64 {
        self.skipped.load(Relaxed)
    }
    pub fn stage(&self) -> Stage {
        *self.stage.lock().unwrap()
    }
    pub fn phase(&self) -> Phase {
        self.stage().phase
    }

    pub fn location(&self) -> Option<PathBuf> {
        self.active_folder().map(|folder| folder.path)
    }

    /// Prefer the longest outstanding read so a slow path stays visible.
    pub fn active_folder(&self) -> Option<ActiveFolder> {
        let mut oldest = None;
        let mut readers = 0;
        for slot in &self.active {
            if let Ok(current) = slot.try_lock()
                && let Some(since) = current.since
            {
                readers += 1;
                if oldest.as_ref().is_none_or(|(old, _)| since < *old) {
                    oldest = Some((since, current.path.clone()));
                }
            }
        }
        oldest.map(|(since, path)| ActiveFolder {
            path,
            elapsed: since.elapsed(),
            readers,
        })
    }

    pub(crate) fn start_read(&self) {
        self.files.store(0, Relaxed);
        self.bytes.store(0, Relaxed);
        self.folders.store(0, Relaxed);
        self.skipped.store(0, Relaxed);
        *self.stage.lock().unwrap() = Stage::default();
    }

    pub(crate) fn reading(&self, path: &Path) -> FolderGuard<'_> {
        // The scan has a dedicated pool whose size is limited to MAX_WORKERS.
        let slot = &self.active[rayon::current_thread_index().unwrap_or(0)];
        let mut state = slot.lock().unwrap();
        path.clone_into(&mut state.path);
        state.since = Some(Instant::now());
        FolderGuard(slot)
    }

    pub(crate) fn finish_folder(&self, children: usize, skipped: u64) {
        let mut stage = self.stage.lock().unwrap();
        // Publish children and completion together so the UI never sees
        // all folders complete while their children are still being queued.
        stage.total += children as u64;
        stage.completed += 1;
        self.folders.store(stage.completed, Relaxed);
        if skipped > 0 {
            self.skipped.fetch_add(skipped, Relaxed);
        }
    }

    pub(crate) fn record_files(&self, count: u64, bytes: u64) {
        self.files.fetch_add(count, Relaxed);
        self.bytes.fetch_add(bytes, Relaxed);
    }

    pub(crate) fn begin(&self, phase: Phase, total: usize) {
        *self.stage.lock().unwrap() = Stage {
            phase,
            completed: 0,
            total: total as u64,
        };
    }
    pub(crate) fn advance(&self, completed: usize) -> io::Result<()> {
        self.check()?;
        let mut stage = self.stage.lock().unwrap();
        debug_assert!((stage.completed..=stage.total).contains(&(completed as u64)));
        stage.completed = completed as u64;
        Ok(())
    }
    pub(crate) fn increment(&self, count: usize) -> io::Result<()> {
        self.check()?;
        let mut stage = self.stage.lock().unwrap();
        stage.completed += count as u64;
        debug_assert!(stage.completed <= stage.total);
        Ok(())
    }
    pub(crate) fn check(&self) -> io::Result<()> {
        if self.cancelled() {
            Err(io::Error::new(io::ErrorKind::Interrupted, "Scan cancelled"))
        } else {
            Ok(())
        }
    }
}

pub(crate) struct FolderGuard<'a>(&'a Mutex<Reading>);

impl Drop for FolderGuard<'_> {
    fn drop(&mut self) {
        self.0.lock().unwrap().since = None;
    }
}

#[test]
fn completed_folders_and_new_discoveries_are_published_together() {
    let progress = Progress::default();
    assert_eq!(progress.stage().fraction(), 0.);
    {
        let _reading = progress.reading(Path::new("sample"));
        assert_eq!(progress.location(), Some("sample".into()));
        assert_eq!(progress.folders(), 0);
    }
    assert!(progress.location().is_none());
    progress.finish_folder(3, 0);
    assert_eq!(progress.stage().fraction(), 0.25);
    progress.finish_folder(6, 1);
    assert_eq!(progress.stage().fraction(), 0.2);
    for _ in 0..8 {
        progress.finish_folder(0, 0);
    }
    assert_eq!(progress.stage().fraction(), 1.);
    assert_eq!(progress.folders(), 10);
    assert_eq!(progress.skipped(), 1);
    progress.record_files(2, 100);
    progress.start_read();
    assert_eq!(progress.stage(), Stage::default());
    assert_eq!(
        (
            progress.files(),
            progress.folders(),
            progress.bytes(),
            progress.skipped()
        ),
        (0, 0, 0, 0)
    );
    progress.begin(Phase::Indexing, 0);
    assert_eq!(progress.stage().fraction(), 1.);
    progress.cancel();
    assert_eq!(
        progress.advance(0).unwrap_err().kind(),
        io::ErrorKind::Interrupted
    );
}
