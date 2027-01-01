<p align="center">
  <img src="assets/diskglint.png" alt="" width="84" height="84">
</p>

<h1 align="center">Diskglint</h1>

<p align="center">
  See what fills your drive. Follow a tile to the exact file.
</p>

<p align="center">
  <strong>1 million small files in 185 ms</strong> · <a href="#performance">2.32× as fast as WinDirStat</a><br>
  <sub>Median of 10 warm NTFS folder scans on one Windows 11 PC</sub>
</p>

<p align="center">
  <strong><a href="https://github.com/AustinGarrod/diskglint/releases/download/v1.1.0/Diskglint-1.1.0-windows-x64-setup.exe">Download for Windows x64</a></strong>
  &nbsp; · &nbsp;
  <a href="https://github.com/AustinGarrod/diskglint/releases/download/v1.1.0/Diskglint-1.1.0-windows-x64-portable.zip">Portable ZIP</a>
  &nbsp; · &nbsp;
  <a href="https://github.com/AustinGarrod/diskglint/releases/download/v1.1.0/SHA256SUMS.txt">SHA-256</a>
  &nbsp; · &nbsp;
  <a href="docs/guide.md">User guide</a>
</p>

<p align="center">
  <strong><a href="https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip">Download for macOS 13+</a></strong>
  &nbsp; · &nbsp;
  Apple Silicon and Intel
  &nbsp; · &nbsp;
  <a href="https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip.sha256">SHA-256</a>
  <br>
  Ad hoc signature, no Apple notarization. macOS may block the app.
  <a href="docs/guide.md#macos-13-or-later">Read before opening</a>.
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/dark.png">
  <img src="docs/images/light-selected.png" alt="Diskglint showing the Studio directory, a ranked extension list and a color-coded treemap. Films occupies about a third of the folder." width="1240">
</picture>

