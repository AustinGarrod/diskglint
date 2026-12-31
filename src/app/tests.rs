use super::*;
use egui_kittest::Harness;

fn settle(h: &mut Harness<'_, App>) {
    let start = Instant::now();
    loop {
        h.step();
        let app = h.state();
        if app.loaded && app.running.is_none() && app.requested.is_none() && app.delay.is_none() {
            h.run_steps(3);
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(40),
            "worker failed to settle"
        );
        std::thread::sleep(Duration::from_millis(6));
    }
}

#[test]
#[ignore = "uses a real folder and a local GPU to render documentation"]
fn render_desktop() {
    let path = PathBuf::from(std::env::var_os("DISKGLINT_SAMPLE").expect("sample folder"));
    let output = PathBuf::from(std::env::var_os("DISKGLINT_IMAGES").expect("image folder"));
    assert!(path.is_dir());
    std::fs::create_dir_all(&output).unwrap();
    for (name, theme, w, h, scale) in [
        ("dark", Theme::Dark, 1240., 810., 1.),
        ("light", Theme::Light, 1240., 810., 1.),
        ("compact", Theme::Light, 780., 500., 1.),
        ("retina", Theme::Dark, 1060., 670., 1.5),
    ] {
        let mut harness = Harness::builder()
            .with_size(vec2(w, h))
            .with_theme(theme)
            .with_pixels_per_point(scale)
            .with_render_cursor(false)
            .wgpu()
            .build_eframe(|cc| App::new(cc, Some(path.clone())));
        settle(&mut harness);
        harness.state_mut().prefs.appearance = if theme == Theme::Light {
            crate::preferences::Appearance::Light
        } else {
            crate::preferences::Appearance::Dark
        };
        theme::apply(&harness.ctx, &harness.state().prefs);
        harness.run_steps(5);
        let app = harness.state();
        assert!(app.data.is_some() || app.dialog.is_some());
        harness
            .render()
            .unwrap()
            .save(output.join(format!("{name}.png")))
            .unwrap();
        if std::env::var_os("DISKGLINT_DETAILS").is_some() && matches!(name, "compact" | "light") {
            let snap = |h: &mut Harness<'_, App>, which: &str| {
                if which != "context" {
                    h.event(egui::Event::PointerGone);
                }
                h.run_steps(7);
                h.render()
                    .unwrap()
                    .save(output.join(format!("{name}-{which}.png")))
                    .unwrap();
            };
            click(&mut harness, "Preferences");
            snap(&mut harness, "prefs");
            click(&mut harness, "Cancel");
            key(&mut harness, Key::ArrowDown);
            key(&mut harness, Key::ArrowRight);
            key(&mut harness, Key::ArrowRight);
            snap(&mut harness, "selected");
            key(&mut harness, Key::Space);
            snap(&mut harness, "details");
            key(&mut harness, Key::Escape);
            if name == "compact" {
                harness.state_mut().elapsed = Duration::from_secs(3662);
                harness.run_steps(3);
                snap(&mut harness, "elapsed");
                review_permanent(&mut harness, "Films, folder");
                snap(&mut harness, "permanent");
                click(&mut harness, "Cancel");
            }
            click(&mut harness, "Largest files");
            snap(&mut harness, "ranked");
            if name == "light" {
                harness.get_by_label_contains(".wav, 10 files").click();
                harness.run_steps(4);
                settle(&mut harness);
                snap(&mut harness, "filter");
                key(&mut harness, Key::Escape);
                click(&mut harness, "By type");
                snap(&mut harness, "types");
                click(&mut harness, "By folder");
                click(&mut harness, "Tree");
                harness
                    .get_by_label_contains("Films, folder")
                    .click_secondary();
                snap(&mut harness, "context");
                key(&mut harness, Key::Escape);
                harness.state_mut().dialog = Some(Dialog::Issues);
                snap(&mut harness, "issues");
            }
        }
        if std::env::var_os("DISKGLINT_DETAILS").is_some() {
            // Exercise the launch window without reading or publishing host volumes.
            let app = harness.state_mut();
            app.dialog = None;
            app.data = None;
            app.query = Query::default();
            let (drives, format) = if cfg!(target_os = "macos") {
                (
                    [
                        ("Macintosh HD", "/", 1024u64, 367u64),
                        ("Studio", "/Volumes/Studio", 2000, 91),
                        ("Archive", "/Volumes/Archive", 4000, 3220),
                    ],
                    "APFS",
                )
            } else {
                (
                    [
                        ("Windows", "C:\\", 1024, 367),
                        ("Studio", "D:\\", 2000, 91),
                        ("Archive", "E:\\", 4000, 3220),
                    ],
                    "NTFS",
                )
            };
            app.volumes = Some(
                drives
                    .into_iter()
                    .map(|(label, path, total, free)| Volume {
                        path: path.into(),
                        label: label.into(),
                        format: format.into(),
                        total: total * 1_000_000_000_u64,
                        free: free * 1_000_000_000_u64,
                    })
                    .collect(),
            );
            harness.event(egui::Event::PointerGone);
            harness.run_steps(6);
            harness
                .render()
                .unwrap()
                .save(output.join(format!("{name}-drives.png")))
                .unwrap();
        }
    }
}

