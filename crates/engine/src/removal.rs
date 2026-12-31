//! Permanent removal is only called after its own explicit confirmation.
//! Never enumerate and delete whatever happens to be inside a directory.
use crate::{Id, Phase, Progress, Tree, platform, verify_removal};
use std::{fs::File, io, ops::Range};

pub(crate) fn changed() -> io::Error {
    io::Error::other("The item changed during deletion. Rescan and review the remaining items.")
}

// macOS can unlink an AppleDouble sidecar automatically when its owner is
// removed on exFAT. Process reviewed sidecars first so every entry gets its
// own identity check. Never synthesize a name or ignore a missing file.
fn pending(_tree: &Tree, ids: Range<Id>) -> impl Iterator<Item = Id> {
    #[cfg(target_os = "macos")]
    let ids = {
        let mut order: Vec<_> = ids.collect();
        order.sort_by_key(|&id| {
            let depth = _tree
                .os_name(id)
                .as_encoded_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .take_while(|part| *part == b"._")
                .count();
            std::cmp::Reverse(depth)
        });
        order.into_iter()
    };
    ids
}

/// Verify the whole selection before removing anything, then visit only
/// the reviewed names. A failed delete stops the walk. The number already
/// removed is reported by the Deleting stage so callers can refresh on error.
pub fn delete_permanently(tree: &Tree, id: Id, progress: &Progress) -> io::Result<()> {
    let mut path = verify_removal(tree, id, progress)?;
    let target = tree[id];
    let total = if target.is_dir() {
        1 + target.files() as usize + target.folders() as usize
    } else {
        1
    };
    progress.check()?;
    progress.begin(Phase::Deleting, total);

    // Pin the parent and hold one handle per depth. The first frame limits
    // this operation to the selected item even when it has siblings.
    struct Folder<I> {
        id: Id,
        handle: File,
        pending: I,
    }
    let parent = target.parent();
    path.pop();
    let mut stack = vec![Folder {
        id: parent,
        handle: platform::open_parent(&path, tree[parent], tree.device)?,
        pending: pending(tree, id..id + 1),
    }];
    let mut removed = 0;
    while let Some(folder) = stack.last_mut() {
        progress.check()?;
        let item = if let Some(next) = folder.pending.next() {
            path.push(tree.os_name(next));
            let node = tree[next];
            if node.is_dir() {
                stack.push(Folder {
                    id: next,
                    handle: platform::open_parent(&path, node, tree.device)?,
                    pending: pending(tree, node.children()),
                });
                continue;
            }
            next
        } else {
            let done = folder.id;
            stack.pop();
            if stack.is_empty() {
                break;
            }
            done
        };
        // Check each identity again immediately before unlinking. The OS
        // refuses to remove a directory containing any unreviewed additions.
        let parent = &stack.last().unwrap().handle;
        platform::remove_one(parent, &path, tree[item], tree.device)?;
        path.pop();
        removed += 1;
        progress.advance(removed)?;
    }
    debug_assert_eq!(removed, total);
    Ok(())
}
