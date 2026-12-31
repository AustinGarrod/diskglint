use diskglint_engine::{
    Metric::{Allocated, Logical},
    *,
};
use std::{fs, io, path::Path};

fn run(path: &Path) -> Tree {
    scan(path, &Options::default(), &Progress::default()).unwrap()
}

fn named(tree: &Tree, path: &str) -> Id {
    tree.find(&tree.root().join(path)).unwrap()
}

#[test]
fn deep_unicode_and_mixed_names_round_trip() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let deep = temp
        .path()
        .join("Documents/旅行 🎈/Δοκιμή")
        .join("資料".repeat(62))
        .join("d".repeat(140));
    fs::create_dir_all(&deep)?;
    for name in [
        "hello, world.mp3",
        "report.final.ZIP",
        "résumé",
        ".env",
        "👋.tmp",
    ] {
        fs::write(deep.join(name), b"four")?;
    }
    let tree = run(temp.path());
    assert_eq!(tree[ROOT].files(), 5);
    assert_eq!(tree[ROOT].size(Logical), 20);
    assert_eq!(tree[ROOT].folders(), 5);
    assert_eq!(tree.omissions().total(), 0);
    for id in tree.ids().skip(1) {
        let path = tree.path(id);
        assert_eq!(tree.find(&path), Some(id));
        assert_eq!(tree.verify(id, true)?, path);
        if !tree[id].is_dir() {
            assert_eq!(fs::read(path)?, b"four");
        }
    }
    assert!(tree.verify(ROOT, true).is_err());
    Ok(())
}

#[test]
fn hard_link_allocation_has_one_stable_owner_across_subtree_replacements() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    fs::create_dir(&b)?;
    fs::create_dir(&a)?;
    fs::write(b.join("image"), vec![0x2a; 256 * 1024])?;
    fs::hard_link(b.join("image"), a.join("another"))?;
    fs::hard_link(b.join("image"), b.join("twin"))?;
    let tree = run(dir.path());
    assert_eq!(tree.aliases(), 2);
    let one = tree[named(&tree, "a/another")];
    assert!(one.is_linked() && !one.is_alias());
    assert!(one.size(Allocated) > 0);
    assert_eq!(tree[ROOT].size(Allocated), one.size(Allocated));
    assert_eq!(tree[ROOT].size(Logical), 3 * 256 * 1024);
    assert_eq!(tree[named(&tree, "b/image")].size(Allocated), 0);
    fs::remove_file(a.join("another"))?;
    // A change outside the requested branch must not appear until a full scan.
    fs::write(b.join("unrelated"), b"new")?;
    let next = rescan(
        &tree,
        named(&tree, "a"),
        &Options::default(),
        &Progress::default(),
    )?;
    assert_eq!(next.aliases(), 1);
    assert_eq!(next[ROOT].size(Allocated), one.size(Allocated));
    assert_eq!(next[ROOT].files(), 2);
    assert_eq!(
        next[named(&next, "b/image")].size(Allocated),
        one.size(Allocated)
    );
    assert_eq!(run(dir.path())[ROOT].files(), 3);
    Ok(())
}

#[test]
fn omitted_contents_and_changed_files_are_protected() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir_all(root.join("a/hidden"))?;
    fs::create_dir_all(root.join("b/hidden"))?;
    fs::write(root.join("a/hidden/a.bin"), b"omit")?;
    fs::write(root.join("b/hidden/a.bin"), b"keep")?;
    fs::write(root.join("a/test.tmp"), b"omit")?;
    fs::write(root.join("a/test.txt"), b"old")?;
    let options = Options {
        patterns: vec!["*.tmp".into(), "a/hidden".into()],
        threads: Some(1),
    };
    let tree = scan(root, &options, &Progress::default())?;
    assert_eq!(tree.omissions().excluded, 2);
    assert_eq!(tree[ROOT].files(), 2);
    assert!(tree[named(&tree, "a")].partial());
    assert!(!tree[named(&tree, "b")].partial());
    assert!(tree.verify(named(&tree, "a"), true).is_err());
    let file = named(&tree, "a/test.txt");
    fs::write(root.join("a/test.txt"), b"replaced")?;
    assert!(tree.verify(file, true).is_err());
    fs::write(root.join("a/hidden/ignored"), b"omit again")?;
    let a = named(&tree, "a");
    let next = rescan(&tree, a, &options, &Progress::default())?;
    assert_eq!(next.omissions().excluded, 2);
    assert_eq!(next[ROOT].size(Logical), 12);
    assert!(rescan(&tree, a, &Options::default(), &Progress::default()).is_err());
    Ok(())
}