use egui_kittest::kittest::Queryable;
use std::fs;

fn fixture() -> (tempfile::TempDir, Harness<'static, App>) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().to_path_buf();
    fs::create_dir_all(path.join("Films")).unwrap();
    fs::create_dir_all(path.join("Photos")).unwrap();
    fs::write(path.join("Films/shore.mp4"), vec![1; 180_000]).unwrap();
    fs::write(path.join("Films/island.mov"), vec![2; 30_000]).unwrap();
    fs::write(path.join("Photos/lake.jpg"), vec![3; 45_000]).unwrap();
    fs::write(path.join("budget.csv"), vec![4; 8_001]).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(1120., 740.))
        .build_eframe(move |cc| App::new(cc, Some(path)));
    settle(&mut h);
    assert!(h.state().data.is_some());
    (temp, h)
}

fn click(h: &mut Harness<'_, App>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
    settle(h);
}
fn key(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    h.run_steps(3);
    settle(h);
}
fn point(h: &mut Harness<'_, App>, pos: Pos2) {
    h.hover_at(pos);
    h.drag_at(pos);
    h.drop_at(pos);
    h.run_steps(4);
    settle(h);
}

#[test]
fn tabs_metric_search_and_extension_filters() {
    let (_dir, mut h) = fixture();
    click(&mut h, "Largest files");
    let data = h.state().data.as_ref().unwrap();
    assert_eq!(data.list.rows.len(), 4);
    assert_eq!(data.index.tree.name(data.list.rows[0]), "shore.mp4");
    click(&mut h, "Largest folders");
    assert_eq!(h.state().data.as_ref().unwrap().list.rows.len(), 2);
    click(&mut h, "Tree");
    click(&mut h, "On disk");
    assert_eq!(
        h.state().data.as_ref().unwrap().index.metric,
        Metric::Allocated
    );
    click(&mut h, "Logical");
    h.get_by_label_contains(".mp4, 1 files").click();
    h.run_steps(4);
    settle(&mut h);
    let data = h.state().data.as_ref().unwrap();
    assert_eq!(data.list.rows.len(), 1);
    assert_eq!(data.list.query.extension.as_deref(), Some("mp4"));
    key(&mut h, Key::Escape);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    assert!(h.ctx.text_edit_focused());
    h.event(egui::Event::Text("ISLAND".into()));
    h.run_steps(3);
    settle(&mut h);
    let data = h.state().data.as_ref().unwrap();
    assert_eq!(data.list.rows.len(), 1);
    assert_eq!(data.index.tree.name(data.list.rows[0]), "island.mov");
    key(&mut h, Key::Escape);
    assert!(!h.state().query.filtered());
}

