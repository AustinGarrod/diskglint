use crate::platform::{self, Entry, Kind};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::HashMap,
    ffi::{OsStr, OsString},
    fmt, io,
    ops::Range,
    path::{Path, PathBuf},
};

pub type Id = u32;
pub const ROOT: Id = 0;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Metric {
    #[default]
    Logical,
    Allocated,
}

impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Logical => "Logical",
            Self::Allocated => "On disk",
        }
    }
}

/// Human-readable paths never feed back into filesystem operations.
pub struct UserPath<'a>(pub &'a Path);

impl fmt::Display for UserPath<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.0.to_string_lossy();
        #[cfg(windows)]
        {
            if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
                return write!(f, r"\\{unc}");
            }
            if let Some(drive) = path.strip_prefix(r"\\?\")
                && drive.as_bytes().get(1) == Some(&b':')
            {
                return f.write_str(drive);
            }
        }
        f.write_str(&path)
    }
}

const DIRECTORY: u8 = 1;
const ALIAS: u8 = 2;
const ESTIMATE: u8 = 4;
const PARTIAL: u8 = 8;
const LINKED: u8 = 16;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub(crate) key: [u8; 16],
    pub(crate) logical: u64,
    pub(crate) disk: u64,
    pub(crate) stamp: i64,
    pub(crate) parent: Id,
    pub(crate) first: Id,
    pub(crate) count: u32,
    pub(crate) files: u32,
    pub(crate) folders: u32,
    offset: u32,
    flags: u8,
}

