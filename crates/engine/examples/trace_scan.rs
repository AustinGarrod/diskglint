//! A time series of aggregate scanner activity. Never print filenames.
use diskglint_engine::{Index, Metric, Options, Phase, Progress, Query, ROOT, scan};
use std::{
    env, io,
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let path = PathBuf::from(args.next().expect("usage: trace_scan PATH [THREADS]"));
    let threads = args
        .next()
        .map(|s| s.to_string_lossy().parse().expect("thread count"));
    let options = Options {
        threads,
        ..Options::default()
    };
    let start = Instant::now();
    let progress = Progress::default();
    let (stop, done) = mpsc::channel();
    let p = &progress;
    thread::scope(move |s| {
        s.spawn(move || {
            let mut last = Instant::now();
            let mut last_sample = last;
            let mut phase = Phase::Reading;
            let mut previous = (0, 0, 0, p.stage());
            let mut longest = Duration::ZERO;
            let mut quiet = Duration::ZERO;
            let mut poll = Duration::ZERO;
            let mut observed = last;
            while let Err(RecvTimeoutError::Timeout) = done.recv_timeout(Duration::from_millis(40)) {
                let now = Instant::now();
                poll = poll.max(now - observed);
                observed = now;
                let stage = p.stage();
                let sample = (p.files(), p.folders(), p.skipped(), stage);
                let next = stage.phase;
                if sample != previous || phase != next {
                    if phase == Phase::Reading {
                        longest = longest.max(now - last);
                    }
                    last = now;
                    previous = sample;
                } else if next == Phase::Reading {
                    quiet = quiet.max(now - last);
                }
                if next != phase || now - last_sample >= Duration::from_millis(500) {
                    phase = next;
                    let (readers, oldest_ms) = p.active_folder().map_or((0, 0), |active| {
                        (active.readers, active.elapsed.as_millis())
                    });
                    println!(
                        "ms={} phase={phase:?} done={} known={} fraction={:.4} files={} folders={} skipped={} readers={readers} oldest_read_ms={oldest_ms} unchanged_ms={}",
                        start.elapsed().as_millis(),
                        stage.completed,
                        stage.total,
                        stage.fraction(),
                        sample.0,
                        sample.1,
                        sample.2,
                        (now - last).as_millis()
                    );
                    last_sample = now;
                }
            }
            println!(
                "peak_reading_sample_gap_ms={} peak_unchanged_ms={} peak_poll_interval_ms={}",
                longest.as_millis(),
                quiet.as_millis(),
                poll.as_millis()
            );
        });
        let tree = scan(&path, &options, p)?;
        let scanned = start.elapsed();
        let root = tree[ROOT];
        println!(
            "scan_ms={} files={} folders={} skipped={} aliases={} arena_bytes={}",
            scanned.as_millis(),
            root.files(),
            root.folders(),
            tree.omissions().total(),
            tree.aliases(),
            tree.arena_bytes()
        );
        let index = Index::with_progress(tree.into(), ROOT, Metric::Logical, p)?;
        let list = index.list_with_progress(Query::default(), p)?;
        let elapsed = start.elapsed();
        let _ = stop.send(());
        println!(
            "index_ms={} rows={} total_ms={}",
            (elapsed - scanned).as_millis(),
            list.rows.len(),
            elapsed.as_millis()
        );
        Ok(())
    })
}
