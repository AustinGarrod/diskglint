use crate::{
    Id, Node, Omissions, Phase, Problem, Progress, ROOT, Tree,
    platform::{self, Entry, Kind},
    progress::MAX_WORKERS,
};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use rayon::Scope;
use std::{
    collections::{HashMap, VecDeque},
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

const PROBLEM_LIMIT: usize = 512;

#[derive(Default, Clone, Debug)]
pub struct Options {
    /// Empty selects a conservative default based on available parallelism.
    pub threads: Option<usize>,
    /// Globs containing a slash match paths relative to the original scan root.
    /// Other globs match a single file or folder name at any depth.
    pub patterns: Vec<String>,
}

struct Rules {
    names: GlobSet,
    paths: GlobSet,
}

fn matches_rule(rules: &GlobSet, path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    if let Some(text) = path.to_str() {
        return rules.is_match(platform::matching_text(text).as_ref());
    }
    rules.is_match(path)
}

impl Options {
    pub fn validate(&self) -> io::Result<()> {
        self.rules().map(drop)
    }

    fn rules(&self) -> io::Result<Rules> {
        let mut names = GlobSetBuilder::new();
        let mut paths = GlobSetBuilder::new();
        for pattern in &self.patterns {
            let pattern = pattern.trim().replace('\\', "/");
            if pattern.is_empty() {
                continue;
            }
            let pattern = platform::matching_text(&pattern);
            let glob = GlobBuilder::new(pattern.trim_start_matches('/'))
                .case_insensitive(cfg!(windows))
                .literal_separator(true)
                .build()
                .map_err(io::Error::other)?;
            if pattern.contains('/') {
                paths.add(glob);
            } else {
                names.add(glob);
            }
        }
        Ok(Rules {
            names: names.build().map_err(io::Error::other)?,
            paths: paths.build().map_err(io::Error::other)?,
        })
    }
}

pub fn scan(path: &Path, options: &Options, progress: &Progress) -> io::Result<Tree> {
    progress.check()?;
    // Resolve an explicitly selected root once. Descendant links are never followed.
    let root = fs::canonicalize(path)?;
    let mut tree = read(&root, &root, options, progress)?;
    account(&mut tree, progress)?;
    Ok(tree)
}

pub fn rescan(tree: &Tree, id: Id, options: &Options, progress: &Progress) -> io::Result<Tree> {
    progress.check()?;
    if id == ROOT {
        return scan(tree.root(), options, progress);
    }
    if !tree[id].is_dir() || options.patterns != tree.patterns {
        return Err(io::Error::other(
            "The exclusion rules changed or this is not a folder. Rescan the root.",
        ));
    }
    let path = tree.verify(id, false)?;
    let updated = read(&path, tree.root(), options, progress)?;
    if updated.device != tree.device || updated[ROOT].key != tree[id].key {
        return Err(io::Error::other(
            "Folder changed while rescanning. Rescan the parent.",
        ));
    }
    let mut next = splice(tree, id, &updated, progress)?;
    drop(updated);
    account(&mut next, progress)?;
    Ok(next)
}

#[cfg(windows)]
fn child_path(path: &Path, name: OsString) -> PathBuf {
    // Verbatim paths and a single validated directory entry need no
    // normalization. Avoid re-parsing the entire path for each child.
    let parent = path.as_os_str();
    let mut joined = OsString::with_capacity(parent.len() + 1 + name.len());
    joined.push(parent);
    if !parent.as_encoded_bytes().ends_with(b"\\") {
        joined.push("\\");
    }
    joined.push(name);
    joined.into()
}

#[cfg(not(windows))]
fn child_path(path: &Path, name: OsString) -> PathBuf {
    path.join(name)
}

fn read(path: &Path, base: &Path, options: &Options, progress: &Progress) -> io::Result<Tree> {
    progress.start_read();
    let (root, device) = platform::inspect(path)?;
    if root.kind != Kind::Dir {
        return Err(io::Error::other(if cfg!(target_os = "macos") {
            "Choose a folder or volume to scan."
        } else {
            "Choose a folder or drive to scan."
        }));
    }
    let rules = options.rules()?;
    let mut tree = Tree::new(path, device, &options.patterns);
    tree.push(Node::from_entry(ROOT, &root), &root.name)?;
    let threads = options
        .threads
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map_or(4, usize::from)
                .clamp(2, if cfg!(windows) { 12 } else { 8 })
        })
        .clamp(1, MAX_WORKERS);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("scan-{i}"))
        .build()
        .map_err(io::Error::other)?;
    let state = State {
        tree: Mutex::new(tree),
        error: Mutex::new(None),
        rules,
        device,
        base,
        progress,
    };
    pool.scope(|scope| state.visit(scope, ROOT, root.key, path.to_owned()));
    if let Some(e) = state.error.into_inner().unwrap() {
        return Err(e);
    }
    progress.check()?;
    Ok(state.tree.into_inner().unwrap())
}

