//! Creates a NEW, uniquely chosen folder of small files for repeatable real-I/O tests.
use rayon::prelude::*;
use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let dest = PathBuf::from(
        env::args_os()
            .nth(1)
            .expect("usage: populate NEW_PATH [FOLDERS] [FILES_EACH]"),
    );
    let folders = env::args()
        .nth(2)
        .map_or(100, |s| s.parse().expect("folder count"));
    let files = env::args()
        .nth(3)
        .map_or(100, |s| s.parse().expect("files per folder"));
    fs::create_dir(&dest)?;
    let extensions = [
        "rs", "mp4", "jpeg", "log", "m4a", "zip", "dmg", "json", "pdf", "docx",
    ];
    (0..folders)
        .into_par_iter()
        .try_for_each(|i: usize| -> io::Result<()> {
            let dir = dest.join(format!("collection-{i:05}"));
            fs::create_dir(&dir)?;
            for j in 0..files {
                let ext = extensions[(i + j) % extensions.len()];
                let name = format!("asset-{i:05}-{j:05}.{ext}");
                fs::write(dir.join(name), &b"0123456789abcdef"[..1 + (i + j) % 16])?;
            }
            Ok(())
        })?;
    println!(
        "Created {} disposable files in {folders} folders",
        folders * files
    );
    Ok(())
}
