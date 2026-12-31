//! Destructive paths are exercised only on newly created temporary items.
use diskglint_engine::{Options, Phase, Progress, ROOT, Tree, delete_permanently, scan};
use std::{fs, io, path::Path};

fn locate(tree: &Tree, path: &str) -> u32 {
    tree.find(&tree.root().join(path)).unwrap()
}

#[test]
fn permanently_removes_only_the_reviewed_file_or_folder() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let base = dir.path();
    fs::create_dir_all(base.join("remove/nested/empty"))?;
    fs::write(base.join("keep"), b"preserve this")?;
    fs::hard_link(base.join("keep"), base.join("remove/nested/another name"))?;
    fs::write(base.join("remove/旅.txt"), b"sample")?;
    fs::write(base.join("single"), b"test")?;
    let p = Progress::default();
    let tree = scan(base, &Options::default(), &p)?;
    delete_permanently(&tree, locate(&tree, "single"), &p)?;
    assert!(!base.join("single").try_exists()?);
    assert_eq!(p.phase(), Phase::Deleting);
    assert_eq!(p.stage().completed, 1);
    assert!(base.join("remove/nested/another name").is_file());
    delete_permanently(&tree, locate(&tree, "remove"), &p)?;
    assert_eq!(p.stage().total, 5);
    assert_eq!(p.stage().completed, 5);
    assert!(!base.join("remove").try_exists()?);
    assert_eq!(fs::read(base.join("keep"))?, b"preserve this");
    Ok(())
}

#[test]
fn rejects_root_incomplete_cancelled_and_changed_targets_before_removal() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let base = dir.path();
    let nested = base.join("chosen/inner");
    fs::create_dir_all(&nested)?;
    let original = nested.join("item");
    let untouched = base.join("chosen/other");
    fs::write(&original, b"one")?;
    fs::write(&untouched, b"two")?;
    let p = Progress::default();
    let filtered = scan(
        base,
        &Options {
            patterns: vec!["item".into()],
            ..Options::default()
        },
        &p,
    )?;
    assert!(delete_permanently(&filtered, ROOT, &p).is_err());
    assert!(delete_permanently(&filtered, locate(&filtered, "chosen"), &p).is_err());
    let tree = scan(base, &Options::default(), &p)?;
    let target = locate(&tree, "chosen");
    let cancelled = Progress::default();
    cancelled.cancel();
    assert!(delete_permanently(&tree, target, &cancelled).is_err());
    fs::write(nested.join("arrived"), b"late")?;
    assert!(delete_permanently(&tree, target, &p).is_err());
    assert_eq!(fs::read(nested.join("arrived"))?, b"late");
    assert_eq!(fs::read(&original)?, b"one");
    fs::rename(&original, base.join("moved"))?;
    fs::write(&original, b"new")?;
    assert!(delete_permanently(&tree, locate(&tree, "chosen/inner/item"), &p).is_err());
    assert_eq!(fs::read(&original)?, b"new");
    assert_eq!(fs::read(base.join("moved"))?, b"one");
    assert_eq!(fs::read(untouched)?, b"two");
    Ok(())
}

#[test]
fn never_follows_an_added_link_outside_the_selection() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let base = dir.path();
    fs::create_dir_all(base.join("target/child"))?;
    fs::create_dir_all(base.join("sibling"))?;
    fs::write(base.join("sibling/keep"), b"safe")?;
    let p = Progress::default();
    let tree = scan(base, &Options::default(), &p)?;
    fs::rename(base.join("target/child"), base.join("original"))?;
    link_dir(&base.join("sibling"), &base.join("target").join("child"))?;
    assert!(delete_permanently(&tree, locate(&tree, "target"), &p).is_err());
    assert_eq!(fs::read(base.join("sibling/keep"))?, b"safe");
    let next = scan(base, &Options::default(), &p)?;
    assert!(delete_permanently(&next, locate(&next, "target"), &p).is_err());
    assert_eq!(fs::read(base.join("sibling/keep"))?, b"safe");
    Ok(())
}

#[cfg(unix)]
fn link_dir(source: &Path, dest: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(source, dest)
}

#[cfg(windows)]
fn link_dir(source: &Path, dest: &Path) -> io::Result<()> {
    // Directory junctions work without Developer Mode or elevation.
    let result = std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(dest)
        .arg(source)
        .output()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_busy_file_stops_deletion_and_reports_partial_completion() -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    let dir = tempfile::tempdir()?;
    let base = dir.path();
    fs::create_dir(base.join("target"))?;
    for name in ["a", "b", "c"] {
        fs::write(base.join("target").join(name), b"temp")?;
    }
    let p = Progress::default();
    let tree = scan(base, &Options::default(), &p)?;
    let id = locate(&tree, "target");
    let files: Vec<_> = tree[id].children().map(|child| tree.path(child)).collect();
    let _busy = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&files[1])?;
    assert!(delete_permanently(&tree, id, &p).is_err());
    assert_eq!(p.phase(), Phase::Deleting);
    assert_eq!(p.stage().completed, 1);
    assert!(!files[0].try_exists()?);
    assert!(files[1].is_file() && files[2].is_file());
    Ok(())
}