#[test]
fn keyboard_tree_navigation_and_zoom_history() {
    let (_dir, mut h) = fixture();
    key(&mut h, Key::ArrowDown);
    let folder = h.state().selected;
    assert_eq!(
        h.state().data.as_ref().unwrap().index.tree.name(folder),
        "Films"
    );
    key(&mut h, Key::ArrowRight);
    assert!(h.state().query.expanded.contains(&folder));
    key(&mut h, Key::ArrowRight);
    assert_ne!(h.state().selected, folder);
    key(&mut h, Key::ArrowLeft);
    assert_eq!(h.state().selected, folder);
    key(&mut h, Key::Enter);
    assert_eq!(h.state().data.as_ref().unwrap().index.scope, folder);
    click(&mut h, &toolbar::navigation_hint("Back", "Left"));
    assert_eq!(h.state().data.as_ref().unwrap().index.scope, ROOT);
    click(&mut h, &toolbar::navigation_hint("Forward", "Right"));
    assert_eq!(h.state().data.as_ref().unwrap().index.scope, folder);
    key(&mut h, Key::Backspace);
    assert_eq!(h.state().selected, folder);
    assert_eq!(h.state().data.as_ref().unwrap().index.scope, ROOT);
}

#[test]
fn mouse_map_selection_and_expand_panel() {
    let (_dir, mut h) = fixture();
    let rect = h.get_by_label_contains("Treemap. Use").rect();
    point(&mut h, rect.min + vec2(56., 56.));
    let app = h.state();
    let data = app.data.as_ref().unwrap();
    assert_eq!(data.index.tree.name(app.selected), "shore.mp4");
    assert!(data.list.position(app.selected).is_some());
    assert!(
        app.query
            .expanded
            .contains(&data.index.tree[app.selected].parent())
    );
    click(&mut h, "Expand treemap");
    assert!(h.state().map_max);
    key(&mut h, Key::Escape);
    assert!(!h.state().map_max);
}

#[test]
fn context_menus_refresh_only_the_target_and_cancel_is_non_destructive() {
    let (dir, mut h) = fixture();
    fs::write(dir.path().join("Films/new.mp4"), b"new").unwrap();
    fs::write(dir.path().join("Photos/new.jpg"), b"unrelated").unwrap();
    h.get_by_label_contains("Films, folder").click_secondary();
    h.run_steps(5);
    click(&mut h, "Rescan this folder");
    let data = h.state().data.as_ref().unwrap();
    assert_eq!(data.index.tree[ROOT].files(), 5);
    let change = h.state().change.as_ref().unwrap();
    assert_eq!(change.folder, "Films");
    assert_eq!(change.before.files(), 4);
    let before = change.before.size(Metric::Logical);
    let after = data.index.tree[ROOT].size(Metric::Logical);
    assert_eq!(h.state().prefs.delta(before, after), "+3 B");
    h.get_by_label_contains("budget.csv, file")
        .click_secondary();
    h.run_steps(5);
    click(&mut h, native::TRASH);
    assert!(matches!(
        h.state().dialog,
        Some(Dialog::Confirm(_, Removal::Recycle))
    ));
    click(&mut h, "Cancel");
    assert!(h.state().dialog.is_none());
    assert!(dir.path().join("budget.csv").is_file());
    key(&mut h, Key::F5);
    assert_eq!(h.state().data.as_ref().unwrap().index.tree[ROOT].files(), 6);
}

