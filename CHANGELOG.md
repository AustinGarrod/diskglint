# Changelog

Diskglint uses semantic versions. The first Mac release has its own
`macos-v` tag because it follows the Windows build with the same version.

## [1.1.0 for macOS](https://github.com/AustinGarrod/diskglint/releases/tag/macos-v1.1.0) — 2026-12-31

The universal ZIP targets macOS 13 and later. It is signed ad hoc and
has no Apple notarization. [Read the installation notes](docs/guide.md#macos-13-or-later).

- Add macOS menus, native Open and Save sheets, Finder-style navigation,
  named accessible rows and a window title showing the current folder.
  Keep the current scan available if macOS cannot display a sheet.
- Read APFS metadata in batches and show the startup volume once. Label
  reclaimable space as part of the Mac’s available capacity. Preserve
  the stored spelling of accented names on FAT and exFAT volumes.
- Match equivalent Unicode spellings in Mac searches, file types and
  exclusions while retaining the original paths.
- Copy the selected path when the desktop sends a clipboard event. Text
  fields keep their own copy behavior.
- Explain when scan rules exclude every item in a folder.
  Clarify the size change after a rescan. Expose scan counters, filter
  counts, empty lists and completion messages to accessibility tools.
- Fix universal packaging and add a [local Mac ZIP check](scripts/verify-macos.sh).

## [1.1.0 for Windows](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0) — 2026-12-31

- See how many known folders have been checked, then follow the steps that
  prepare the results. Long paths keep their last components visible.
- Show scan time alongside the totals even when items were skipped. Longer
  scans show minutes and hours.
- Speed up hard-link accounting and map preparation. Automatic scanning
  can now use up to 12 workers on Windows.
- Right-click a file or folder and choose **Delete permanently…** to
  bypass the Recycle Bin or Trash after a separate confirmation. The
  Windows shortcut is Shift+Delete. Delete still opens the recoverable option.
- Compare capacity, free space and usage in one drive list. Click a row to scan.
- Copy the current folder path from the navigation bar and reveal a selected
  item in Explorer or Finder from the map.
- Switch directly between **By folder** and **By type**. The treemap uses
  flat colors and adjusts text contrast for each theme.
- Align drive and result columns, simplify Preferences and fit whole rows
  at the default divider position, including in the smallest window.

## [1.0.0](https://github.com/AustinGarrod/diskglint/releases/tag/v1.0.0) — 2026-12-31

First public release for Windows x64.

- Scan drives or folders in parallel with progress, cancellation, exclusions
  and a summary of skipped entries. Rescan one folder and compare totals.
- Browse a resizable tree, ranked files and folders, and an independently
  sortable extension list. Zoom into the folder map or group tiles by type.
- Compare logical size with reported allocation. Track shared hard links
  and flag estimated or incomplete results.
- Search by name, filter by extension and size, and export relative CSV
  reports from the desktop or command line.
- Reveal items in Explorer and review a move to the Recycle Bin. Recheck
  identities and folder contents before the native handoff.
- Choose system, light or dark appearance, compact rows, binary units,
  reduced motion and scan concurrency.
- Ship an unsigned per-user installer, portable ZIP and SHA-256 checksums.
  Include macOS platform code and local packaging support. Native Mac
  verification is pending.
