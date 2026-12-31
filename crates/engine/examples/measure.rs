//! Time a real metadata scan without starting the desktop or printing names.
use diskglint_engine::{Metric, Options, Progress, ROOT, scan};
use std::{env, io, path::PathBuf, time::Instant};

fn main() -> io::Result<()> {
    let path = PathBuf::from(
        env::args_os()
            .nth(1)
            .expect("usage: measure PATH [THREADS]"),
    );
    let threads = env::args().nth(2).map(|s| s.parse().expect("thread count"));
    let now = Instant::now();
    let tree = scan(
        &path,
        &Options {
            threads,
            ..Default::default()
        },
        &Progress::default(),
    )?;
    let elapsed = now.elapsed();
    let root = tree[ROOT];
    println!(
        "files={} folders={} logical={} disk={} aliases={} estimated={} omitted={} arena_bytes={} scan_ms={:.1} items_per_s={:.0}",
        root.files(),
        root.folders(),
        root.size(Metric::Logical),
        root.size(Metric::Allocated),
        tree.aliases(),
        tree.estimates(),
        tree.omissions().total(),
        tree.arena_bytes(),
        elapsed.as_secs_f64() * 1000.,
        tree.len() as f64 / elapsed.as_secs_f64()
    );
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::GetCurrentProcess,
        };
        let mut info = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        // SAFETY: the buffer is exactly one PROCESS_MEMORY_COUNTERS and the handle is the current process.
        if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut info, size) } != 0 {
            println!(
                "working_set={} peak_working_set={}",
                info.WorkingSetSize, info.PeakWorkingSetSize
            );
        }
    }
    Ok(())
}