#[test]
fn preferences_help_details_and_reflow() {
    let (_dir, mut h) = fixture();
    click(&mut h, "Preferences");
    click(&mut h, "Light");
    click(&mut h, "Compact");
    click(&mut h, "Binary (GiB)");
    click(&mut h, "Save");
    assert!(h.state().prefs.compact && h.state().prefs.binary);
    assert_eq!(h.ctx.theme(), Theme::Light);
    h.set_size(vec2(780., 500.));
    h.run_steps(3);
    key(&mut h, Key::F1);
    assert!(matches!(h.state().dialog, Some(Dialog::Help)));
    key(&mut h, Key::Escape);
    assert!(h.state().dialog.is_none());
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::Space);
    assert!(matches!(h.state().dialog, Some(Dialog::Details(_))));
    click(&mut h, "Done");
    click(&mut h, "More actions");
    click(&mut h, "Hide file types");
    assert!(!h.state().prefs.show_types);
    click(&mut h, "More actions");
    click(&mut h, "Reset layout");
    assert!(h.state().prefs.show_types);
}

#[test]
fn map_modes_are_explicit_and_the_file_action_follows_the_selection() {
    let (_dir, mut h) = fixture();
    h.set_size(vec2(780., 500.));
    h.run_steps(3);
    click(&mut h, "By folder");
    assert!(!h.state().prefs.map_types);
    assert!(h.query_by_label(native::MANAGER).is_none());
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::ArrowRight);
    key(&mut h, Key::ArrowRight);
    assert!(h.get_by_label(native::MANAGER).rect().is_positive());
    let chosen = h.state().selected;
    click(&mut h, "Copy current folder path");
    assert_eq!(h.state().message.as_ref().unwrap().0, "Path copied");
    click(&mut h, "By type");
    click(&mut h, "By type");
    assert!(h.state().prefs.map_types);
    assert_eq!(h.state().selected, chosen);
    click(&mut h, "By folder");
    assert!(!h.state().prefs.map_types);
    assert_eq!(h.state().selected, chosen);
}

#[test]
fn resizing_panes_and_switching_to_extensions() {
    let (_dir, mut h) = fixture();
    for (name, offset) in [
        ("Resize treemap", vec2(0., -54.)),
        ("Resize file types", vec2(-70., 0.)),
    ] {
        let at = h.get_by_label(name).rect().center();
        h.hover_at(at);
        h.drag_at(at);
        h.run_steps(2);
        h.hover_at(at + offset);
        h.run_steps(3);
        h.drop_at(at + offset);
        h.run_steps(3);
        let moved = h.get_by_label(name).rect().center();
        assert!(
            moved.distance(at + offset) < 2.,
            "{name}: {at:?} -> {moved:?}"
        );
    }
    click(&mut h, "By type");
    assert!(h.state().prefs.map_types);
    let rect = h.get_by_label_contains("File type map.").rect();
    point(&mut h, rect.min + vec2(15., 15.));
    assert_eq!(h.state().query.extension.as_deref(), Some("mp4"));
    assert_eq!(h.state().data.as_ref().unwrap().list.rows.len(), 1);
    click(&mut h, "By folder");
    key(&mut h, Key::Escape);
    assert!(!h.state().query.filtered());
}

#[test]
fn invalid_exclusions_stay_visible_and_edits_apply_on_rescan() {
    let (_dir, mut h) = fixture();
    click(&mut h, "Preferences");
    let Some(Dialog::Preferences(prefs, _)) = &mut h.state_mut().dialog else {
        panic!()
    };
    prefs.exclusions = "[broken".into();
    click(&mut h, "Save");
    assert!(matches!(
        h.state().dialog,
        Some(Dialog::Preferences(_, Some(_)))
    ));
    assert!(h.state().prefs.exclusions.is_empty());
    let Some(Dialog::Preferences(prefs, _)) = &mut h.state_mut().dialog else {
        panic!()
    };
    prefs.exclusions = "*.mp4".into();
    click(&mut h, "Save");
    key(&mut h, Key::F5);
    let tree = &h.state().data.as_ref().unwrap().index.tree;
    assert_eq!(tree.omissions().excluded, 1);
    assert!(h.state().change.as_ref().unwrap().rules_changed);
    assert_eq!(tree[ROOT].files(), 3);
    let folder = tree.find(&tree.root().join("Films")).unwrap();
    h.set_size(vec2(780., 500.));
    h.state_mut().elapsed = Duration::from_secs(3662);
    h.run_steps(3);
    h.get_by_label_contains("Scan time 1h 01m 02s");
    h.get_by_label("Scan details, 1 skipped");
    h.state_mut().confirm(folder, Removal::Recycle);
    assert!(h.state().dialog.is_none());
    assert!(h.state().message.as_ref().unwrap().0.contains("skipped"));
}

