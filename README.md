<p align="center">
  <img src="assets/diskglint.png" alt="" width="84" height="84">
</p>

<h1 align="center">Diskglint</h1>

<p align="center">
  See what fills your drive. Follow a tile to the exact file.
</p>

<p align="center">
  <strong><a href="https://github.com/AustinGarrod/diskglint/releases/download/v1.0.0/Diskglint-1.0.0-windows-x64-setup.exe">Download for Windows x64</a></strong>
  &nbsp; · &nbsp;
  <a href="https://github.com/AustinGarrod/diskglint/releases/download/v1.0.0/Diskglint-1.0.0-windows-x64-portable.zip">Portable ZIP</a>
  &nbsp; · &nbsp;
  <a href="https://github.com/AustinGarrod/diskglint/releases/download/v1.0.0/SHA256SUMS.txt">SHA-256</a>
  &nbsp; · &nbsp;
  <a href="docs/guide.md">User guide</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/dark.png">
  <img src="docs/images/light-selected.png" alt="Diskglint showing the Studio directory, a ranked extension list and a color-coded treemap. Films occupies about a third of the folder." width="1240">
</picture>

*Screenshots show the current `main` branch. The Windows downloads above
contain [version 1.0.0](https://github.com/AustinGarrod/diskglint/releases/tag/v1.0.0),
which predates the [scan and cleanup changes](CHANGELOG.md#unreleased).*

Diskglint is a Rust desktop disk usage analyzer inspired by WinDirStat.
Scan a drive or a folder, compare the largest files and zoom into the
directories that hold them. The tree, extension list and map work from one
snapshot, so you can explore without reading the disk again.

**Local by design.** Diskglint reads filesystem metadata. It keeps the scan
in memory, runs under your account and sends no telemetry. There is no
indexing service or sign-in.

## Get started

1. **Windows x64** — Run the [per-user installer](https://github.com/AustinGarrod/diskglint/releases/latest)
   or extract the portable ZIP and open `Diskglint.exe`. Neither requires Rust.
   The release is unsigned. Check the [download and verification instructions](docs/guide.md#install-and-verify).
2. Select **Scan** beside a drive, choose a folder or drop one on the window.
   Click the time or skipped count at bottom left to see what the scan covered.
3. Click a large tile, press **Space** to see the full path and both sizes,
   then right-click to reveal it in Explorer. Double-click a folder to zoom.
4. Use **Largest files** to compare files across subfolders. Choose an
   extension or press **Ctrl+F** to narrow the results. **Esc** clears filters.

**macOS** — Apple Silicon and Intel source targets and a
[local bundle script](docs/releasing.md#macos-development-builds) are included.
Both targets have been type-checked from Windows. The [Mac checklist](docs/macos-handoff.md)
includes a reproducible test folder and local packaging commands. Native build, launch,
Finder and Trash verification are [tracked here](https://github.com/AustinGarrod/diskglint/issues/1).
There is no Mac binary in this release.

## Explore space from different angles

| Question | What to try |
| --- | --- |
| How much did this folder change? | Rescan it from its context menu. **Scan details** compares the totals before and after the update. |
| Why is this file so large? | Switch between **Logical** and **On disk**. Shared hard-link allocations count once. |
| Is it one large download or hundreds of smaller ones? | Switch the treemap from **By folder** to **By type**. Click a type to filter the list. |
| How do I clean up? | Review the full path, then move the item to the Recycle Bin or Trash. The current source also offers a separate **Delete permanently…** command that you can’t undo. |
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

### Performance

Diskglint enumerates directories concurrently, batches Windows directory
metadata and renders only visible rows. On one Windows 11 machine, the
median of five warm scans of **one million small files** was **217 ms**.
Peak working set through scanning was about **105 MiB**. These figures
cover the engine on a generated NTFS fixture. A mixed Windows system
directory took several seconds. See the [measurements, variation and test method](docs/validation.md).
The [published package checks](docs/validation.md#published-release-verification)
cover the actual downloads.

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