impl Node {
    pub fn parent(&self) -> Id {
        self.parent
    }
    pub fn children(&self) -> Range<Id> {
        self.first..self.first + self.count
    }
    pub fn is_dir(&self) -> bool {
        self.flags & DIRECTORY != 0
    }
    pub fn is_alias(&self) -> bool {
        self.flags & ALIAS != 0
    }
    pub fn is_linked(&self) -> bool {
        self.flags & LINKED != 0
    }
    pub fn estimated(&self) -> bool {
        self.flags & ESTIMATE != 0
    }
    pub fn partial(&self) -> bool {
        self.flags & PARTIAL != 0
    }
    pub fn files(&self) -> u32 {
        self.files
    }
    pub fn folders(&self) -> u32 {
        self.folders
    }
    pub fn modified(&self) -> i64 {
        self.stamp.div_euclid(10_000_000)
    }
    pub fn size(&self, metric: Metric) -> u64 {
        match metric {
            Metric::Logical => self.logical,
            Metric::Allocated if self.is_alias() => 0,
            Metric::Allocated => self.disk,
        }
    }
    pub fn share(&self, metric: Metric, scope: &Self) -> f64 {
        self.size(metric) as f64 / scope.size(metric).max(1) as f64
    }
    pub(crate) fn reset(&mut self) {
        self.flags &= !(ALIAS | PARTIAL | LINKED);
        if self.is_dir() {
            self.flags &= !ESTIMATE;
            self.logical = 0;
            self.disk = 0;
            self.files = 0;
            self.folders = 0;
        }
    }
    pub(crate) fn partial_result(&mut self) {
        self.flags |= PARTIAL;
    }
    pub(crate) fn link(&mut self, alias: bool) {
        self.flags |= LINKED;
        if alias {
            self.flags |= ALIAS;
        }
    }
    pub(crate) fn absorb(&mut self, child: Self) {
        self.flags |= child.flags & (PARTIAL | ESTIMATE);
        self.logical = self.logical.saturating_add(child.logical);
        self.disk = self.disk.saturating_add(child.size(Metric::Allocated));
        self.files += child.files;
        self.folders += child.folders + u32::from(child.is_dir());
    }
    pub(crate) fn from_entry(parent: Id, entry: &Entry) -> Self {
        let dir = entry.kind == Kind::Dir;
        Self {
            key: entry.key,
            logical: entry.logical,
            disk: entry.allocated.unwrap_or(entry.logical),
            stamp: entry.stamp,
            parent,
            first: 0,
            count: 0,
            files: u32::from(!dir),
            folders: 0,
            offset: 0,
            flags: if dir {
                DIRECTORY
            } else if entry.allocated.is_none() {
                ESTIMATE
            } else {
                0
            },
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Omissions {
    pub excluded: u64,
    pub links: u64,
    pub errors: u64,
}

impl Omissions {
    pub fn total(&self) -> u64 {
        self.errors + self.links + self.excluded
    }
    pub(crate) fn add(&mut self, other: &Self) {
        self.excluded += other.excluded;
        self.links += other.links;
        self.errors += other.errors;
    }
}

#[derive(Clone, Debug)]
pub struct Problem {
    pub folder: Id,
    pub name: Option<OsString>,
    pub message: String,
}

/// Every parent precedes its children. Siblings occupy one contiguous range.
/// A single byte arena stores lossless native names without per-name allocation.
#[derive(Debug, Default)]
pub struct Tree {
    pub(crate) root: PathBuf,
    pub(crate) device: u64,
    pub(crate) nodes: Vec<Node>,
    names: Vec<u8>,
    pub(crate) skipped: HashMap<Id, Omissions>,
    pub(crate) omissions: Omissions,
    pub(crate) problems: Vec<Problem>,
    pub(crate) aliases: u32,
    pub(crate) estimates: u32,
    pub(crate) patterns: Vec<String>,
}

impl std::ops::Index<Id> for Tree {
    type Output = Node;
    fn index(&self, index: Id) -> &Self::Output {
        &self.nodes[index as usize]
    }
}

impl Tree {
    pub(crate) fn new(path: &Path, device: u64, patterns: &[String]) -> Self {
        Self {
            root: path.to_owned(),
            device,
            patterns: patterns.to_vec(),
            ..Self::default()
        }
    }
    pub(crate) fn reserve(&mut self, count: usize, old: &Self) {
        self.nodes.reserve_exact(count);
        self.names
            .reserve_exact(old.names.len().min(count.saturating_mul(32)));
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
    pub fn ids(&self) -> Range<Id> {
        0..self.len() as Id
    }
    pub fn omissions(&self) -> &Omissions {
        &self.omissions
    }
    /// Items skipped directly in this folder, excluding its subfolders.
    pub fn folder_omissions(&self, folder: Id) -> Option<&Omissions> {
        self.skipped.get(&folder)
    }
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }
    pub fn aliases(&self) -> u32 {
        self.aliases
    }
    pub fn estimates(&self) -> u32 {
        self.estimates
    }
    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }
    pub fn arena_bytes(&self) -> usize {
        self.nodes.capacity() * size_of::<Node>() + self.names.capacity()
    }
    pub fn os_name(&self, id: Id) -> &OsStr {
        let start = self[id].offset as usize;
        let end = self
            .nodes
            .get(id as usize + 1)
            .map_or(self.names.len(), |n| n.offset as usize);
        // SAFETY: push() stores whole as_encoded_bytes slices from this process.
        // We only split at the exact boundaries where those OsStrs were appended.
        unsafe { OsStr::from_encoded_bytes_unchecked(&self.names[start..end]) }
    }
    pub fn name(&self, id: Id) -> Cow<'_, str> {
        self.os_name(id).to_string_lossy()
    }
    pub fn lineage(&self, mut id: Id) -> Vec<Id> {
        let mut result = vec![id];
        while id != ROOT {
            id = self[id].parent;
            result.push(id);
        }
        result.reverse();
        result
    }
    pub fn path(&self, id: Id) -> PathBuf {
        let mut path = self.root.clone();
        for part in self.lineage(id).into_iter().skip(1) {
            path.push(self.os_name(part));
        }
        path
    }
    pub fn find(&self, path: &Path) -> Option<Id> {
        path.strip_prefix(&self.root)
            .ok()?
            .iter()
            .try_fold(ROOT, |parent, name| {
                self[parent].children().find(|&id| self.os_name(id) == name)
            })
    }
    pub fn problem_path(&self, issue: &Problem) -> PathBuf {
        let mut path = self.path(issue.folder);
        if let Some(name) = &issue.name {
            path.push(name);
        }
        path
    }

    pub(crate) fn push(&mut self, mut node: Node, name: &OsStr) -> io::Result<Id> {
        let bytes = name.as_encoded_bytes();
        if self.nodes.len() >= u32::MAX as usize
            || self.names.len().saturating_add(bytes.len()) > u32::MAX as usize
        {
            return Err(io::Error::other(
                "Index capacity exceeded. Scan a smaller folder.",
            ));
        }
        let id = self.len() as Id;
        node.offset = self.names.len() as u32;
        self.names.extend_from_slice(bytes);
        self.nodes.push(node);
        Ok(id)
    }

    /// Recheck every path component below the resolved root. Never act on a
    /// display string, a replaced object, or a path redirected through a link.
    pub fn verify(&self, id: Id, for_trash: bool) -> io::Result<PathBuf> {
        if for_trash && (id == ROOT || self[id].partial()) {
            return Err(io::Error::other(
                "The scan root and incomplete folders are protected.",
            ));
        }
        let mut path = self.root.clone();
        for part in self.lineage(id) {
            if part != ROOT {
                path.push(self.os_name(part));
            }
            let (now, device) = platform::inspect(&path)?;
            let old = self[part];
            if now.kind == Kind::Skip
                || (now.kind == Kind::Dir) != old.is_dir()
                || device != self.device
                || now.key != old.key
                || (for_trash
                    && (old.key == [0; 16]
                        || (part == id
                            && (now.stamp != old.stamp
                                || (!old.is_dir() && now.logical != old.logical)))))
            {
                return Err(io::Error::other(
                    "This item changed or its identity cannot be verified. Rescan first.",
                ));
            }
        }
        Ok(path)
    }
}