#[test]
fn failed_scan_preserves_a_browsable_snapshot() {
    let (dir, mut h) = fixture();
    let original = h.state().data.clone().unwrap();
    h.state_mut()
        .start(Target::Open(dir.path().join("a missing folder")));
    settle(&mut h);
    assert!(matches!(h.state().dialog, Some(Dialog::Error(_))));
    click(&mut h, "Done");
    assert!(Arc::ptr_eq(&original, h.state().data.as_ref().unwrap()));
    click(&mut h, "Largest files");
    assert_eq!(h.state().data.as_ref().unwrap().list.rows.len(), 4);
}

#[test]
fn cancel_and_resume_while_the_scan_is_active() {
    let (_dir, mut h) = fixture();
    let original = h.state().data.clone().unwrap();
    let progress = Arc::new(Progress::default());
    // Hold the worker result until the interaction to avoid racing a fast SSD.
    h.state_mut().running = Some(Running {
        progress: progress.clone(),
        activity: Default::default(),
        started: Instant::now(),
        title: "Scanning test".into(),
        removing: false,
        refreshed: None,
    });
    h.run_steps(4);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(progress.cancelled());
    assert!(h.state().running.is_none());
    let ctx = h.ctx.clone();
    h.state_mut().event(
        &ctx,
        Event::Finished(progress.clone(), Err("late response".into())),
    );
    assert!(h.state().dialog.is_none());
    h.state().workers.scan(
        Target::Open(original.index.tree.root().into()),
        Preferences::default(),
        progress,
    );
    settle(&mut h);
    assert!(Arc::ptr_eq(&original, h.state().data.as_ref().unwrap()));
    assert!(h.state().dialog.is_none());
    key(&mut h, Key::F5);
    assert!(!Arc::ptr_eq(&original, h.state().data.as_ref().unwrap()));
}

#[test]
fn sorted_siblings_and_keyboard_order_agree() {
    let (_dir, mut h) = fixture();
    h.get_by_label_contains("Sort by Name").click();
    h.run_steps(4);
    settle(&mut h);
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::ArrowRight);
    key(&mut h, Key::ArrowRight);
    let app = h.state();
    assert_eq!(
        app.data.as_ref().unwrap().index.tree.name(app.selected),
        "island.mov"
    );
}

