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

## Desktop controls

The drive chooser uses a table so someone comparing two disks can read down
the Free column on Windows or Available on macOS. Each row is one
keyboard target. The primary button opens
the folder picker. After a scan the folder and its contents take priority.

![Drive chooser with three sample volumes](images/compact-drives.png)

- [Windows command bars](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/command-bar)
  and [Apple toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars)
  informed the command groups. Back, Forward, Up and Rescan sit beside the
  folder. Search and filters stay together. Occasional commands such as
  CSV export live in the overflow menu.
- [Apple’s chart guidance](https://developer.apple.com/design/human-interface-guidelines/charts)
  informed the map. Tile area represents bytes and hue represents file
  category. A file keeps its hue in the list, map and extension pane.
  Labels and the linked table carry the same information when colors are
  hard to distinguish. Both grouping choices stay visible when available.
- Small tile text is checked against a
  [4.5 to 1 contrast target](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum)
  across the extension palette in both themes. This check covers the
  opaque tile fills. Native screen reader testing is tracked separately.

## Constraints

Run locally, read metadata only and make omissions visible. A partial result
must never look like a complete scan. Distinguish bytes attributed to a file
from space a user might actually recover. Keep the original path separate
from anything truncated or escaped for display. Keep permanent deletion
separate from the recoverable action and require explicit confirmation.
No elevation, background indexer or telemetry.
