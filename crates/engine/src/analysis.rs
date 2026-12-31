//! Derived views share the same stable IDs. Construct these on a worker,
//! then pass the finished result to the renderer by reference.
use crate::{Id, Metric, ROOT, Tree};
use rayon::prelude::*;
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub view: View,
    pub text: String,
    pub extension: Option<String>,
    pub minimum: u64,
    pub column: Column,
    pub ascending: bool,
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

impl Index {
    pub fn new(tree: Arc<Tree>, scope: Id, metric: Metric) -> Self {
        let mut children: Vec<Id> = tree.ids().collect();
        let mut types_by_id = vec![Id::MAX; tree.len()];
        let mut types: Vec<FileType> = Vec::new();
        let mut by_ext: HashMap<String, u32> = HashMap::new();
        let mut descendants =
            Vec::with_capacity((tree[scope].files() + tree[scope].folders()) as usize);
        let mut pending = vec![scope];
        while let Some(id) = pending.pop() {
            let range = tree[id].children();
            let list = &mut children[range.start as usize..range.end as usize];
            list.par_sort_unstable_by(|&a, &b| {
                tree[b]
                    .size(metric)
                    .cmp(&tree[a].size(metric))
                    .then_with(|| compare_names(&tree, a, b))
            });
            for &child in list.iter() {
                descendants.push(child);
                let node = tree[child];
                if node.is_dir() {
                    pending.push(child);
                } else {
                    let raw = Path::new(tree.os_name(child))
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let slot = if let Some(&slot) = by_ext.get(raw.as_ref()) {
                        slot
                    } else {
                        let ext = raw.to_lowercase();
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
        }
        let mut type_order: Vec<_> = (0..types.len()).collect();
        type_order.sort_unstable_by(|&a, &b| {
            types[b]
                .bytes
                .cmp(&types[a].bytes)
                .then_with(|| types[a].extension.cmp(&types[b].extension))
        });
        let mut type_positions = vec![0; type_order.len()];
        for (i, &ty) in type_order.iter().enumerate() {
            type_positions[ty] = i;
        }
        Self {
            tree,
            scope,
            metric,
            types,
            type_order,
            type_positions,
            types_by_id,
            children,
            descendants,
        }
    }

    pub fn file_type(&self, id: Id) -> Option<&FileType> {
        self.types.get(self.types_by_id[id as usize] as usize)
    }
    pub fn type_row(&self, id: Id) -> Option<usize> {
        self.type_positions
            .get(self.types_by_id[id as usize] as usize)
            .copied()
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
        let mut rows = Vec::new();
        let mut depths = Vec::new();
        let mut highlights = Vec::new();
        let mut type_matches = Vec::new();
        let mut positions = Vec::new();
        if query.nested() {
            let mut pending = vec![(self.scope, 0u32)];
            // Use explicit iterators for arbitrary depth and avoid path reconstruction.
            while let Some((id, depth)) = pending.pop() {
                if id != self.scope {
                    rows.push(id);
                    depths.push(depth - 1);
                    if !query.expanded.contains(&id) {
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
            let text = query.text.trim().to_lowercase();
            if query.filtered() {
                highlights.resize(self.tree.len(), false);
                type_matches.resize(self.types.len(), false);
            }
            for &id in &self.descendants {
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
                if !text.is_empty() && !self.tree.name(id).to_lowercase().contains(&text) {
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
                for &id in self.descendants.iter().rev() {
                    if highlights[id as usize] {
                        highlights[self.tree[id].parent() as usize] = true;
                    }
                }
            }
            self.sort(&mut rows, &query);
        }
        if rows.len() > 4096 {
            positions.resize(self.tree.len(), Id::MAX);
            for (i, &id) in rows.iter().enumerate() {
                positions[id as usize] = i as Id;
            }
        }
        Listing {
            query,
            rows,
            depths,
            highlights,
            type_matches,
            positions,
        }
    }
}

#[derive(Debug, Default)]
pub struct Listing {
    pub query: Query,
    pub rows: Vec<Id>,
    depths: Vec<u32>,
    highlights: Vec<bool>,
    type_matches: Vec<bool>,
    positions: Vec<Id>,
}

impl Listing {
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
