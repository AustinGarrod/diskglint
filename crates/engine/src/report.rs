use crate::{Id, Metric, Tree, UserPath};
use std::{
    io::{self, Write},
    path::Path,
};

fn cell(path: &Path) -> String {
    let mut value = UserPath(path).to_string();
    if value
        .trim_start()
        .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        || value.starts_with(['\r', '\n', '\t'])
    {
        value.insert(0, '\'');
    }
    value
}

/// A flat, scoped spreadsheet report. Only relative paths leave the index.
/// Formula markers are escaped and sizes use exact decimal byte counts.
pub fn export_csv(tree: &Tree, scope: Id, writer: impl Write) -> io::Result<()> {
    let base = tree.path(scope);
    let mut output = csv::Writer::from_writer(writer);
    output.write_record([
        "Relative path",
        "Kind",
        "Logical bytes",
        "Allocated bytes",
        "Files",
        "Folders",
        "Modified Unix seconds",
        "Partial",
        "Estimated",
        "Shared allocation counted elsewhere",
    ])?;
    let mut pending = vec![scope];
    while let Some(id) = pending.pop() {
        let node = tree[id];
        let path = tree.path(id);
        let rel = if id == scope {
            ".".to_string()
        } else {
            cell(path.strip_prefix(&base).map_err(io::Error::other)?)
        };
        output.serialize((
            rel,
            if node.is_dir() { "Folder" } else { "File" },
            node.size(Metric::Logical),
            node.size(Metric::Allocated),
            node.files(),
            node.folders(),
            node.modified(),
            node.partial(),
            node.estimated(),
            node.is_alias(),
        ))?;
        pending.extend(node.children().rev());
    }
    output.flush()
}
