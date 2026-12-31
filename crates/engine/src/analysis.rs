//! Derived views share the same stable IDs. Construct these on a worker,
//! then pass the finished result to the renderer by reference.
use crate::{Id, Metric, Phase, Progress, ROOT, Tree, platform::matching_text};
use rayon::prelude::*;
use std::{
    borrow::Cow,
    cmp::Ordering,
    collections::{HashMap, HashSet},
    io,
    path::Path,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Video,
    Images,
    Audio,
    Documents,
    Archives,
    Apps,
    Code,
    Other,
}

impl Category {
    pub const ALL: [Self; 8] = [
        Self::Video,
        Self::Images,
        Self::Audio,
        Self::Documents,
        Self::Archives,
        Self::Apps,
        Self::Code,
        Self::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Images => "Images",
            Self::Audio => "Audio",
            Self::Documents => "Documents",
            Self::Archives => "Archives",
            Self::Apps => "Apps",
            Self::Code => "Code",
            Self::Other => "Other",
        }
    }
    pub fn from_extension(ext: &str) -> Self {
        match ext {
            "mp4" | "m4v" | "mov" | "avi" | "mkv" | "flv" | "webm" | "wmv" | "mpg" | "mpeg"
            | "mts" | "m2ts" | "vob" | "3gp" | "mxf" => Self::Video,
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "ico" | "heic" | "tif"
            | "tiff" | "psd" | "ai" | "raw" | "dng" | "cr2" | "nef" | "arw" | "avif" | "fig"
            | "afphoto" => Self::Images,
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "m4b" | "aif" | "aiff" | "wma"
            | "opus" | "alac" | "mid" => Self::Audio,
            "txt" | "md" | "rtf" | "csv" | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt"
            | "pptx" | "pages" | "key" | "numbers" | "epub" | "odt" | "ods" | "odp" => {
                Self::Documents
            }
            "7z" | "zip" | "rar" | "tar" | "gz" | "xz" | "tgz" | "bz2" | "zst" | "iso" | "dmg"
            | "cab" | "vhd" | "vhdx" | "vmdk" | "bak" | "wim" => Self::Archives,
            "app" | "exe" | "msi" | "dll" | "msix" | "pkg" | "apk" | "dylib" | "so" | "sys"
            | "jar" | "scr" | "pdb" => Self::Apps,
            "rs" | "kt" | "java" | "py" | "swift" | "ts" | "cpp" | "h" | "hpp" | "c" | "cs"
            | "js" | "jsx" | "tsx" | "html" | "css" | "go" | "json" | "xml" | "yml" | "yaml"
            | "sql" | "sh" | "toml" | "ps1" | "rb" | "lua" => Self::Code,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileType {
    pub extension: String,
    pub category: Category,
    pub count: u32,
    pub bytes: u64,
}

impl FileType {
    pub fn label(&self) -> String {
        if self.extension.is_empty() {
            "No extension".into()
        } else {
            format!(".{}", self.extension)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Tree,
    Files,
    Folders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Column {
    Name,
    #[default]
    Size,
    Files,
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TypeColumn {
    Extension,
    Files,
    #[default]
    Size,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub view: View,
    pub text: String,
    pub extension: Option<String>,
    pub minimum: u64,
    pub column: Column,
    pub ascending: bool,
    pub type_column: TypeColumn,
    pub type_ascending: bool,
    pub expanded: HashSet<Id>,
}

impl Query {
    pub fn filtered(&self) -> bool {
        !self.text.trim().is_empty() || self.extension.is_some() || self.minimum > 0
    }
    pub fn nested(&self) -> bool {
        self.view == View::Tree && !self.filtered()
    }
    pub fn clear_filters(&mut self) {
        self.extension = None;
        self.text.clear();
        self.minimum = 0;
    }
    pub fn sort(&mut self, column: Column) {
        self.ascending = if self.column == column {
            !self.ascending
        } else {
            column == Column::Name
        };
        self.column = column;
    }
    pub fn sort_types(&mut self, column: TypeColumn) {
        self.type_ascending = if self.type_column == column {
            !self.type_ascending
        } else {
            column == TypeColumn::Extension
        };
        self.type_column = column;
    }
}

fn positions_by_type(order: &[usize]) -> Vec<usize> {
    let mut positions = vec![0; order.len()];
    for (row, &kind) in order.iter().enumerate() {
        positions[kind] = row;
    }
    positions
}

#[derive(Debug)]
pub struct Index {
    pub tree: Arc<Tree>,
    pub scope: Id,
    pub metric: Metric,
    pub types: Vec<FileType>,
    pub type_order: Vec<usize>,
    type_positions: Vec<usize>,
    types_by_id: Vec<Id>,
    children: Vec<Id>,
    descendants: Vec<Id>,
}

fn compare_names(tree: &Tree, a: Id, b: Id) -> Ordering {
    let (a, b) = (
        tree.os_name(a).as_encoded_bytes(),
        tree.os_name(b).as_encoded_bytes(),
    );
    a.iter()
        .map(u8::to_ascii_lowercase)
        .cmp(b.iter().map(u8::to_ascii_lowercase))
        .then_with(|| a.cmp(b))
}

fn search_key(name: &str) -> Cow<'_, str> {
    // Avoid allocating a temporary lowercase string for each simple name
    // on every keystroke. Keep Unicode's full lowercase mapping otherwise.
    if name
        .bytes()
        .all(|b| b.is_ascii() && !b.is_ascii_uppercase())
    {
        return name.into();
    }
    matching_text(name).to_lowercase().into()
}

fn extension(name: &std::ffi::OsStr) -> Cow<'_, str> {
    // Each name in the arena is already a single path component. In the
    // common case only the extension needs to be decoded.
    let bytes = name.as_encoded_bytes();
    match bytes.iter().rposition(|&byte| byte == b'.') {
        None | Some(0) => "".into(),
        Some(dot) => match std::str::from_utf8(&bytes[dot + 1..]) {
            Ok(ext) => ext.into(),
            Err(_) => Path::new(name)
                .extension()
                .unwrap_or_default()
                .to_string_lossy(),
        },
    }
}

impl Index {
    pub fn new(tree: Arc<Tree>, scope: Id, metric: Metric) -> Self {
        Self::with_progress(tree, scope, metric, &Progress::default())
            .expect("private progress cannot be cancelled")
    }

    pub fn with_progress(
        tree: Arc<Tree>,
        scope: Id,
        metric: Metric,
        progress: &Progress,
    ) -> io::Result<Self> {
        progress.check()?;
        let count = if tree[scope].is_dir() {
            (tree[scope].files() + tree[scope].folders()) as usize
        } else {
            0
        };
        progress.begin(Phase::Sorting, count);
        let mut children: Vec<Id> = tree.ids().collect();
        let mut descendants = Vec::new();
        let order = |&a: &Id, &b: &Id| {
            tree[b]
                .size(metric)
                .cmp(&tree[a].size(metric))
                .then_with(|| compare_names(&tree, a, b))
        };
        if scope == ROOT {
            // Siblings occupy a contiguous interval and parents precede
            // children. Sort independent intervals together in batches.
            let block = |id: Id| tree[tree[id].parent()].first / 16384;
            children[1..]
                .par_chunk_by_mut(|&a, &b| block(a) == block(b))
                .try_for_each(|batch| {
                    progress.check()?;
                    for list in batch.chunk_by_mut(|&a, &b| tree[a].parent() == tree[b].parent()) {
                        list.par_sort_unstable_by(order);
                    }
                    progress.increment(batch.len())
                })?;
        } else {
            // A zoomed scope can contain non-contiguous ranges.
            descendants.reserve(count);
            let mut pending = vec![scope];
            while let Some(id) = pending.pop() {
                let range = tree[id].children();
                let list = &mut children[range.start as usize..range.end as usize];
                list.par_sort_unstable_by(order);
                descendants.extend_from_slice(list);
                pending.extend(list.iter().copied().filter(|&child| tree[child].is_dir()));
                progress.advance(descendants.len())?;
            }
        }
        progress.begin(Phase::Indexing, count);
        let mut types_by_id = vec![Id::MAX; tree.len()];
        let mut types: Vec<FileType> = Vec::new();
        let mut by_ext: HashMap<String, u32> = HashMap::new();
        // At the root an arena-order walk has better locality. No separate
        // descendant ID array is needed for the listing either.
        let whole_tree = if scope == ROOT { count } else { 0 };
        let ids = tree
            .ids()
            .skip(1)
            .take(whole_tree)
            .chain(descendants.iter().copied());
        for (i, child) in ids.enumerate() {
            if i % 4096 == 0 {
                progress.advance(i)?;
            }
            let node = tree[child];
            if !node.is_dir() {
                let raw = extension(tree.os_name(child));
                let slot = if let Some(&slot) = by_ext.get(raw.as_ref()) {
                    slot
                } else {
                    let ext = search_key(&raw).into_owned();
                    let slot = *by_ext.entry(ext.clone()).or_insert_with(|| {
                        let slot = types.len() as u32;
                        types.push(FileType {
                            category: Category::from_extension(&ext),
                            extension: ext,
                            count: 0,
                            bytes: 0,
                        });
                        slot
                    });
                    if *raw != types[slot as usize].extension {
                        by_ext.insert(raw.into_owned(), slot);
                    }
                    slot
                };
                types_by_id[child as usize] = slot;
                let row = &mut types[slot as usize];
                row.count += 1;
                row.bytes = row.bytes.saturating_add(node.size(metric));
            }
        }
        let mut type_order: Vec<_> = (0..types.len()).collect();
        type_order.sort_unstable_by(|&a, &b| {
            types[b]
                .bytes
                .cmp(&types[a].bytes)
                .then_with(|| types[a].extension.cmp(&types[b].extension))
        });
        let type_positions = positions_by_type(&type_order);
        progress.advance(count)?;
        Ok(Self {
            tree,
            scope,
            metric,
            types,
            type_order,
            type_positions,
            types_by_id,
            children,
            descendants,
        })
    }

    pub fn file_type(&self, id: Id) -> Option<&FileType> {
        self.types.get(self.types_by_id[id as usize] as usize)
    }
    pub fn children(&self, id: Id) -> &[Id] {
        let range = self.tree[id].children();
        &self.children[range.start as usize..range.end as usize]
    }
    pub fn size(&self, id: Id) -> u64 {
        self.tree[id].size(self.metric)
    }
    pub fn share(&self, id: Id) -> f64 {
        self.tree[id].share(self.metric, &self.tree[self.scope])
    }

    fn sort(&self, ids: &mut [Id], query: &Query) {
        let tree = &self.tree;
        ids.par_sort_unstable_by(|&a, &b| {
            let ord = match query.column {
                Column::Size => self.size(a).cmp(&self.size(b)),
                Column::Name => compare_names(tree, a, b),
                Column::Files => tree[a].files().cmp(&tree[b].files()),
                Column::Modified => tree[a].stamp.cmp(&tree[b].stamp),
            };
            (if query.ascending { ord } else { ord.reverse() })
                .then_with(|| compare_names(tree, a, b))
                .then_with(|| a.cmp(&b))
        });
    }

    pub fn list(&self, query: Query) -> Listing {
        self.list_with_progress(query, &Progress::default())
            .expect("private progress cannot be cancelled")
    }

    pub fn list_with_progress(&self, query: Query, progress: &Progress) -> io::Result<Listing> {
        progress.check()?;
        let descendants = if self.scope == ROOT {
            &self.children[1..]
        } else {
            &self.descendants
        };
        progress.begin(Phase::Listing, descendants.len());
        let mut rows = Vec::new();
        let mut depths = Vec::new();
        let mut highlights = Vec::new();
        let mut type_matches = Vec::new();
        let mut positions = Vec::new();
        if query.nested() {
            let mut pending = vec![(self.scope, 0u32)];
            let mut considered = 0;
            // Use explicit iterators for arbitrary depth and avoid path reconstruction.
            while let Some((id, depth)) = pending.pop() {
                if id != self.scope {
                    if rows.len() % 4096 == 0 {
                        progress.advance(considered)?;
                    }
                    considered += 1;
                    rows.push(id);
                    depths.push(depth - 1);
                    if !query.expanded.contains(&id) {
                        let node = self.tree[id];
                        if node.is_dir() {
                            considered += (node.files() + node.folders()) as usize;
                        }
                        continue;
                    }
                }
                let from = pending.len();
                pending.extend(self.children(id).iter().rev().map(|&n| (n, depth + 1)));
                if query.column != Column::Size || query.ascending {
                    let mut sorted = self.children(id).to_vec();
                    self.sort(&mut sorted, &query);
                    for (slot, child) in pending[from..].iter_mut().zip(sorted.into_iter().rev()) {
                        slot.0 = child;
                    }
                }
            }
        } else {
            let text = search_key(query.text.trim());
            if query.filtered() {
                highlights.resize(self.tree.len(), false);
                type_matches.resize(self.types.len(), false);
            }
            for (i, &id) in descendants.iter().enumerate() {
                if i % 4096 == 0 {
                    progress.advance(i)?;
                }
                let n = self.tree[id];
                if (query.view == View::Files && n.is_dir())
                    || (query.view == View::Folders && !n.is_dir())
                    || self.size(id) < query.minimum
                {
                    continue;
                }
                if let Some(ref target) = query.extension
                    && self.file_type(id).is_none_or(|ty| ty.extension != *target)
                {
                    continue;
                }
                if !text.is_empty() && !search_key(&self.tree.name(id)).contains(text.as_ref()) {
                    continue;
                }
                rows.push(id);
                if !highlights.is_empty() {
                    highlights[id as usize] = true;
                    if !n.is_dir() {
                        type_matches[self.types_by_id[id as usize] as usize] = true;
                    }
                }
            }
            if !highlights.is_empty() {
                // Every ancestor appears before its descendants in this traversal.
                for &id in descendants.iter().rev() {
                    if highlights[id as usize] {
                        highlights[self.tree[id].parent() as usize] = true;
                    }
                }
            }
            progress.check()?;
            self.sort(&mut rows, &query);
        }
        if rows.len() > 4096 {
            positions.resize(self.tree.len(), Id::MAX);
            for (i, &id) in rows.iter().enumerate() {
                positions[id as usize] = i as Id;
            }
        }
        // The treemap always packs types by decreasing weight. Sorting the
        // legend must not move the user's spatial landmarks.
        let sorted_types = if query.type_column == TypeColumn::Size && !query.type_ascending {
            None
        } else {
            let mut order = self.type_order.clone();
            order.par_sort_unstable_by(|&a, &b| {
                let (a, b) = (&self.types[a], &self.types[b]);
                let sort = match query.type_column {
                    TypeColumn::Extension => a.extension.cmp(&b.extension),
                    TypeColumn::Files => a.count.cmp(&b.count),
                    TypeColumn::Size => a.bytes.cmp(&b.bytes),
                };
                (if query.type_ascending {
                    sort
                } else {
                    sort.reverse()
                })
                .then_with(|| a.extension.cmp(&b.extension))
            });
            let positions = positions_by_type(&order);
            Some((order, positions))
        };
        progress.advance(descendants.len())?;
        Ok(Listing {
            query,
            rows,
            depths,
            highlights,
            type_matches,
            sorted_types,
            positions,
        })
    }
}

#[derive(Debug, Default)]
pub struct Listing {
    pub query: Query,
    pub rows: Vec<Id>,
    depths: Vec<u32>,
    highlights: Vec<bool>,
    type_matches: Vec<bool>,
    sorted_types: Option<(Vec<usize>, Vec<usize>)>,
    positions: Vec<Id>,
}

impl Listing {
    pub fn type_order<'a>(&'a self, index: &'a Index) -> &'a [usize] {
        self.sorted_types
            .as_ref()
            .map_or(&index.type_order, |(order, _)| order)
    }
    pub fn type_position(&self, index: &Index, kind: usize) -> Option<usize> {
        self.sorted_types
            .as_ref()
            .map_or(&index.type_positions, |(_, positions)| positions)
            .get(kind)
            .copied()
    }
    pub fn type_row(&self, index: &Index, id: Id) -> Option<usize> {
        self.type_position(index, index.types_by_id[id as usize] as usize)
    }
    pub fn type_highlighted(&self, slot: usize) -> bool {
        self.type_matches.is_empty() || self.type_matches[slot]
    }
    pub fn depth(&self, row: usize) -> u32 {
        self.depths.get(row).copied().unwrap_or(0)
    }
    pub fn highlighted(&self, id: Id) -> bool {
        self.highlights.is_empty() || self.highlights[id as usize]
    }
    pub fn position(&self, id: Id) -> Option<usize> {
        if id == ROOT {
            return None;
        }
        if self.positions.is_empty() {
            return self.rows.iter().position(|&n| n == id);
        }
        self.positions
            .get(id as usize)
            .filter(|p| **p != Id::MAX)
            .map(|p| *p as usize)
    }
}
