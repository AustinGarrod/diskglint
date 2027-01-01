# Validation and performance

[WinDirStat comparison](windirstat.md) · [Native macOS checks](#native-macos) · [Windows 1.1.0](#windows-110-release) · [Repeat the benchmark](#repeat-the-benchmark)

## Windows test environment

These local checks cover Diskglint 1.0.0 and 1.1.0 on December 31, 2026.
The host ran Windows 11 Pro x64 build 26100 on an AMD Ryzen 5 7600X
(12 logical processors), 32 GB RAM and NTFS. The compiler was Rust 1.101.0
MSVC. No hosted build or test runner was used.

## Engine measurements for 1.0.0

The generated fixture contained **1,000,000 files in 4,000 folders**.
Each folder held 250 names with a mix of extensions. File lengths varied
from 1 to 16 bytes. These short, regularly distributed files exercise
metadata throughput and index size. They do not represent a typical whole
drive. The operating system cache was left enabled. Each row below came
from a separate optimized `measure` process.

| Run | Scan and account | Build index and tree | Rank 1M files | Search 250 matches |
| --- | ---: | ---: | ---: | ---: |
| One worker, reference | 898.6 ms | 141.7 ms | 147.0 ms | 73.8 ms |
| Eight workers, 1 | 235.1 ms | 135.9 ms | 142.8 ms | 85.8 ms |
| Eight workers, 2 | 197.6 ms | 129.9 ms | 151.9 ms | 70.6 ms |
| Eight workers, 3 | 217.4 ms | 135.5 ms | 158.1 ms | 76.9 ms |
| Eight workers, 4 | 198.6 ms | 125.9 ms | 136.5 ms | 68.0 ms |
| Eight workers, 5 | 254.9 ms | 138.5 ms | 153.5 ms | 76.9 ms |
| **Eight-worker median** | **217.4 ms** | **135.5 ms** | **151.9 ms** | **76.9 ms** |

The eight-worker peak working set through account completion was
104.1–104.5 MiB. Peak through the extra views was 114.9–116.0 MiB.
The node and name vectors reserved 102,760,448 bytes. The Windows example
uses `K32GetProcessMemoryInfo`. These are whole-process measurements for
the console benchmark, which has no window or graphics driver context.

A second workload covered the local Windows directory, including
165,680 files, 176,404 descendant folders, 46,773 extra hard-link names
and 48 omissions. An earlier first pass took 6.75 s. Two repeat scans
after the scanner changes took 2.62 and 2.74 s and peaked near 65 MiB.
These are partial results under ordinary user permissions. Cache state,
directory shape, storage, background activity and security software can
all affect throughput.

### What changed after profiling

- The initial hard-link table duplicated each identity. Its peak working
  set on the generated fixture was about 137 MiB. Storing compact IDs and
  comparing the existing keys in the arena brought it near 105 MiB.
- Workers accumulate counts in batches of up to 128 files. Directory
  tasks share a parent path and build child paths outside the publication
  lock. The original warm runs took 279–304 ms. The mixed system directory
  stayed near 2.7 s. These measurements do not isolate each change.
- The desktop asks wgpu to favor smaller allocation blocks while retaining
  automatic adapter selection. On a dual-GPU machine, short startup samples
  on the same Studio fixture showed a roughly 213 MiB working set both
  before and after the change. Windows private bytes dropped from about
  421 MiB to 241 MiB. These are single-process startup samples. Display
  drivers and the selected adapter materially affect them.

## Desktop checks

The local suite ran 30 routine tests. Three opt-in exercises ran separately.

- Filesystem tests covered a sparse file over 4 GiB, paths longer than
  260 characters, mixed scripts and an unpaired UTF-16 unit, a denied
  directory, a junction cycle, hard-link ownership after partial replacement,
  exclusions, stale descendants and spreadsheet formula escaping.
- Interaction tests exercised drive selection and empty results, filtering,
  size modes, both pane splitters, tree navigation and sorting, breadcrumbs,
  map selection, type sorting, zoom history, rescan scope, invalid preferences,
  a failed scan, late cancelled results and cancelling the cleanup dialog.
  The command-line test launched the compiled application and verified
  report bytes and overwrite refusal.
- The native Windows window and folder picker were inspected on the desktop.
  Offscreen WGPU captures then exercised the desktop app against real sample
  files at 1240×810, 780×500 and 150% scaling. Published images use the
  synthetic Studio folder. The harness submits the application’s egui output
  to a renderer. Native window borders and the OS picker are outside those frames.
- The opt-in million-file interaction test sent Escape during enumeration,
  checked that the prior snapshot survived, scanned again and navigated to
  row 1,000,000. It found the expected 250 results. Three repeat runs reached
  the initial view in 325–351 ms. An earlier run took **2.38 s** across
  426 UI steps. The slowest UI step in those four runs was under 4.6 ms.
  This measures harness processing before GPU presentation, with a 5 ms
  pause between steps during the full scan. It is not a frame-rate guarantee.
- A separate opt-in shell test moved one freshly generated disposable
  folder into the Windows Recycle Bin. It checked the source disappeared,
  the bin count increased and the neighboring file was intact. It did
  not clear the bin or test restoration.

### Package checks

The installer and portable package were built with a static MSVC runtime
and version resources. The Windows test script verifies checksums, extracts
the ZIP, installs silently, compares the packaged files, runs both executables
against a disposable Unicode fixture, repeats installation and uninstalls.
It checks the shortcut and registration and verifies that an independent
file survives removal. The application process has only Windows system
directories on PATH. A separate native startup check used the same PATH
restriction and confirmed a responsive window and graphics initialization.
This host has developer tools installed. No clean virtual machine, code
signing, SmartScreen reputation or multi-version OS matrix was tested.

### Published release verification

The [1.0.0 release](https://github.com/AustinGarrod/diskglint/releases/tag/v1.0.0)
points to [097251b](https://github.com/AustinGarrod/diskglint/commit/097251b25270a20faaa49422f7d979e2b854ebf2).
A fresh copy of the public source archive passed all 30 routine tests
with `cargo test --workspace --locked --offline` using the local Cargo cache.

All three assets were downloaded using GitHub CLI and independently
over anonymous HTTPS. The files matched the local release outputs and
GitHub’s recorded SHA-256 digests.

| Windows x64 download | SHA-256 |
| --- | --- |
| Installer | `bb15770d17422798e346e150e922d0020176089cff58f53fc9f09a4801241473` |
| Portable ZIP | `38981add850f24acaa92ac899bcba297b3f2a3d829ebe9aa7281e239ea9a1bd0` |

The downloaded installer passed the per-user installation, reinstall and
removal checks. Both versions scanned a Unicode test folder, exported a
report and refused to overwrite it. The anonymous portable download created
a responsive Diskglint window and loaded graphics modules with only
Windows system directories on PATH. The same executable exported a
4,110-file, 28-folder sparse fixture (144,029,696,876 logical bytes,
23,350,096 reported allocated bytes). A separate junction fixture produced
exit code 3 and a partial report without traversing the junction. The full
interaction suite ran against the source build.

### Tooling and platform status

Formatting, Clippy with warnings denied, Rust documentation and Windows
tests ran locally. A local cargo-audit 0.23.0 check of the shared lockfile
reported three unmaintained-package warnings for `zbus_names`, `zvariant`
and `zvariant_derive`. Target-specific Cargo trees placed them outside
the Windows x64 and both Mac normal/build graphs. The audit is a snapshot.

Both Apple targets passed `cargo check --workspace --all-targets` from
Windows. The packaging script passed Bash syntax validation. The plist
template was parsed and all eleven ICNS representations checked structurally.
This Windows run covered only cross-target checks for macOS. The
[native Mac run](#native-macos) followed the Windows releases.
Screen reader acceptance, mapped drives and network latency remain open.

## Interface update for 1.1.0

At the first desktop revision after 1.0.0, all 32 routine tests passed
on the same Windows host. The new checks cover both map
choices, selection, the folder copy control and label contrast across the
map palette.
Formatting, Clippy with warnings denied, Rust documentation and locked
type checks for both Apple targets passed.

The offscreen desktop test rendered the drive picker, results and dialogs
against the Studio sample and synthetic drive labels. Review covered light
and dark themes, a 780×500 window and 150% display scaling. A separate
optimized Windows build exported the same 4,110 files and 28 folders with
only system directories on PATH. An NTFS equivalent of the
[Mac sample](macos-handoff.md#reproduce-a-scan) produced 18,874,381 logical
bytes, one shared allocation and exit code 3 after adding a junction.
The Mac instructions and packager passed a Bash syntax check at this stage.

## Scan progress and removal for 1.1.0

These checks cover the changes that followed the desktop revision.

### Timing the first view

The comparison used optimized static MSVC builds of `7c6ad91` and
`49a0a6c` on the same Windows host. Each row is the median of five `measure`
processes, interleaved by build with the filesystem cache enabled. The
worker counts match the two automatic settings on this 12-thread CPU.
The final column is the median of the paired scan and initial view times
within each process.

| Input | Build | Workers | Scan and account | Index and list | First view |
| --- | --- | ---: | ---: | ---: | ---: |
| Million-file sample | Previous | 8 | 170.7 ms | 124.5 ms | 295.2 ms |
| Million-file sample | Updated | 12 | 153.9 ms | 33.7 ms | 187.6 ms |
| Windows directory | Previous | 8 | 2,501.6 ms | 42.7 ms | 2,544.2 ms |
| Windows directory | Updated | 12 | 2,076.8 ms | 13.3 ms | 2,089.8 ms |

Both builds reported identical file counts, folder counts, logical and
allocated totals, hard-link counts and omissions within each series. The
Windows directory contained 165,688 files and 176,404 folders. On the
million-file sample the optimized desktop harness cancelled a scan after
22,404 files, retained the previous snapshot and completed the next scan
and initial view in 196 ms across 31 frames. It selected the millionth
file and searched for 250 matches.

Separate whole-drive traces varied substantially with cache state and
concurrent transfers. Some intervals had no counter changes for several
seconds even as the sampler kept running. These are live observations.
They cannot establish a specific cause or predict uncached scan times.
The new view shows outstanding reads and time since the last change.
The [trace example](../crates/engine/examples/trace_scan.rs) samples
aggregate work without logging file or folder names. Capture stdout in
memory when diagnosing a busy volume. Writing a trace to that same disk
can delay the sampler.

### Interaction and safety

The Windows suite exercises progress, cancellation, long path tails,
minute and hour boundaries, and the status line when items were skipped.
The offscreen GPU checks cover both active and waiting states and a
permanent deletion confirmation at 780×500. The optimized desktop binary
exported 4,110 files, 28 folders and 144,029,696,876 logical bytes from
the Studio fixture with only Windows system directories on PATH. A second
attempt returned 1 and left the existing report unchanged.

The Windows suite has 46 routine tests. One moves a file back and forth
during enumeration and checks the settled location and byte total after
a rescan. Temporary-directory tests check the two confirmations, Escape, skipped
and changed items, a junction, a hard link, a moved file, an addition
after opening the confirmation, and a locked file after partial deletion.
The parent refreshed after both successful and partial removal. The Apple
targets were type-checked from Windows. Native APFS behavior is covered
in the [Mac verification instructions](macos-handoff.md).

## Windows 1.1.0 release

The Windows x64 packages use the same application and engine code as
[`6980adb`](https://github.com/AustinGarrod/diskglint/commit/6980adb17024edde97a64907a223ee20101d877d).
The versioned build passed formatting, Clippy and Rust documentation with
warnings denied, all 46 routine tests and the two Apple target checks from
Windows. The separate Recycle Bin test used a disposable folder. The
[scan examples](guide.md#your-first-scan) were rendered in both themes
with synthetic progress data.

The local audit reported no known vulnerabilities. The three unmaintained
packages listed [above](#tooling-and-platform-status) remained outside the
Windows and Apple normal and build dependency trees.

The app and setup reported 1.1.0, included icons and were unsigned. The
MSVC import check found only Windows system dependencies. The installer
and portable ZIP passed the Unicode scan, export and overwrite checks.
Upgrading a test installation of 1.0.0 to 1.1.0 produced the same five
files as a fresh install. Reinstallation and removal preserved user
preferences. An export of the build directory matched an independent
enumeration of 13,310 files, 4,885 folders and 4,340,227,397 logical bytes.

### Published 1.1.0 downloads

The [1.1.0 release](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0)
points to [`1e290d9`](https://github.com/AustinGarrod/diskglint/commit/1e290d9751ddc77479e10829977090130a8f6188).
All 104 files in the public source ZIP matched the tagged Git tree.
Recompiling both workspace packages from that archive with cached
dependencies and running `cargo test --workspace --locked --offline`
passed all 46 routine tests.

The installer, portable ZIP and checksum file were downloaded through
GitHub CLI and independently over anonymous HTTPS. All three matched
the local files and GitHub’s SHA-256 digests.

| Windows x64 download | SHA-256 |
| --- | --- |
| Installer | `4fa2bae8183f11491b6962ed45d11088f6cf70a3a94fa6a0fc8ddf10fb229bff` |
| Portable ZIP | `33d63791a6373a070d01f6bbb43398a39d1fa02c05d93cb7a417f93eca86a9a4` |

The anonymous downloads passed the installation, reinstallation, removal,
Unicode export and overwrite checks. The portable executable opened a
responsive window, loaded graphics libraries and exited cleanly with
only Windows system directories on PATH. After the build directory
stopped changing, the public and local executables produced byte-for-byte
identical CSV reports for all 13,310 files. Their totals matched an
independent enumeration.

## Public downloads checked from macOS

On December 31, 2026, we downloaded all five files from each Windows release
page over anonymous HTTPS on the M1 Pro. Both releases were public
and [Latest](https://github.com/AustinGarrod/diskglint/releases/latest)
resolved to 1.1.0. Both release descriptions matched their tagged notes.

| Windows release | Tag commit | Files matched in each source archive | Routine tests passed on arm64 |
| --- | --- | ---: | ---: |
| [1.0.0](https://github.com/AustinGarrod/diskglint/releases/tag/v1.0.0) | `097251b` | 93 | 26 |
| [1.1.0](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0) | `1e290d9` | 104 | 40 |

The installers, portable ZIPs and checksum files matched GitHub’s SHA-256
digests. Both installers and portable ZIPs also matched their release
manifests. In each release, the installer contained the same five files
as the portable ZIP, byte for byte, including the versioned x64 executable
and notices.

The source ZIP and tar.gz contents and executable permissions matched
each tagged tree. Each source ZIP passed the routine tests in a separate
build directory with `cargo test --workspace --locked --offline`.
Test counts vary by platform. For native installation and launch checks,
see the Windows results above. Both tags predate the native Mac changes.

## Native macOS

On December 31, 2026, the local build and checks ran on an **Apple M1 Pro**
with eight cores, 16 GiB of memory, internal APFS storage and a built-in
3024×1964 Retina display. The host ran macOS 27.3.1 (26C91), Xcode 27.3
(27C47), the macOS 27.3 SDK and Rust 1.101.0 (`4fe83d837`). The native
shell and compiler were arm64. The x86_64 processes reported Rosetta
translation. The [checklist](macos-handoff.md) and
[issue #1](https://github.com/AustinGarrod/diskglint/issues/1) describe
the work that still needs hardware.

### Builds and packages

- The starting point was [`c244e96`](https://github.com/AustinGarrod/diskglint/commit/c244e962147eba4241f050d506fd25c8195ceac2).
  The [updated code at `ca3a668`](https://github.com/AustinGarrod/diskglint/commit/ca3a6688141d33ad56a4f2762fab7f8f53015854)
  passed all 56 routine tests in debug and release, both on native arm64
  and on x86_64 under Rosetta. The four optional exercises also passed
  separately on each architecture. The 56 routine tests passed offline
  from a local source archive on arm64. Formatting passed. Rustdoc and
  Clippy passed with warnings denied.
- The [desktop follow-up at `29def1e`](https://github.com/AustinGarrod/diskglint/commit/29def1e76edd56e55d087769d59c2ef59b61b81e)
  passed the same debug, release, lint, documentation and package checks.
  All four optional tests passed again on each architecture, using a
  mounted APFS image for the volume exercise. The native offline source
  archive passed all 56 routine tests.
- The [sheet and volume fixes at `3326f1f`](https://github.com/AustinGarrod/diskglint/commit/3326f1f9d3e37944a6c86869e5a928bae8253649)
  passed **61 routine tests** in debug and release on native arm64
  and on x86_64 under Rosetta. Each also passed both rendering exercises,
  the million-file interaction test and the volume test on APFS and
  exFAT images. The native suite passed offline from a Git archive in
  an empty build directory. Formatting, Clippy, Rustdoc and the package
  checks passed again.
- Both Apple targets and `x86_64-pc-windows-msvc` passed locked checks
  and Clippy for all targets. The Windows resource step used Zig 0.17.1
  `rc` locally. This Mac did not link or run the Windows executable. See the
  [native Windows results](#windows-110-release) for 1.1.0.
- The local cargo-audit 0.23.0 run reported the same three unmaintained
  packages [listed above](#tooling-and-platform-status) and no known
  vulnerabilities. None of the three appeared in either Apple or Windows
  normal/build dependency trees. The license inventory was regenerated
  with cargo-about 0.9.3.
- [Package verification](../scripts/verify-macos.sh) extracted fresh arm64,
  x86_64 and universal ZIPs. The checks covered SHA-256, the versioned
  plist, resources, all eleven icon representations, license notices,
  architecture slices, system-library imports, minimum macOS 13.0 and
  strict ad-hoc signature verification. Both universal slices and the
  single-architecture executables passed the export checks.
  The verifier rejected a disposable copy with an incorrect checksum.
  AppKit registered the extracted universal app as a regular application.
  The 512×512 icon from `NSRunningApplication` matched the PNG rendered
  from `NSWorkspace` byte for byte. It showed Diskglint’s colored tiles
  and white glint and differed from a generic app icon.
- Each slice of the extracted universal app started with the
  disposable folder as its argument and a temporary home directory.
  A process sample after six seconds showed the AppKit event loop and
  Metal loaded in both the native and translated processes. Neither
  wrote a startup error. The [live window checks](#desktop-and-display)
  used native arm64.
- These checks used local builds of workspace version 1.1.0. They
  preceded the separate Mac release. No hosted CI, Developer ID signing
  or Apple notarization was used.

### Published macOS 1.1.0

GitHub published [`macos-v1.1.0`](https://github.com/AustinGarrod/diskglint/releases/tag/macos-v1.1.0)
from [`8f51681`](https://github.com/AustinGarrod/diskglint/commit/8f51681c87def91fb0a8dad5f120050ba030abc5)
on December 31, 2026, Eastern time (January 1, 2027 UTC). We downloaded
the universal ZIP and its checksum over anonymous HTTPS. Both matched
the local files byte for byte and their SHA-256 digests on GitHub.

| Public file | SHA-256 |
| --- | --- |
| [Diskglint-1.1.0-macos-universal.zip](https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip) | `099edf4ec182fb87ce2d66434eff061e3117f8d153185d5cc0a120c486ea5500` |
| [Checksum file](https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip.sha256) | `2800f894218ffac65df43b02115a0559dff8fe544a676af2a88e8fb4e086df58` |

The ZIP contained only the app bundle, without AppleDouble metadata.
The extracted files matched the tested app. The package checks passed
on native arm64 and on x86_64 under Rosetta. They included complete and
partial scans, hard-link accounting and refusal to overwrite a CSV report.

**Gatekeeper rejected the downloaded app** during `spctl --assess`.
`codesign --verify --all-architectures --strict` accepted its ad hoc
signature. `syspolicy_check distribution` reported the ad hoc signature
and missing notarization ticket. See the [download precautions](guide.md#macos-13-or-later).

All 110 files in each public source archive (ZIP and tar.gz) matched the
tagged tree, including executable permissions. We built the source ZIP
offline in a fresh directory for each architecture. All 61 routine tests
passed on native arm64 and again on x86_64 under Rosetta. Each run
skipped the four optional exercises covered by the earlier local checks.

After publication, [Latest](https://github.com/AustinGarrod/diskglint/releases/latest)
still opened Windows 1.1.0. We downloaded its installer, portable ZIP
and checksum file again. All three matched GitHub’s digests and both
packages matched the Windows checksum file. The Windows tags and
release assets were unchanged.

### Accounting and cleanup

- The startup volume appeared once. Its label and capacity matched
  Foundation in three readings. The available space was within 1 MiB
  of `NSURLVolumeAvailableCapacityForImportantUsageKey` each time.
  That value can include reclaimable storage. The Mac volume picker
  now labels the column **Available**. Windows retains **Free**.
- On APFS the [small fixture](macos-handoff.md#reproduce-a-scan) produced
  five file names, two folders, **18,874,381 logical bytes** and **10,493,952
  allocated bytes**. The two movie names shared an inode. Diskglint charged
  its blocks once, matching `stat`. Adding a symbolic link kept the
  totals and produced a partial report with exit 3.
- Across multiple batches, 901 files with Unicode names and a resource
  fork matched individual metadata checks. The mixed fixture included a
  sparse file over 8 GiB, a FIFO and a symbolic link. Sorted CSV rows
  matched the starting build. Both universal slices also agreed on the
  sparse Studio sample of 4,110 files, 28 folders and 144,029,696,876
  logical bytes. At `3326f1f` the two extracted slices again produced
  byte-identical CSVs with 4,139 data rows, including the root.
  APFS reported zero allocated data blocks for these length-only files.
  An existing CSV survived an overwrite attempt.
- A separate fixture combined an APFS clone, long paths, quoted names,
  a newline and filesystem compression. All 29 rows matched an independent
  enumeration. A 1,500,000-byte compressed file occupied 12,288 bytes
  according to both the scanner and `stat`.
- An unreadable child yielded a partial CSV containing the readable
  sibling. Selecting the unreadable folder as the root returned 1 and
  created no report. Restoring permissions brought both files back.
- The parent scan counted a mounted disk image as one omission while
  keeping a sibling. Direct tests ran inside fresh directories on
  APFS, case-sensitive APFS, HFS+, exFAT, FAT16 and FAT32 **disk images**.
  Both architectures checked allocations, accented names, a folder changed
  after review, a subsequent permanent deletion and an untouched sibling.
  On case-sensitive APFS both slices reported separate files and folders
  whose names differed only by capitalization.
- In the extracted arm64 app, cancelling **Move to Trash** preserved both
  `restore.txt` and `sibling.txt`. Confirming moved only `restore.txt`.
  The parent refreshed and the item’s inode matched in Trash. Finder’s
  **File → Put Back** restored it. A rescan found both files and both
  SHA-256 values matched.
  Trash was never emptied. A read-only APFS image produced a visible
  Trash failure with both files and their hashes intact.
- The desktop harness exercised cancellation and confirmed permanent
  deletion on disposable items. Adding a child while the confirmation
  was open blocked removal. A file with the macOS Locked flag stopped a
  separate deletion after one of three entries. The error reported the
  count and the refreshed parent showed the remaining items.
- In the extracted universal app, ⌘⌫ opened the Trash review. Escape
  preserved the file. Cancelling **Delete permanently…** also preserved
  the test file and folder. Adding a child while the folder review was
  open caused Diskglint to refuse deletion. Both children still matched
  their backup copies. After ⌘R the next review showed two files and
  one subfolder. Confirming removed that disposable folder. A separate
  confirmation removed the test file. Both parent refreshes were correct.
  The restored file and sibling retained their original hashes and inodes.

### Desktop and display

The arm64 app launched from Finder after extraction. The window followed
the dark system appearance at 2× and displayed a single startup volume.
The initial desktop pass included ⌘W and ⌘Q. The following checks ran in
the extracted universal app on Apple Silicon at `ca3a668`.

- **Finder and selection.** **Show in Finder** highlighted `North Shore.mp4`
  from the tree and `Second name.mp4` from the treemap. The two paths
  shared an inode. Space showed the full path and shared allocation. Copying a
  selected path with ⌘C and pasting with ⌘V into the ⌘F search field
  reproduced the path. Named rows appeared in the accessibility tree.
- **Navigation.** Return zoomed into a folder. Option+Left, Option+Right,
  Option+Up, ⌘[, ⌘] and ⌘↑ moved through history or up to the parent.
  The title followed the folder. Command+comma opened Settings, F1 opened
  the shortcut list and Escape dismissed the dialogs.
- **Open and Save.** ⌘O selected a temporary folder in the native picker.
  Escape cancelled the ⌘E Save panel. Reopening it and saving to a
  separate temporary directory created `Diskglint.csv`. All 13 data rows
  and the header were byte-identical to the same app’s CLI export. This
  sample included Finder metadata, the cleanup fixtures and a skipped
  symbolic link. The CLI exited with status 3 as expected.
- **Retina and resizing.** Window → Move & Resize → Top Left reduced
  the window from 2480×1684 to 1560×1064 pixels, including the title
  bar. At the 780×500-point content minimum, the table hid lower-priority
  columns. Totals and scan time remained visible. The map switched to
  file types when the individual tiles became too small.
- **Live scan.** Escape during enumeration at 3,913 of 4,001 known
  folders returned to the previous six-file view. A second scan showed
  1,000,000 files, 4,000 folders and 8.5 MB logical in 4.9 s. Searching
  for `asset-00139-` returned 250 matches. The time is one reading from
  the app's status bar. The repeated measurements below use a separate
  command-line harness.

The live rescan of the unchanged sample showed “Logical 0 B” beside an
8.5 MB total. The follow-up now says “Logical size unchanged” and shows
a signed difference when the size changes. Interaction tests check both
size modes, scan counters, elapsed time, cancellation, filter counts and
empty results through the accessibility tree.

The next desktop pass used the extracted universal app at `29def1e`
with a temporary home directory for test settings.

- Dragging **Drop Example** from Finder changed the title from
  **Drop Test — Diskglint** to **Drop Example — Diskglint**. The scan
  showed only `Welcome.txt` and no subfolders. Switching between Logical
  and On disk showed 32 B and 4.1 KB respectively.
- The light theme displayed at 2×. Returning the tiled window to its
  previous size restored the file count and modification date columns.
  The new “Logical size unchanged” message appeared in the accessibility
  tree after a rescan.
- In Settings, saving Dark with `*.txt` and rescanning excluded the single
  file. Scan details showed one exclusion. Selecting System, clearing the
  rule with ⌘A and Delete, then rescanning restored the file. A search
  without a match showed “0 matches” and Escape restored the table.

In the earlier Save sheet, **Edit → Select All** and **Edit → Paste** worked.
Simulated ⌘V left the filename and the nested Go to Folder field unchanged.
The same input behaved identically in a separate, minimal AppKit app
with a standard Save sheet. It worked in a regular text field and Finder’s
Go to Folder field.

One repeat of ⌘O at `29def1e` terminated the app when AppKit returned
`nil` from `+[NSOpenPanel openPanel]`. The [updated sheets](../src/work/panels.rs)
handle missing panels and aborted requests as recoverable errors. Cancelling
keeps the current scan. A separate local test created three pairs of real
AppKit panels per architecture and checked folder-only selection, New
Folder, the CSV file type and the suggested filename. A test double
returned `nil` 100 times per panel per architecture. All 400 calls
returned safely.

For a live check of the new sheets at `3326f1f`, a temporary test build
exercised the ⌘O and ⌘E menu shortcuts on each architecture. It checked
each visible sheet, cancelled it and verified that Paste returned to
the app. A second pass used disposable starting directories and
simulated confirmation with `NSModalResponseOK`.
The chosen folder appeared in the title and the exported report matched
the packaged CLI byte for byte. These automated checks exercised the
callbacks without clicking the system Open or Save buttons.

The exclusion check also exposed a misleading “No readable items” message.
The table now distinguishes folders where all entries were excluded,
incomplete scans and folders with no files. Tests cover each case.

The interaction harness covered folder drops, search, filters, zoom,
history, Option+arrows, sorting, both map modes, exclusions, keyboard
focus, scan cancellation and appearance changes. Each architecture
produced 31 offscreen GPU frames including light and dark content, a
780×500 layout, progress and waiting states, Help, cleanup dialogs and
a 1060×670-point viewport at **2120×1340 pixels**. All dimensions matched.
In the seven pairs of 2× frames at `3326f1f`, differences greater than
eight levels in any 8-bit color channel were confined to the status bar
with the measured scan duration. The compact volume screens matched
byte for byte.

The example below uses synthetic files. Offscreen frames exclude native
window borders and sheets.

![Diskglint on macOS with a movie selected in the tree, file types and map](images/macos.png)

### Million-file APFS measurements

The [fixture and commands](#macos) use eight readers and 250 files per
folder. Both optimized builds scanned the same **1,000,000 files and
4,000 folders**. They reported 8,500,000 logical bytes, 4,096,000,000
allocated bytes, no aliases, no estimates and no omissions. Both reserved
99,614,720 bytes in the node and name vectors.

Each row shows medians of five new `measure --views` processes after
one warm-up per build. The runs were interleaved with caching enabled.
The first view is the median of each run’s paired scan and index times.
Peak resident memory comes from `/usr/bin/time -l` over the entire
command, including ranking and search.

| Build | Scan and account | Index and tree | First view | Rank 1M files | Search 250 matches | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `c244e96` | 7,015.5 ms | 57.2 ms | 7,073.0 ms | 230.1 ms | 69.6 ms | 124.7 MiB |
| `ca3a668` | 4,020.6 ms | 56.3 ms | 4,077.5 ms | 226.7 ms | 52.5 ms | 124.3 MiB |

The median first view took **42% less time**. The five updated runs ranged
from 3.91 to 4.16 s, compared with 7.01 to 7.52 s for the starting build.

For a repeat, we generated a fresh million-file tree and ran the same
interleaved comparison. The `measure` executables from `29def1e` and
`ca3a668` were byte-identical. On this second tree the median first view
fell from 8,809.2 ms on `c244e96` to 5,460.9 ms on `29def1e`, **38% less
time**. Peak resident memory was 124.6 and 124.5 MiB respectively. Both
builds reported the same counts, byte totals and 250 matches. Both
reserved 103,809,024 bytes in the node and name vectors on this tree.

This workload measures warm metadata reads for very small files in evenly
sized folders. Whole-volume scans, other filesystems and cold caches can
behave differently.

Two additional APFS samples used the same worker count, warm-up and
interleaved five-run method. These results show how much the relative
speedup varied with the number of entries per directory.

| Layout | First view on `c244e96` | First view on `ca3a668` |
| --- | ---: | ---: |
| 65,537 files in a single folder | 184.2 ms | 130.9 ms |
| 16,384 folders with one file each | 261.8 ms | 232.4 ms |

Across the two samples, each universal slice exported 98,307 data rows
including the two roots. Relative paths, file sizes, file allocations,
modification times and root totals matched an independent enumeration.

A separate trace reported 4,001 known folders including the root and a
312 ms maximum gap between observed changes during enumeration. The
optimized arm64 desktop harness cancelled after 10,000 files, retained
the prior snapshot and reached a fresh initial view in 3.93 s across 526
steps. It selected row 1,000,000 and found 250 matches. The slowest
step took 5.22 ms before GPU submission. The harness pauses 5 ms between
steps during the full scan and does not measure display frame rate.

The x86_64 release harness under Rosetta cancelled after 10,250 files,
then reached the first view in 4.13 s across 531 steps. Its slowest step
took 7.64 ms before GPU submission. The same selection and search checks
passed. Both harness timings are individual runs on the M1 Pro.
On the second tree the updated harness at `29def1e` reached the first
view in 5.80 s on arm64 and 5.86 s under Rosetta. The slowest steps took
5.64 ms and 17.12 ms respectively. Cancellation, selection and search
passed on both architectures.

At `3326f1f` the release harness repeated the checks on a third
million-file tree. With another local build running, the first view took
4.95 s on arm64 and 5.01 s under Rosetta. After compilation finished,
the repeat took **4.53 s** and **4.62 s**, respectively. In each repeat,
cancelling after 10,000 files kept the previous scan. The next scan
allowed selection of the final row and returned 250 search matches.
These are individual checks, separate from the interleaved comparisons.

### Coverage still needed

Visual confirmation of the icon in the Dock and a physical keyboard
paste in the native Save panel remain open.

Native Intel hardware, macOS 13, physical removable drives, macOS privacy
prompts, VoiceOver and network volumes remain unverified. Rosetta ran
on the M1 Pro. The permission fixtures used ordinary directory mode bits.
No broad disk access was granted.

## Repeat the benchmark

### macOS

Use an unsynced APFS temporary location with room for a million directory
entries and about 4 GB of file allocations. Each `measure` invocation is
a new process. The first run warms the cache. `time -l` reports the peak
resident set for the whole command, including the extra views.

```sh
work=$(mktemp -d "${TMPDIR:-/tmp}/diskglint-bench.XXXXXXXX")
sample="$work/Million"
cargo build -p diskglint-engine --release --locked --examples
./target/release/examples/populate "$sample" 4000 250
./target/release/examples/measure "$sample" 8 --views
for run in 1 2 3 4 5; do
  /usr/bin/time -l ./target/release/examples/measure "$sample" 8 --views
done
./target/release/examples/trace_scan "$sample" 8
DISKGLINT_LARGE="$sample" cargo test -p diskglint --bin diskglint \
  --release --locked large_scan_stays_interactive -- --ignored --nocapture
```

To vary the directory layout, use two fresh sibling samples under the
same temporary directory. For the first one, scan the collection itself
so that all files are direct children of the root.

```sh
./target/release/examples/populate "$work/Wide" 1 65537
./target/release/examples/populate "$work/Groups" 16384 1
./target/release/examples/measure "$work/Wide/collection-00000" 8 --views
./target/release/examples/measure "$work/Groups" 8 --views
```

After reviewing the path, remove only the generated benchmark directory.

### Windows

On Windows, start with a small fixture if disk space or time is limited.
Creating and removing a million files takes much longer than scanning them.
The generator refuses an existing directory.

```powershell
$sample = Join-Path $env:TEMP ("Diskglint-bench-" + [guid]::NewGuid())
cargo build -p diskglint-engine --release --locked --examples
./target/release/examples/populate.exe $sample 4000 250
./target/release/examples/measure.exe $sample 1 --views
1..5 | ForEach-Object { ./target/release/examples/measure.exe $sample 8 --views }
$env:DISKGLINT_LARGE = $sample
cargo test -p diskglint --bin diskglint --release --locked large_scan_stays_interactive -- --ignored --nocapture
```

The recorded final series used the explicit `x86_64-pc-windows-msvc`
target and static runtime flags from [Package-Windows.ps1](../scripts/Package-Windows.ps1).
The commands above use the default host target. Inspect the generated
folder before removing only that fixture. The original million-file
fixture was removed after the checks.