#[test]
fn invalid_requests_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let progress = Progress::default();
    progress.cancel();
    assert_eq!(
        scan(dir.path(), &Options::default(), &progress)
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
    assert!(
        scan(
            &dir.path().join("missing"),
            &Options::default(),
            &Progress::default()
        )
        .is_err()
    );
    assert!(
        Options {
            patterns: vec!["[".into()],
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    let t = run(dir.path());
    assert_eq!(t[ROOT].files(), 0);
    assert_eq!(t[ROOT].share(Logical, &t[ROOT]), 0.);
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn sparse_file_exceeds_four_gib_without_using_four_gib() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("large.bin");
    let file = fs::File::create(&path)?;
    #[cfg(windows)]
    assert!(
        std::process::Command::new("fsutil")
            .args(["sparse", "setflag"])
            .arg(&path)
            .output()?
            .status
            .success()
    );
    file.set_len((1u64 << 33) + 37)?;
    drop(file);
    let tree = run(dir.path());
    assert_eq!(tree[ROOT].size(Logical), (1u64 << 33) + 37);
    assert_eq!(tree[ROOT].size(Allocated), 0);
    Ok(())
}

#[cfg(windows)]
#[test]
fn unpaired_utf16_stays_lossless() -> io::Result<()> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    let dir = tempfile::tempdir()?;
    let invalid = OsString::from_wide(&[0x61, 0xd812, 0x62]);
    fs::write(dir.path().join(&invalid), b"test")?;
    let tree = run(dir.path());
    assert_eq!(tree.os_name(1), invalid);
    assert_eq!(fs::read(tree.path(1))?, b"test");
    Ok(())
}

#[cfg(any(windows, unix))]
#[test]
fn unreadable_directory_is_reported_without_losing_siblings() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let locked = dir.path().join("unreadable");
    fs::create_dir(&locked)?;
    fs::write(locked.join("hidden"), b"secret")?;
    fs::write(dir.path().join("visible"), b"readable")?;
    // This ACL applies solely to a disposable directory. Restore before asserting.
    #[cfg(windows)]
    let acl = |args: &[&str]| {
        std::process::Command::new("icacls")
            .arg(&locked)
            .args(args)
            .output()
    };
    #[cfg(windows)]
    assert!(acl(&["/deny", "*S-1-1-0:(RD)"])?.status.success());
    #[cfg(unix)]
    let original = fs::metadata(&locked)?.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))?;
        // Root or a privileged test runner can still enumerate the directory.
        if fs::read_dir(&locked).is_ok() {
            fs::set_permissions(&locked, original)?;
            return Ok(());
        }
    }
    let result = scan(dir.path(), &Options::default(), &Progress::default());
    let denied_root = scan(&locked, &Options::default(), &Progress::default());
    #[cfg(windows)]
    assert!(acl(&["/remove:d", "*S-1-1-0"])?.status.success());
    #[cfg(unix)]
    fs::set_permissions(&locked, original)?;
    let tree = result?;
    assert_eq!(tree.omissions().errors, 1);
    assert_eq!(tree[ROOT].size(Logical), 8);
    assert_eq!(tree.problems()[0].folder, named(&tree, "unreadable"));
    assert!(tree[ROOT].partial());
    assert!(denied_root.is_err());
    let next = rescan(
        &tree,
        named(&tree, "unreadable"),
        &Options::default(),
        &Progress::default(),
    )?;
    assert!(!next[ROOT].partial());
    assert_eq!(next[ROOT].size(Logical), 14);
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn apfs_batch_matches_stat_across_multiple_buffers() -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, symlink};

    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    for n in 0..900 {
        let name = format!("côté, 旅行 {n:04}.bin");
        fs::write(dir.join(name), vec![0xa5; n % 59])?;
    }
    let audio = dir.join("sound");
    fs::write(&audio, b"data")?;
    fs::write(audio.join("..namedfork/rsrc"), vec![2; 9200])?;
    fs::create_dir(dir.join("empty"))?;
    symlink(&audio, dir.join("shortcut"))?;
    let tree = run(dir);
    assert_eq!(tree[ROOT].files(), 901);
    assert_eq!(tree[ROOT].folders(), 1);
    assert_eq!(tree.omissions().links, 1);
    assert_eq!(tree.omissions().errors, 0);
    let mut logical = 0;
    let mut allocated = 0;
    for id in tree.ids().skip(1) {
        let meta = fs::symlink_metadata(tree.verify(id, false)?)?;
        if meta.is_file() {
            assert_eq!(tree[id].size(Logical), meta.len());
            assert_eq!(tree[id].size(Allocated), meta.blocks() * 512);
            assert_eq!(tree[id].modified(), meta.mtime());
            logical += meta.len();
            allocated += meta.blocks() * 512;
        }
    }
    assert_eq!(tree[ROOT].size(Logical), logical);
    assert_eq!(tree[ROOT].size(Allocated), allocated);
    Ok(())
}

