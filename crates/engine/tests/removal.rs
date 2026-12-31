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

/// Supports filesystems without hard links, where macOS can create AppleDouble
/// files. Only operate inside a new temporary directory on the chosen volume.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "set DISKGLINT_TEST_VOLUME to a disposable writable mount point"]
fn verify_disposable_volume() -> io::Result<()> {
    use diskglint_engine::{Index, Metric, Query, verify_removal};
    use std::os::unix::fs::MetadataExt;

    let mount = std::env::var_os("DISKGLINT_TEST_VOLUME").expect("test mount point");
    let temp = tempfile::tempdir_in(mount)?;
    let sample = temp.path();
    fs::create_dir_all(sample.join("discard/décor"))?;
    fs::write(sample.join("discard/décor/café 🪴.txt"), b"first")?;
    fs::write(
        sample.join("discard/décor/re\u{301}sume\u{301}.txt"),
        b"decomposed",
    )?;
    fs::write(sample.join("discard/another"), vec![1u8; 8193])?;
    fs::write(sample.join("keep"), b"unchanged")?;

    let p = Progress::default();
    let tree = scan(sample, &Options::default(), &p)?;
    assert_eq!(tree.omissions().total(), 0);
    let mut allocation = 0;
    for id in tree.ids().skip(1) {
        let meta = fs::symlink_metadata(tree.verify(id, true)?)?;
        if meta.is_file() {
            assert_eq!(tree[id].size(Metric::Logical), meta.len());
            assert_eq!(tree[id].size(Metric::Allocated), meta.blocks() * 512);
            allocation += meta.blocks() * 512;
        }
    }
    assert_eq!(tree[ROOT].size(Metric::Allocated), allocation);
    let index = Index::new(tree.into(), ROOT, Metric::Logical);
    for (text, length) in [("CAFE\u{301}", 5), ("résumé", 10)] {
        let list = index.list(Query {
            text: text.into(),
            ..Default::default()
        });
        assert!(list.rows.iter().any(|&id| index.size(id) == length));
    }
    let tree = &index.tree;
    let discard = locate(tree, "discard");
    verify_removal(tree, discard, &p)?;
    fs::write(sample.join("discard/addition"), b"second")?;
    assert!(delete_permanently(tree, discard, &p).is_err());
    assert_eq!(fs::read(sample.join("discard/addition"))?, b"second");
    let tree = scan(sample, &Options::default(), &p)?;
    delete_permanently(&tree, locate(&tree, "discard"), &p)?;
    assert_eq!(p.stage().completed, p.stage().total);
    assert!(!sample.join("discard").try_exists()?);
    assert_eq!(fs::read(sample.join("keep"))?, b"unchanged");
    Ok(())
}