struct State<'a> {
    tree: Mutex<Tree>,
    error: Mutex<Option<io::Error>>,
    rules: Rules,
    device: u64,
    base: &'a Path,
    progress: &'a Progress,
}

impl State<'_> {
    fn visit<'s>(&'s self, scope: &Scope<'s>, id: Id, key: [u8; 16], path: PathBuf) {
        if self.progress.cancelled() {
            return;
        }
        let mut entries: Vec<Entry> = Vec::new();
        let mut omitted = Omissions::default();
        let mut issues = Vec::new();
        let mut relative = if self.rules.paths.is_empty() {
            PathBuf::new()
        } else {
            path.strip_prefix(self.base).unwrap_or(&path).to_owned()
        };
        let (mut file_count, mut logical) = (0u64, 0u64);
        let mut record = |name: Option<OsString>, err: io::Error| {
            omitted.errors += 1;
            if issues.len() < PROBLEM_LIMIT {
                issues.push(Problem {
                    folder: id,
                    name,
                    message: err.to_string(),
                });
            }
        };
        let active = self.progress.reading(&path);
        let result = platform::read_dir(&path, self.device, key, &mut |item| {
            if self.progress.cancelled() {
                return false;
            }
            match item {
                Err((name, e)) => record(name, e),
                Ok(item) => {
                    let excluded = (!self.rules.names.is_empty()
                        && matches_rule(&self.rules.names, Path::new(&item.name)))
                        || (!self.rules.paths.is_empty() && {
                            relative.push(&item.name);
                            let matches = matches_rule(&self.rules.paths, &relative);
                            relative.pop();
                            matches
                        });
                    if excluded {
                        omitted.excluded += 1;
                    } else if item.kind == Kind::Skip {
                        omitted.links += 1;
                    } else {
                        if item.kind == Kind::File {
                            file_count += 1;
                            logical = logical.saturating_add(item.logical);
                            if file_count == 128 {
                                self.progress.record_files(file_count, logical);
                                file_count = 0;
                                logical = 0;
                            }
                        }
                        entries.push(item);
                    }
                }
            }
            true
        });
        drop(active);
        if file_count > 0 {
            self.progress.record_files(file_count, logical);
        }
        let stamp = result.as_ref().ok().copied();
        if let Err(err) = result {
            if id == ROOT {
                self.fail(err);
                return;
            }
            record(None, err);
        }
        if self.progress.cancelled() {
            return;
        }
        let mut jobs = Vec::new();
        let skipped = omitted.total();
        {
            // Only publication takes the lock. Directory I/O occurs concurrently.
            let mut tree = self.tree.lock().unwrap();
            let remaining = PROBLEM_LIMIT - tree.problems.len();
            tree.problems.extend(issues.into_iter().take(remaining));
            if skipped > 0 {
                tree.skipped.insert(id, omitted);
            }
            let first = tree.len() as Id;
            let count = entries.len() as u32;
            for entry in &mut entries {
                match tree.push(Node::from_entry(id, entry), &entry.name) {
                    Ok(child) if entry.kind == Kind::Dir => {
                        jobs.push((child, entry.key, std::mem::take(&mut entry.name)))
                    }
                    Ok(_) => {}
                    Err(e) => {
                        self.fail(e);
                        return;
                    }
                }
            }
            let folder = &mut tree.nodes[id as usize];
            if let Some(stamp) = stamp {
                folder.stamp = stamp;
            }
            folder.first = first;
            folder.count = count;
        }
        drop(entries);
        self.progress.finish_folder(jobs.len(), skipped);
        // All jobs for a folder share the same parent path. Reconstructing
        // long paths under the publication lock serialized deep scans.
        if !jobs.is_empty() {
            let path = std::sync::Arc::new(path);
            for (child, key, name) in jobs {
                let path = path.clone();
                scope.spawn(move |s| self.visit(s, child, key, child_path(&path, name)));
            }
        }
    }

    fn fail(&self, err: io::Error) {
        *self.error.lock().unwrap() = Some(err);
        self.progress.cancel();
    }
}

