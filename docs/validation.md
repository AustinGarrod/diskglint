# Windows validation and performance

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
Linking on macOS, live display, Finder, permissions, Trash, packaging and
Gatekeeper behavior still need a Mac. Screen reader acceptance, mapped drives,
network latency and non-NTFS provider coverage also remain open.

## Interface update for 1.1.0

At the first desktop revision after 1.0.0, all 32 routine tests passed
on the same Windows host. The new checks cover both map
choices, selection, the folder copy control and label contrast across the
map palette. The shell action itself still needs native Mac verification.
Formatting, Clippy with warnings denied, Rust documentation and locked
type checks for both Apple targets passed.

The offscreen desktop test rendered the drive picker, results and dialogs
against the Studio sample and synthetic drive labels. Review covered light
and dark themes, a 780×500 window and 150% display scaling. A separate
optimized Windows build exported the same 4,110 files and 28 folders with
only system directories on PATH. An NTFS equivalent of the
[Mac sample](macos-handoff.md#reproduce-a-scan) produced 18,874,381 logical
bytes, one shared allocation and exit code 3 after adding a junction.
The Mac instructions and packager passed a Bash syntax check. Native
macOS testing remains open.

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
with synthetic progress data. Native macOS testing remains open.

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

## Repeat the benchmark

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
