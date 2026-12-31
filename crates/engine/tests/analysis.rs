use diskglint_engine::{
    Category, Column, Index, Metric, Options, Progress, Query, ROOT, View, scan,
};
use std::{fs, io};

fn sample() -> io::Result<Index> {
    let temp = tempfile::tempdir()?;
    let folder = temp.path().join("Videos");
    fs::create_dir(&folder)?;
    fs::write(folder.join("cloud.Mp4"), [0; 40])?;
    fs::write(folder.join("wind.mp4"), [0; 55])?;
    fs::write(temp.path().join("notes.PDF"), [0; 30])?;
    fs::write(temp.path().join("LICENSE"), [0; 2])?;
    let tree = scan(temp.path(), &Options::default(), &Progress::default())?;
    Ok(Index::new(tree.into(), ROOT, Metric::Logical))
}

#[test]
fn nested_tree_and_ranked_views_share_ids() -> io::Result<()> {
    let index = sample()?;
    let folder = index.children(ROOT)[0];
    let large = index.children(folder)[0];
    assert_eq!(index.tree.name(large), "wind.mp4");
    let mut query = Query::default();
    assert_eq!(index.list(query.clone()).rows, index.children(ROOT));
    query.expanded.insert(folder);
    let expanded = index.list(query.clone());
    assert_eq!(expanded.rows.len(), 5);
    assert_eq!(expanded.position(large), Some(1));
    assert_eq!(expanded.depth(1), 1);
    query.view = View::Files;
    let files = index.list(query.clone());
    assert_eq!(files.rows[0], large);
    assert_eq!(files.rows.len(), 4);
    assert!(files.rows.iter().all(|&id| !index.tree[id].is_dir()));
    query.view = View::Folders;
    assert_eq!(index.list(query).rows, vec![folder]);
    Ok(())
}

#[test]
fn types_search_and_zoom_keep_the_correct_denominator() -> io::Result<()> {
    let index = sample()?;
    let folder = index.children(ROOT)[0];
    let ext = &index.types[index.type_order[0]];
    assert_eq!(ext.category, Category::Video);
    assert_eq!(ext.count, 2);
    assert_eq!(ext.bytes, 95);
    assert!((index.share(folder) - 95. / 127.).abs() < 1e-10);
    let mut query = Query {
        extension: Some("mp4".into()),
        minimum: 45,
        ..Default::default()
    };
    let matches = index.list(query.clone());
    assert_eq!(matches.rows.len(), 1);
    assert!(matches.highlighted(folder));
    assert!(!matches.highlighted(index.children(ROOT)[1]));
    query.clear_filters();
    query.text = "CloUD".into();
    assert_eq!(index.list(query).rows[0], index.children(folder)[1]);
    let zoom = Index::new(index.tree.clone(), folder, Metric::Logical);
    assert_eq!(zoom.types.len(), 1);
    assert_eq!(zoom.types[0].bytes, 95);
    assert_eq!(zoom.share(folder), 1.);
    assert_eq!(zoom.list(Query::default()).rows.len(), 2);
    Ok(())
}

#[test]
fn sort_direction_and_empty_results() -> io::Result<()> {
    let index = sample()?;
    let mut q = Query::default();
    q.sort(Column::Name);
    assert_eq!(index.tree.name(index.list(q.clone()).rows[0]), "LICENSE");
    q.sort(Column::Name);
    assert_eq!(index.tree.name(index.list(q.clone()).rows[0]), "Videos");
    q.text = "impossible query".into();
    assert!(index.list(q).rows.is_empty());
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn mac_search_and_exclusions_match_equivalent_accents_without_renaming() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let nested = dir.path().join("de\u{301}cor");
    fs::create_dir(&nested)?;
    fs::write(nested.join("café.txt"), b"one")?;
    fs::write(dir.path().join("cafe\u{301}.jpg"), b"two")?;
    fs::write(dir.path().join("cafe.jpg"), b"plain")?;
    let p = Progress::default();
    let tree = scan(dir.path(), &Options::default(), &p)?;
    let index = Index::new(tree.into(), ROOT, Metric::Logical);
    for name in ["CAFÉ", "cafe\u{301}"] {
        let matches = index.list(Query {
            text: name.into(),
            ..Default::default()
        });
        assert_eq!(matches.rows.len(), 2, "{name:?}");
        for id in matches.rows {
            let path = index.tree.verify(id, true)?;
            assert_eq!(fs::metadata(path)?.len(), 3);
        }
    }
    let options = Options {
        patterns: vec!["décor/cafe\u{301}.txt".into(), "café.jpg".into()],
        ..Default::default()
    };
    let filtered = scan(dir.path(), &options, &p)?;
    assert_eq!(filtered.omissions().excluded, 2);
    assert_eq!(filtered[ROOT].files(), 1);
    assert_eq!(filtered[ROOT].size(Metric::Logical), 5);
    Ok(())
}

#[test]
fn very_wide_directories_support_virtual_position_lookups() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    for i in 0..4500 {
        fs::File::create(temp.path().join(format!("item-{i:04}")))?;
    }
    let tree = scan(temp.path(), &Options::default(), &Progress::default())?;
    let index = Index::new(tree.into(), ROOT, Metric::Allocated);
    let rows = index.list(Query::default());
    assert_eq!(rows.rows.len(), 4500);
    for (pos, &id) in rows.rows.iter().enumerate() {
        assert_eq!(rows.position(id), Some(pos));
        assert_eq!(index.share(id), 0.);
    }
    Ok(())
}

#[test]
fn progress_covers_real_work_and_cancellation_in_all_views() -> io::Result<()> {
    use diskglint_engine::Phase;
    let temp = tempfile::tempdir()?;
    for folder in ["a", "a/nested", "a.b", "z"] {
        fs::create_dir_all(temp.path().join(folder))?;
        fs::write(temp.path().join(folder).join("note.Md"), b"abc")?;
    }
    let p = Progress::default();
    let tree = scan(temp.path(), &Options::default(), &p)?;
    assert_eq!((p.files(), p.folders(), p.bytes()), (4, 5, 12));
    assert_eq!(p.phase(), Phase::Accounting);
    assert_eq!(p.stage().fraction(), 1.);
    assert!(p.location().is_none());
    let a = tree.find(&tree.root().join("a")).unwrap();
    let index = Index::with_progress(tree.into(), ROOT, Metric::Logical, &p)?;
    assert_eq!(p.phase(), Phase::Indexing);
    assert_eq!(p.stage().completed, 8);
    for view in [View::Tree, View::Files, View::Folders] {
        let listing = index.list_with_progress(
            Query {
                view,
                ..Default::default()
            },
            &p,
        )?;
        assert!(!listing.rows.is_empty());
        assert_eq!(p.phase(), Phase::Listing);
        assert_eq!(p.stage().fraction(), 1.);
    }
    let zoom = Index::with_progress(index.tree.clone(), a, Metric::Logical, &p)?;
    assert_eq!(p.stage().total, 3);
    let matches = zoom.list_with_progress(
        Query {
            text: "note".into(),
            ..Default::default()
        },
        &p,
    )?;
    assert_eq!(matches.rows.len(), 2);
    assert_eq!(p.stage().completed, 3);
    assert!(matches.highlighted(a));
    p.cancel();
    assert_eq!(
        index
            .list_with_progress(Query::default(), &p)
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
    assert_eq!(
        Index::with_progress(index.tree.clone(), ROOT, Metric::Logical, &p)
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
    Ok(())
}
