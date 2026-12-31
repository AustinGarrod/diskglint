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