/// Rebuild indices in parent-first order, substituting one subtree. Only
/// the replacement has been read from disk. Remap diagnostics along with IDs.
fn splice(old: &Tree, target: Id, new: &Tree, progress: &Progress) -> io::Result<Tree> {
    let mut result = Tree::new(old.root(), old.device, &old.patterns);
    let len =
        old.len() - old[target].files() as usize - old[target].folders() as usize - 1 + new.len();
    progress.begin(Phase::Merging, len);
    result.reserve(len, old);
    result.push(old[ROOT], old.os_name(ROOT))?;
    let mut pending = VecDeque::from([(old, ROOT, ROOT)]);
    while let Some((src, parent, dst)) = pending.pop_front() {
        progress.check()?;
        if let Some(counts) = src.skipped.get(&parent) {
            result.skipped.insert(dst, counts.clone());
            if counts.errors > 0 && result.problems.len() < PROBLEM_LIMIT {
                let remaining = PROBLEM_LIMIT - result.problems.len();
                for problem in src
                    .problems
                    .iter()
                    .filter(|p| p.folder == parent)
                    .take(remaining)
                {
                    result.problems.push(Problem {
                        folder: dst,
                        ..problem.clone()
                    });
                }
            }
        }
        let first = result.len() as Id;
        result.nodes[dst as usize].first = first;
        for child in src[parent].children() {
            let (tree, from) = if std::ptr::eq(src, old) && child == target {
                (new, ROOT)
            } else {
                (src, child)
            };
            let mut node = tree[from];
            node.parent = dst;
            let next = result.push(node, tree.os_name(from))?;
            if next % 4096 == 0 {
                progress.advance(next as usize)?;
            }
            if node.is_dir() {
                pending.push_back((tree, from, next));
            }
        }
    }
    progress.advance(result.len())?;
    Ok(result)
}

/// Count every pathname logically. Attribute the physical bytes to the
/// lexicographically first in-scope name for each nonzero filesystem ID.
fn account(tree: &mut Tree, progress: &Progress) -> io::Result<()> {
    progress.begin(Phase::HardLinks, tree.len());
    // Store only 32-bit IDs. The 128-bit identity already lives in the arena.
    use std::hash::{BuildHasher, RandomState};
    let state = RandomState::new();
    let mut owners: hashbrown::HashTable<Id> = hashbrown::HashTable::with_capacity(tree.len());
    for id in tree.ids() {
        if id % 4096 == 0 {
            progress.advance(id as usize)?;
        }
        let node = &mut tree.nodes[id as usize];
        node.reset();
        if node.is_dir() {
            if let Some(omit) = tree.skipped.get(&id) {
                tree.omissions.add(omit);
                node.partial_result();
            }
            continue;
        }
        if node.estimated() {
            tree.estimates += 1;
        }
        if node.key == [0; 16] {
            continue;
        }
        let key = node.key;
        let owner = owners
            .entry(
                state.hash_one(key),
                |&other| tree[other].key == key,
                |&index| state.hash_one(tree[index].key),
            )
            .or_insert(id)
            .into_mut();
        if *owner != id {
            let other = *owner;
            // Compare relative components directly. Rebuilding two absolute
            // paths for every hard link is expensive on deep system trees.
            let earlier = tree
                .lineage(id)
                .into_iter()
                .map(|part| tree.os_name(part))
                .cmp(
                    tree.lineage(other)
                        .into_iter()
                        .map(|part| tree.os_name(part)),
                )
                .is_lt();
            if earlier {
                *owner = id;
            }
            tree.nodes[other as usize].link(earlier);
            tree.nodes[id as usize].link(!earlier);
            tree.aliases += 1;
        }
    }
    drop(owners);
    let count = tree.len() - 1;
    progress.begin(Phase::Accounting, count);
    for id in tree.ids().skip(1).rev() {
        if id % 8192 == 0 {
            progress.advance(count - id as usize)?;
        }
        let node = tree[id];
        tree.nodes[node.parent as usize].absorb(node);
    }
    progress.advance(count)
}

/// Refuse a destructive handoff if a previously scanned subtree now includes
/// any new, replaced, changed, undisclosed or inaccessible entries.
pub fn verify_removal(tree: &Tree, id: Id, progress: &Progress) -> io::Result<PathBuf> {
    let path = tree.verify(id, true)?;
    platform::check_removal_path(&path)?;
    progress.check()?;
    if !tree[id].is_dir() {
        return Ok(path);
    }
    let current = read(&path, &path, &Options::default(), progress)?;
    let changed = || {
        io::Error::other("Folder contents changed or cannot be verified. Rescan and review first.")
    };
    if !current.skipped.is_empty() || tree.device != current.device {
        return Err(changed());
    }
    progress.begin(Phase::Verifying, current.len());
    let mut checked = 0;
    let mut pending = vec![(id, ROOT)];
    while let Some((before, after)) = pending.pop() {
        progress.check()?;
        if checked % 4096 == 0 {
            progress.advance(checked)?;
        }
        checked += 1;
        let old = tree[before];
        let now = current[after];
        if old.key == [0; 16]
            || old.key != now.key
            || old.is_dir() != now.is_dir()
            || old.count != now.count
            || old.stamp != now.stamp
            || (!old.is_dir() && old.logical != now.logical)
        {
            return Err(changed());
        }
        if old.count == 0 {
            continue;
        }
        let by_name: HashMap<_, _> = now
            .children()
            .map(|child| (current.os_name(child), child))
            .collect();
        for child in old.children() {
            let other = by_name.get(tree.os_name(child)).ok_or_else(changed)?;
            pending.push((child, *other));
        }
    }
    progress.advance(checked)?;
    tree.verify(id, true)
}
