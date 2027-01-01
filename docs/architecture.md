# Architecture

Diskglint has two crates. [diskglint-engine](../crates/engine/src/lib.rs)
knows how to measure and index a directory. [diskglint](../src/main.rs)
owns the native window, interactions, preferences and operating system
actions. The scanner, analysis tests and benchmark examples compile without
the desktop stack.

```mermaid
flowchart LR
  A[Drive or folder] --> B[Scan worker]
  B --> C[Directory workers]
  C --> D[Flat tree]
  D --> E[Hard-link accounting]
  E --> F[Snapshot]
  F --> G[Scope and size index]
  G --> H[Filtered and sorted lists]
  H --> I[Desktop]
  I -->|query or zoom| G
  I -->|review and confirm| J[Identity checks]
  J -->|Recycle or Trash| K[Native recycle operation]
  J -->|Explicit permanent deletion| M[Remove verified entries]
  M -->|refresh parent| B
  K -->|refresh parent| B
  F --> L[CSV writer]
```

## Why Rust, egui and wgpu

Ownership makes it practical to share an immutable scan across the view,
report and shell workers. The hottest path is directory enumeration and
space accounting. It has no GUI types or per-file UI objects.

The desktop uses eframe to host egui over wgpu. A custom treemap and
virtualized lists fit this rendering model. Keeping the same drawing and
interaction code on both platforms also lets the test harness exercise the
actual interface. The trade-off is that painted controls need explicit
roles, focus indicators, keyboard equivalents and testing on each desktop.
The project uses native pickers and platform shell APIs at the boundaries.
See the [design research](design.md) for product influences.

## Scan contract

1. Resolve the selected root, inspect its identity and compile name and
   root-relative globs. An invalid rule or unreadable root aborts the scan.
2. A local Rayon pool visits directories. Auto uses available parallelism
   clamped to 2–12 workers on Windows and 2–8 elsewhere. Explicit preferences
   include a single worker.
   Each job checks directory identity and gathers sibling records outside
   the publication lock. It appends those siblings together, then schedules
   children with a shared parent path.
3. [Windows](../crates/engine/src/platform/windows.rs) opens directories
   with reparse-point handling and requests batches of
   [FILE_ID_EXTD_DIR_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_id_extd_dir_info)
   in an aligned 64 KiB worker buffer. The parser bounds-checks lengths
   and offsets before reading UTF-16. A filesystem that rejects this
   information class on the first request can fall back to directory
   enumeration and individual metadata handles. Actual directory timestamps
   are read from open handles because the parent index can be stale.
4. [Unix](../crates/engine/src/platform/unix.rs) uses device and inode
   identities and 512-byte block counts. The [macOS adapter](../crates/engine/src/platform/unix/macos.rs)
   opens each directory without following the last component, verifies
   the descriptor and reads APFS entries with `getattrlistbulk` into a
   reusable 64 KiB buffer per worker. It checks record bounds, attribute
   masks and names, skips mounts and looks up firmlinks individually.
   A rejected first batch or another filesystem uses descriptor-relative
   enumeration and `statat`. On FAT and exFAT, `getattrlistat` recovers the
   exact spelling of non-ASCII names and checks the enumerated inode.
   The Mac volume list uses sysinfo and collapses the startup Data mount
   into the root volume. Windows uses Win32 for labels and capacities.
5. Record omissions by parent and sample up to 512 read errors. The
   [accounting pass](../crates/engine/src/scan.rs) maps each nonzero
   file identity to its lexically earliest path. The temporary table holds
   32-bit IDs and compares keys in the tree. Extra names retain their
   logical bytes and contribute zero allocation. Without an identity,
   allocation cannot be deduplicated.
6. Visit children before parents to accumulate both sizes, file and
   directory counts, incomplete flags and allocation estimates. Byte
   arithmetic saturates at the 64-bit limit. Directory metadata itself
   contributes zero bytes.

### Invariants and replacement

[Tree](../crates/engine/src/model.rs) holds nodes in one vector and native
names in another. ID zero is the root. A parent precedes every descendant.
Every sibling group occupies one contiguous range. The name arena stores
complete `OsStr::as_encoded_bytes` slices. Reconstruction is confined to
the original boundaries in the same process. IDs and arena offsets have
checked 32-bit limits. Paths for shell actions come from this tree.