#[test]
#[ignore = "requires the million-file fixture created by the populate example"]
fn large_scan_stays_interactive() {
    let root = PathBuf::from(std::env::var_os("DISKGLINT_LARGE").expect("large fixture"));
    let (_dir, mut h) = fixture();
    let prior = h.state().data.clone().unwrap();
    h.state_mut().start(Target::Open(root.clone()));
    let progress = h.state().running.as_ref().unwrap().progress.clone();
    let start = Instant::now();
    let mut frames = 0;
    while progress.files() < 10_000 || frames < 3 {
        h.step();
        assert!(start.elapsed() < Duration::from_secs(15));
        assert!(h.state().running.is_some());
        frames += 1;
        std::thread::yield_now();
    }
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(progress.cancelled());
    settle(&mut h);
    assert!(Arc::ptr_eq(&prior, h.state().data.as_ref().unwrap()));
    eprintln!(
        "Cancelled after {} files and {frames} frames",
        progress.files()
    );

    h.state_mut().start(Target::Open(root));
    let start = Instant::now();
    let mut slowest = Duration::ZERO;
    frames = 0;
    while h.state().running.is_some() {
        let begin = Instant::now();
        h.step();
        frames += 1;
        slowest = slowest.max(begin.elapsed());
        assert!(start.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(5));
    }
    eprintln!(
        "Scan and initial view in {:?} across {frames} frames. Slowest step before GPU submission {slowest:?}",
        start.elapsed()
    );
    assert!(frames > 1);
    let index = &h.state().data.as_ref().unwrap().index;
    assert_eq!(index.tree[ROOT].files(), 1_000_000);
    assert_eq!(index.tree[ROOT].folders(), 4_000);
    click(&mut h, "Largest files");
    key(&mut h, Key::End);
    let data = h.state().data.as_ref().unwrap();
    assert_eq!(data.list.position(h.state().selected), Some(999_999));
    assert!(
        h.get_by_label_contains(&format!(
            "{}, file",
            data.index.tree.name(h.state().selected)
        ))
        .rect()
        .is_positive()
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    h.event(egui::Event::Text("asset-00139-".into()));
    h.run_steps(3);
    settle(&mut h);
    assert_eq!(h.state().data.as_ref().unwrap().list.rows.len(), 250);
}

#[test]
fn sorting_the_extension_list_preserves_map_order_and_filter_target() {
    let (_dir, mut h) = fixture();
    let index = h.state().data.as_ref().unwrap().index.clone();
    let original = index.type_order.clone();
    click(&mut h, "Sort types by Extension");
    let data = h.state().data.as_ref().unwrap();
    assert!(Arc::ptr_eq(&index, &data.index));
    let order = data.list.type_order(&index);
    assert_eq!(index.types[order[0]].extension, "csv");
    assert_eq!(index.type_order, original);
    assert_eq!(data.list.type_position(&index, original[0]), Some(3));
    click(&mut h, "By type");
    let at = h.get_by_label_contains("File type map.").rect().min + vec2(11., 18.);
    point(&mut h, at);
    assert_eq!(h.state().query.extension.as_deref(), Some("mp4"));
    click(&mut h, "Sort types by Files");
    assert_eq!(
        h.state().query.type_column,
        diskglint_engine::TypeColumn::Files
    );
    click(&mut h, "Sort by Share");
    assert!(h.state().query.ascending);
}

#[test]
fn mouse_selection_then_keys_and_breadcrumbs() {
    let (_dir, mut h) = fixture();
    h.get_by_label_contains("Films, folder").click();
    h.run_steps(3);
    key(&mut h, Key::Space);
    assert!(matches!(h.state().dialog, Some(Dialog::Details(_))));
    key(&mut h, Key::Escape);
    key(&mut h, Key::Enter);
    let data = h.state().data.as_ref().unwrap();
    assert_eq!(data.index.tree.name(data.index.scope), "Films");
    let root = data.index.tree.name(ROOT).to_string();
    click(&mut h, &root);
    assert_eq!(h.state().data.as_ref().unwrap().index.scope, ROOT);
}

#[test]
fn drive_selection_empty_folder_and_keyboard_minimum_filter() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(780., 500.))
        .build_eframe(|cc| App::new(cc, None));
    settle(&mut h);
    h.state_mut().volumes = Some(vec![Volume {
        path: dir.path().to_path_buf(),
        label: "Sample".into(),
        format: "Test".into(),
        total: 12_000_000,
        free: 5_000_000,
    }]);
    h.run_steps(3);
    h.get_by_label_contains("Scan Sample").click();
    h.run_steps(4);
    settle(&mut h);
    assert_eq!(h.state().data.as_ref().unwrap().index.tree.len(), 1);
    fs::write(dir.path().join("big"), vec![0; 1_100_000]).unwrap();
    fs::write(dir.path().join("small"), b"_").unwrap();
    key(&mut h, Key::F5);
    click(&mut h, "Filter files and folders");
    click(&mut h, "At least 1.0 MB");
    assert_eq!(h.state().data.as_ref().unwrap().list.rows.len(), 1);
    key(&mut h, Key::Escape);
    assert_eq!(h.state().data.as_ref().unwrap().list.rows.len(), 2);
    click(&mut h, "Scan a drive");
    click(&mut h, "Return to drives");
    assert!(h.state().data.is_none());
}