**Diskglint 1.1.0** · [Windows release](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0)
· [macOS release](https://github.com/AustinGarrod/diskglint/releases/tag/macos-v1.1.0)

Diskglint is a Rust desktop disk usage analyzer inspired by WinDirStat.
Scan a drive or a folder, compare the largest files and zoom into the
directories that hold them. The tree, extension list and map work from one
snapshot, so you can explore without reading the disk again.

**Local by design.** Diskglint reads filesystem metadata. It keeps the scan
in memory, runs under your account and sends no telemetry. There is no
indexing service or sign-in.

## Get started

**Windows x64** — Run the [per-user installer](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0)
or extract the portable ZIP and open `Diskglint.exe`. Both are unsigned.
See the [verification instructions](docs/guide.md#install-and-verify).

**macOS 13+** — [Verify the universal ZIP](docs/guide.md#macos-13-or-later),
extract it and move Diskglint to Applications. This build has no Developer ID
signature or Apple notarization. See the [Mac interface](docs/images/macos.png).

1. Click a drive or volume, choose a folder or drop one on the window.
   The bottom bar shows scan time beside the totals. Click **Scan details**
   to see what the scan covered.
2. Click a tile and press **Space** to see the full path and both sizes.
   Right-click to reveal the item in Explorer or Finder. Double-click a
   folder to zoom.
3. Use **Largest files** to compare files across subfolders. Choose an
   extension or press **Ctrl+F** or **⌘F** to search. **Esc** clears filters.

The [M1 Pro checks](docs/validation.md#native-macos) include Finder selection,
Trash and Put Back, permanent deletion on test copies, CSV export and
a million-file scan. The x86_64 suite ran under Rosetta. Native Intel
and physical removable-drive checks remain open.

## Explore space from different angles

| Question | What to try |
| --- | --- |
| How much did this folder change? | Rescan it from its context menu. **Scan details** compares the totals before and after the update. |
| Why is this file so large? | Switch between **Logical** and **On disk**. Shared hard-link allocations count once. |
| Is it one large download or hundreds of smaller ones? | Switch the treemap from **By folder** to **By type**. Click a type to filter the list. |
| How do I clean up? | Press **Delete** on Windows or **⌘⌫** on macOS to review a move to the Recycle Bin or Trash. **Delete permanently…** requires a separate confirmation and can’t be undone. |
| Can I keep a record? | Export the current folder to CSV or use the [command-line export](docs/guide.md#export-a-report). |

![Largest files ranked by size above a treemap grouped by extension](docs/images/light-types.png)

The images are frames from the application on Windows. The [drive chooser](docs/images/compact-drives.png)
shows fictional drives. The [sample directory](scripts/New-Sample.ps1)
contains real sparse files with fictional names. Its logical size is much
larger than the storage it occupies. Compare the [light](docs/images/light-selected.png)
and [dark](docs/images/dark.png) views.

### What the numbers mean

A scan is a measurement of the items Diskglint could read. Links, mounted
filesystems below the root, Windows reparse points, exclusions and permissions
can leave gaps. Directory sizes include their descendants. Allocation can
also be shared outside the scan. [Read the accounting rules and limitations](docs/guide.md#understand-the-totals)
before using a total to estimate how much space you could recover.

## Performance

At default worker counts, Diskglint 1.1.0 scanned **one million small
files** and prepared the folder tree and file type totals in **under a
quarter of a second on all 10 runs**. The median was 185 ms, compared
with 429 ms for WinDirStat 2.9.3. That’s **57% less time**.

Diskglint was **3.54× as fast** on the 22,036 files in 427 Rust packages
from its own lockfile. The largest speedup came from a test with 65,537
files in a single folder.

| Folder contents | Diskglint | WinDirStat | Diskglint speedup |
| --- | ---: | ---: | ---: |
| 1,000,000 files in 4,000 folders | 185 ms | 429 ms | **2.32×** |
| 100,000 files in 400 folders | 19.1 ms | 73.1 ms | 3.84× |
| 22,036 files from 427 Rust packages | 45.2 ms | 160 ms | **3.54×** |
| 16,384 folders with one file each | 183 ms | 991 ms | 5.42× |
| 65,537 files in a single folder | 32.2 ms | 564 ms | 17.55× |
| 4,110 files in the Studio sample | 2.50 ms | 34.6 ms | 13.84× |

Each time is the median of 10 warm NTFS folder scans on one Windows 11
PC. The default worker counts were 12 for Diskglint and 4 for WinDirStat.
**With 12 workers each**, the million-file scan took **206 ms vs 380 ms**
(46% less time). Both tools agreed on file counts, folder counts and byte
totals.

The tests used optimized builds from both Windows release tags. The
timers exclude startup, CSV writing and on-screen rendering. Cold caches
and elevated whole-drive scans can give different results.

[Full results, raw timings and reproduction steps](docs/windirstat.md)
· [CSV exports with the published apps](docs/windirstat.md#from-launch-to-a-finished-csv)
· [Earlier Diskglint timings](docs/validation.md#timing-the-first-view)
· [Windows package checks](docs/validation.md#windows-110-release)

## Build from source

Use stable Rust with the native build tools for your platform.
[Development setup](docs/development.md) covers the prerequisites,
local tests, screenshots and benchmarks.

```sh
git clone https://github.com/AustinGarrod/diskglint.git
cd diskglint
cargo run --locked --release -p diskglint
```

| Using Diskglint | Working on Diskglint |
| --- | --- |
| [Guide and keyboard shortcuts](docs/guide.md) | [Architecture](docs/architecture.md) |
| [Release history](CHANGELOG.md) | [Design research](docs/design.md) |
| [Report a problem](https://github.com/AustinGarrod/diskglint/issues/new/choose) | [Contributing](CONTRIBUTING.md) |
| [Known limits](docs/guide.md#known-limitations) | [Packaging and releases](docs/releasing.md) |

Diskglint is released under the [MIT license](LICENSE).
[Third-party acknowledgements](THIRD_PARTY.md) cover libraries, fonts, icons
and packaging tools.
