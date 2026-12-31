# Designing Diskglint

A scan should answer three questions quickly. What is taking up the space?
Where is it? Can I safely do something about it? The map, lists and actions
need to answer these together.

## What informed the design

- [WinDirStat](https://windirstat.net/) links a directory tree, extension
  statistics and a treemap. Keep that spatial context and make the current
  folder and the size basis explicit. With many tiny files a field of
  unlabeled tiles is difficult to navigate. Reserve space for folder headers
  and give the long tail a way back to the list.
- [WizTree](https://www.diskanalyzer.com/) makes a strong case for fast
  metadata access and counting hard-linked allocations once. A raw NTFS
  table reader has a narrower reach and can require elevation. Batch
  directory metadata through normal filesystem permissions and let the
  interface stay usable during a scan.
- [DaisyDisk](https://daisydiskapp.com/) puts volume capacity and direct
  manipulation first. Offer a clear starting point and simple zoom
  navigation, while keeping exact values and filenames visible for comparison.
- [TreeSize](https://www.jam-software.com/treesize) makes a dense,
  file-manager-like list useful on its own. Preserve familiar sorting,
  keyboard navigation and reporting. Keep cleanup deliberate and limited
  to one reviewed selection at a time.
- Two existing Rust projects share the name RustDirStat. The
  [desktop and terminal project](https://github.com/freeknet/rustdirstat)
  illustrates the value of a headless core. The
  [disk reporter](https://github.com/cschladetsch/RustDirStat) makes
  comparisons between scans useful. Keep measurement independent of the UI
  so that the same code can power interactive inspection and local reports.

These observations come from the projects' published material. They are
design inputs, not a benchmark of those applications.

## Constraints

Run locally, read metadata only and make omissions visible. A partial result
must never look like a complete scan. Distinguish bytes attributed to a file
from space a user might actually recover. Keep the original path separate
from anything truncated or escaped for display. No elevation, background
indexer, telemetry or permanent-delete action.
