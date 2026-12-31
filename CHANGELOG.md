# Changelog

Diskglint uses semantic versions. Release tags are prefixed with `v`.

## Unreleased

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