A folder refresh verifies the intended location, reads that subtree and
splices it into a new parent-first arena. Unaffected directories are copied
from memory. The engine remaps diagnostics and reruns global accounting
because an allocation owner can move across subtree boundaries. A changed
exclusion set forces a full scan. Item IDs are local to a snapshot. Selection,
scope and expanded folders are recovered by path on the worker. The UI
retains only a small summary of the previous root for comparisons.

## Responsive views

[Workers](../src/work.rs) run scans, exports, shell actions, volume discovery
and preference I/O off the UI thread. The main thread presents the
[AppKit Open and Save sheets](../src/work/panels.rs). A completion callback
returns a path only after confirmation. A missing panel or an aborted
sheet reports an error and keeps the current scan available. Cancellation
returns quietly. Other platforms use a blocking picker on a worker.
The [Mac menu bar](../src/app/macos.rs) queues commands for the next input
pass. While a native sheet is open, AppKit routes Edit commands to its
first responder.

A channel delivers worker events and requests a repaint. [Progress](../crates/engine/src/progress.rs)
publishes the completed visit and newly queued children together. Reading
has a growing denominator. Each subsequent pass counts its own items.
Relaxed counters track files and bytes. Per-worker path samples expire
when a read returns. The UI takes a nonblocking sample of the oldest
active read. No path lock spans filesystem I/O.
Cancelling detaches the active progress handle.
The worker observes cancellation between entries and phases. If an OS call
returns later, the UI rejects that result by handle identity.

A separate view worker coalesces queued changes. A monotonically increasing
revision rejects obsolete lists. [Index](../crates/engine/src/analysis.rs)
sorts disjoint batches of whole sibling groups in parallel at the root.
It reads extensions in arena order and reuses the sibling array for
parent-first traversal. A zoomed folder has its own descendant IDs.
A query produces row IDs, depths and match masks. On macOS, search text,
file extensions and exclusion globs use Unicode NFC for matching. The
arena keeps the original name bytes for paths, export and cleanup.
Large lists get a reverse position table. Ordinary tree expansion reuses
the size-sorted index. Sorting the type table has a separate permutation,
so the treemap stays in place.

The [table](../src/app/table.rs) draws the visible row ranges. The
[treemap](../src/app/map.rs) uses squarified strips, grouping tiny tail
items and limiting detail to available space. Folder headers cost a few
pixels, so displayed area is approximate. Its geometry is cached by
index identity and bounds. A separate type map groups by extension.
The list is the keyboard route to items that have no individual tile.

## Shell and report boundaries

The desktop asks for confirmation before any move. The engine rechecks
every path component from the root. Folder verification also scans without
exclusions and checks descendant names, identities, kinds, timestamps and
file sizes. These checks reduce stale-selection mistakes. They cannot make
a path-based shell call atomic with verification.

[Native adapters](../src/native.rs) reject ambiguous targets. Windows
requests [ITransferSource::RecycleItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-itransfersource-recycleitem)
in a COM apartment. macOS requests
[NSFileManager trashItem](https://developer.apple.com/documentation/foundation/filemanager/trashitem(at:resultingitemurl:)).
A failure is surfaced without trying permanent deletion. The app refreshes
the parent after a successful move. Explorer receives a shell item.
Finder receives a separate path argument to `open -R`.

**Delete permanently** has a separate confirmation and worker mode.
The [removal walk](../crates/engine/src/removal.rs) uses the same preflight
and visits only the selected snapshot entries, children first. It holds
a parent handle per depth. Windows checks each target handle before
requesting [FileDispositionInfo](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle)
on that handle. Unix checks a name without following links and calls
[unlinkat](https://pubs.opengroup.org/onlinepubs/9799919799/functions/unlink.html)
relative to the same open directory. A name may still change between the
Unix check and unlink. Neither path recursively deletes unlisted children.
On macOS a reviewed folder's `._` metadata files precede their owners in
the removal order. This lets Diskglint verify those names individually
before the filesystem can remove matching sidecars automatically.
An error stops the walk. If some entries were already removed, the worker
reports the partial count and attempts to refresh the parent.

[CSV export](../crates/engine/src/report.rs) streams relative paths, escapes
leading spreadsheet formula markers and writes exact bytes. The desktop
uses an adjacent temporary file and persists it after flushing. The CLI
uses a no-clobber persist. A saved report can contain sensitive names.
Preferences are local JSON written through a temporary file. The application
does not persist scan trees, search history or recent locations.