fn review_permanent(h: &mut Harness<'_, App>, item: &str) {
    h.get_by_label_contains(item).click_secondary();
    h.run_steps(5);
    click(h, "Delete permanently…");
    assert!(matches!(
        h.state().dialog,
        Some(Dialog::Confirm(_, Removal::Permanent))
    ));
    h.get_by_label_contains("can’t be undone");
}

#[test]
fn permanent_deletion_requires_its_own_confirmation_and_refreshes_the_parent() {
    let (dir, mut h) = fixture();
    h.set_size(vec2(780., 500.));
    h.run_steps(4);
    h.get_by_label_contains("budget.csv, file").click();
    h.run_steps(3);
    key(&mut h, Key::Delete);
    assert!(matches!(
        h.state().dialog,
        Some(Dialog::Confirm(_, Removal::Recycle))
    ));
    key(&mut h, Key::Escape);
    #[cfg(windows)]
    {
        h.key_press_modifiers(Modifiers::SHIFT, Key::Delete);
        h.run_steps(3);
        assert!(matches!(
            h.state().dialog,
            Some(Dialog::Confirm(_, Removal::Permanent))
        ));
        key(&mut h, Key::Escape);
        assert!(dir.path().join("budget.csv").is_file());
    }
    review_permanent(&mut h, "budget.csv, file");
    click(&mut h, "Cancel");
    assert!(dir.path().join("budget.csv").is_file());
    review_permanent(&mut h, "budget.csv, file");
    click(&mut h, "Delete permanently");
    assert!(h.state().dialog.is_none());
    assert!(!dir.path().join("budget.csv").try_exists().unwrap());
    assert_eq!(h.state().data.as_ref().unwrap().index.tree[ROOT].files(), 3);
    review_permanent(&mut h, "Films, folder");
    click(&mut h, "Delete permanently");
    assert!(h.state().dialog.is_none());
    assert!(!dir.path().join("Films").try_exists().unwrap());
    assert!(dir.path().join("Photos/lake.jpg").is_file());
    assert_eq!(h.state().data.as_ref().unwrap().index.tree[ROOT].files(), 1);
    assert_eq!(h.state().message.as_ref().unwrap().0, "Permanently deleted");
}

#[test]
fn changed_contents_are_rejected_after_confirmation() {
    let (dir, mut h) = fixture();
    review_permanent(&mut h, "Films, folder");
    fs::write(dir.path().join("Films/new.mp4"), b"new").unwrap();
    click(&mut h, "Delete permanently");
    assert!(matches!(h.state().dialog, Some(Dialog::Error(_))));
    assert!(dir.path().join("Films/shore.mp4").is_file());
    assert!(dir.path().join("Films/new.mp4").is_file());
    click(&mut h, "Done");
    h.state_mut().confirm(ROOT, Removal::Permanent);
    assert!(h.state().dialog.is_none());
}

#[cfg(windows)]
#[test]
fn partial_deletion_refreshes_and_reports_the_stop() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_dir, mut h) = fixture();
    review_permanent(&mut h, "Films, folder");
    let tree = &h.state().data.as_ref().unwrap().index.tree;
    let id = tree.find(&tree.root().join("Films")).unwrap();
    let last = tree[id].children().next_back().unwrap();
    let _busy = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(tree.path(last))
        .unwrap();
    click(&mut h, "Delete permanently");
    let Some(Dialog::Error(message)) = &h.state().dialog else {
        panic!("expected a partial deletion report")
    };
    assert!(message.contains("1 of 3 items"), "{message}");
    assert_eq!(h.state().data.as_ref().unwrap().index.tree[ROOT].files(), 3);
}