#[test]
fn link_cycles_are_skipped() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let back = dir.path().join("back");
    #[cfg(windows)]
    {
        let output = std::process::Command::new("powershell.exe")
            .env("DISKGLINT_TEST_LINK",&back).env("DISKGLINT_TEST_PARENT",dir.path())
            .args(["-NoProfile","-NonInteractive","-Command",
                "New-Item -ItemType Junction -Path $env:DISKGLINT_TEST_LINK -Target $env:DISKGLINT_TEST_PARENT -ErrorAction Stop"]).output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), &back)?;
    let tree = run(dir.path());
    assert_eq!(tree.len(), 1);
    assert_eq!(tree.omissions().links, 1);
    Ok(())
}

#[test]
fn recycle_preflight_checks_descendants_and_report_is_spreadsheet_safe() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let nested = dir.path().join("a/b/c");
    fs::create_dir_all(&nested)?;
    let file = nested.join("=2+3,calc.txt");
    fs::write(&file, b"four")?;
    let tree = run(dir.path());
    let folder = named(&tree, "a");
    verify_trash(&tree, folder, &Progress::default())?;
    fs::write(&file, b"new contents")?;
    assert!(verify_trash(&tree, folder, &Progress::default()).is_err());
    let mut report = Vec::new();
    export_csv(&tree, named(&tree, "a/b/c"), &mut report)?;
    let rows = csv::Reader::from_reader(&report[..])
        .records()
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[1][0], "'=2+3,calc.txt");
    assert_eq!(&rows[1][2], "4");
    Ok(())
}

#[test]
fn deep_hard_links_pick_the_first_component_path_regardless_of_worker_order() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let original = temp.path().join("a.sibling");
    fs::write(&original, b"payload")?;
    for dir in [
        "a/nested/next",
        "a/second",
        "other/elsewhere",
        "a.sorts_later",
    ] {
        fs::create_dir_all(temp.path().join(dir))?;
        fs::hard_link(&original, temp.path().join(dir).join("linked"))?;
    }
    for threads in [1, 8] {
        let tree = scan(
            temp.path(),
            &Options {
                threads: Some(threads),
                ..Options::default()
            },
            &Progress::default(),
        )?;
        let files: Vec<_> = tree.ids().filter(|&id| !tree[id].is_dir()).collect();
        let first = *files.iter().min_by_key(|&&id| tree.path(id)).unwrap();
        assert_eq!(tree.aliases(), 4);
        for id in files {
            assert_eq!(tree[id].is_alias(), id != first);
        }
    }
    Ok(())
}

#[test]
fn rescan_after_concurrent_moves_matches_the_settled_folder() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let base = temp.path();
    for i in 0..40 {
        let dir = base.join(format!("part-{i}"));
        fs::create_dir(&dir)?;
        fs::write(dir.join("fixed"), b"123")?;
    }
    let from = base.join("part-0/in-transit");
    let to = base.join("part-39/in-transit");
    fs::write(&from, b"moving")?;
    let progress = Progress::default();
    let observed = std::thread::scope(|s| -> io::Result<_> {
        let worker = s.spawn(|| scan(base, &Options::default(), &progress));
        for _ in 0..100 {
            fs::rename(&from, &to)?;
            fs::rename(&to, &from)?;
            if worker.is_finished() {
                break;
            }
        }
        worker.join().unwrap()
    })?;
    // A live walk can catch a name on either side of a move. The stable
    // entries must survive, and a rescan must not retain the old location.
    assert_eq!(observed[ROOT].folders(), 40);
    assert!(observed[ROOT].files() >= 40);
    assert_eq!(progress.stage().fraction(), 1.);
    fs::rename(&from, &to)?;
    let settled = rescan(&observed, ROOT, &Options::default(), &progress)?;
    assert_eq!(settled[ROOT].files(), 41);
    assert_eq!(settled[ROOT].size(Logical), 126);
    assert_eq!(settled.omissions().total(), 0);
    assert!(
        settled
            .find(&settled.root().join("part-0/in-transit"))
            .is_none()
    );
    assert!(
        settled
            .find(&settled.root().join("part-39/in-transit"))
            .is_some()
    );
    assert_eq!(progress.files(), 41);
    Ok(())
}
