# Diskglint and WinDirStat on Windows

[README](../README.md#performance) · [Individual timings](benchmarks/windirstat.csv) · [Repeat the comparison](#repeat-the-comparison)

On a Windows 11 PC, Diskglint 1.1.0 scanned **one million small files**
and prepared the folder tree and file type totals in a median **185 ms**.
WinDirStat 2.9.3 took **429 ms** on the same files. That’s **244 ms**
saved, or **57% less time**.

With default worker counts, Diskglint had the lower median on
[all six folder layouts](#what-the-tests-cover).
The smallest speedup was **2.32×** on the million-file tree. The largest
was **17.55×** with 65,537 files directly in one folder. Across 427 Rust
packages from Diskglint’s lockfile, the speedup was **3.54×**.

## Folder scans

The tests ran on January 1, 2027. Each timing cell shows the median and
the full range in milliseconds across ten warm runs. Speedup is
WinDirStat’s median divided by Diskglint’s. Time saved is the difference
divided by WinDirStat’s median. Both use the values before rounding.

| Sample | Diskglint, 12 workers | WinDirStat, 4 workers | Speedup | Time saved |
| --- | ---: | ---: | ---: | ---: |
| Million | 184.95 (172.2–224.5) | 429.30 (411.3–482.5) | 2.32× | 56.9% |
| Balanced | 19.05 (17.3–21.6) | 73.14 (68.2–85.3) | 3.84× | 74.0% |
| Vendor | 45.20 (37.3–50.5) | 159.90 (154.1–171.3) | 3.54× | 71.7% |
| Groups | 182.85 (173.4–190.6) | 990.52 (964.5–1,025.5) | 5.42× | 81.5% |
| Wide | 32.15 (31.3–39.9) | 564.26 (548.8–632.4) | 17.55× | 94.3% |
| Studio | 2.50 (2.1–5.1) | 34.59 (33.7–39.3) | 13.84× | 92.8% |

Folder layout mattered. The **Groups** tree had roughly a quarter as
many files as **Wide**, but each file lived in a separate directory.
Both tools took longer on Groups. Diskglint saved the most time there,
about **808 ms**. The large ratio for **Studio** amounts to **32 ms**
saved on a small tree.

### Matching the worker counts

The first comparison used 12 directory workers for Diskglint, matching
its [automatic setting](https://github.com/AustinGarrod/diskglint/blob/v1.1.0/crates/engine/src/scan.rs#L123-L130)
on this PC, and WinDirStat’s [default of four](https://github.com/windirstat/windirstat/blob/40d77b693e1e1059aba21412268b3cbaa09cec62/windirstat/Options.h#L313-L314).
The next two series set both scanners to four and then twelve workers.
Each pair of medians is **Diskglint / WinDirStat** in milliseconds.
Each app can use additional threads for work beyond directory enumeration.

| Sample | 4 workers each | Speedup | 12 workers each | Speedup |
| --- | ---: | ---: | ---: | ---: |
| Million | 264.45 / 431.75 | 1.63× | 206.00 / 380.33 | 1.85× |
| Balanced | 23.85 / 68.48 | 2.87× | 18.75 / 70.25 | 3.75× |
| Vendor | 61.55 / 164.89 | 2.68× | 46.45 / 108.28 | 2.33× |
| Groups | 209.30 / 955.44 | 4.56× | 185.75 / 975.24 | 5.25× |
| Wide | 32.05 / 564.72 | 17.62× | 32.45 / 564.00 | 17.38× |
| Studio | 2.30 / 35.27 | 15.34× | 2.35 / 37.93 | 16.14× |

On **Million**, Diskglint took **39% less time** at four workers each
and **46% less time** at twelve each. The two series with Diskglint at
twelve workers gave different medians (185 ms and 206 ms), a reminder
that repeat runs vary even on the same PC.

Across all six layouts and three worker configurations, Diskglint
recorded the shorter time in **all 180 scan pairs**.

### From launch to a finished CSV

A separate test used the unmodified Windows x64 portable releases of
[Diskglint](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0)
and [WinDirStat](https://github.com/windirstat/windirstat/releases/tag/release/v2.9.3).
An external timer measured `Diskglint --export` and `WinDirStat /SaveTo`
from launch through scanning, report generation and exit, with each
program’s default settings. Completing a million-file report took
**2.02 s vs 2.20 s**, or **8.3% less time** for Diskglint.

| Sample | Diskglint median (ms) | WinDirStat median (ms) | Speedup | Time saved (ms) |
| --- | ---: | ---: | ---: | ---: |
| Million | 2,022.42 | 2,204.33 | 1.09× | 181.90 |
| Balanced | 256.04 | 421.21 | 1.65× | 165.16 |
| Vendor | 188.45 | 370.89 | 1.97× | 182.44 |
| Groups | 299.94 | 1,185.80 | 3.95× | 885.86 |
| Wide | 181.95 | 1,016.04 | 5.58× | 834.09 |
| Studio | 83.76 | 218.15 | 2.60× | 134.39 |

Diskglint finished first in all 60 export pairs. The biggest time
saving was **886 ms** for the tree with one file per folder.

The two CSV layouts differ. Diskglint writes relative paths.
WinDirStat writes absolute paths and [sorts entries by name](https://github.com/windirstat/windirstat/blob/40d77b693e1e1059aba21412268b3cbaa09cec62/windirstat/CsvLoader.cpp#L415-L446)
for export. On **Million** the reports occupied 82,413,707 and 182,801,777
bytes respectively, with a 75-character root path. Moving the sample
can change the size of WinDirStat’s report.

## What the tests cover

The test PC ran Windows 11 Pro 24H2 x64 (build 26100.9711) on a Ryzen 5
7600X with 12 logical processors, 32 GB of RAM and a Kingston NV2 NVMe
SSD. Both programs ran under the same Windows account without elevation.
All inputs were individual NTFS folders. Windows caching stayed enabled.

| Sample | Files | Subfolders | Logical bytes | Contents |
| --- | ---: | ---: | ---: | --- |
| Million | 1,000,000 | 4,000 | 8,500,000 | 250 small files per folder |
| Balanced | 100,000 | 400 | 850,000 | 250 small files per folder |
| Vendor | 22,036 | 4,527 | 507,278,977 | 427 packages from the Windows release lockfile |
| Groups | 16,384 | 16,384 | 139,264 | One small file per folder |
| Wide | 65,537 | 0 | 557,057 | All files directly under the selected root |
| Studio | 4,110 | 28 | 144,029,696,876 | The screenshot sample with sparse media files |

The [small-file generator](https://github.com/AustinGarrod/diskglint/blob/v1.1.0/crates/engine/examples/populate.rs)
cycles through ten extensions and file lengths of 1–16 bytes. Studio
uses [sparse files](../scripts/New-Sample.ps1) to represent large media.
Both apps read filesystem metadata. Neither had to read 144 GB of media.

### Timing boundaries

- **Diskglint** used the optimized [`measure --views` example](https://github.com/AustinGarrod/diskglint/blob/v1.1.0/crates/engine/examples/measure.rs)
  from the Windows tag [`v1.1.0`](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0).
  Each result adds that process’s `scan_ms` and `index_ms` (reported to
  0.1 ms). This includes accounting, the logical-size index, extension
  totals and the initial tree list. Ranking and search run after the timer.
  The export test used the published Windows x64 portable executable.
- **WinDirStat** used a local x64 Release build of
  [`release/v2.9.3`](https://github.com/windirstat/windirstat/releases/tag/release/v2.9.3)
  from [`40d77b6`](https://github.com/windirstat/windirstat/tree/40d77b693e1e1059aba21412268b3cbaa09cec62).
  The [build script](../scripts/benchmarks/Build-WinDirStat.ps1) first
  builds the ordinary program, then adds a steady clock from entry to
  [`StartScan`](https://github.com/windirstat/windirstat/blob/40d77b693e1e1059aba21412268b3cbaa09cec62/windirstat/WinDirStatModel.cpp#L78)
  through [scan finalization and extension processing](https://github.com/windirstat/windirstat/blob/40d77b693e1e1059aba21412268b3cbaa09cec62/windirstat/WinDirStatModel.Actions.cpp#L1276-L1288).
  It prints elapsed microseconds and the worker setting after the clock
  stops. The normal `/SaveTo` operation then writes the validation report.

The timers cover each tool’s own work to prepare the folder tree and
file types. WinDirStat’s quiet scan still updates a hidden window and
[queues candidates for its largest-files list](https://github.com/windirstat/windirstat/blob/40d77b693e1e1059aba21412268b3cbaa09cec62/windirstat/Item.cpp#L68-L82).
Diskglint’s example has no window and ranks files on demand.
The scan times exclude process startup and CSV writing. They do not
measure how soon a user sees the treemap. Cold caches, network storage,
macOS and WinDirStat’s elevated
[full-drive NTFS scan](https://github.com/windirstat/windirstat/blob/40d77b693e1e1059aba21412268b3cbaa09cec62/windirstat/Item.cpp#L1114-L1136)
are outside the scope of these tests. The [earlier Diskglint measurements](validation.md#timing-the-first-view)
came from a separate session and do not enter these ratios.

### Order and checks

For each sample and setting, the [runner](../scripts/benchmarks/compare.py)
enumerated the directory independently, warmed up both tools once,
then started a fresh process for every measurement. Each tool went
first in five of the ten pairs. The [timing CSV](benchmarks/windirstat.csv)
records the order and both times in milliseconds for all 180 scan pairs
and 60 export pairs. Modes `4` and `12` specify equal worker counts.

After each pair, the runner checked both programs’ file and folder
counts and logical sizes against the independent listing. It also
required both programs to agree on total allocated bytes. For every
report it checked each path, entry kind and file length and rejected
duplicates and omissions. Report validation ran outside the timers.
The timing data contains no paths or individual file details.

### Earlier run under restricted permissions

An [earlier set of 240 pairs](benchmarks/windirstat-restricted.csv)
ran in a restricted environment on the same PC. At default worker
counts, the million-file medians were **324 ms vs 475 ms** (1.47×).
The earlier export test used a local, uninstrumented WinDirStat release
build. The tables above use the repeat under a standard Windows account,
with both published executables for exports. The two data sets are
separate. The tests did not isolate why the timings changed.

### Check the figures from the CSV

Run this Python snippet from the repository root to recompute the
medians, speedups and percentage of time saved without building either app.

```python
import csv
from collections import defaultdict
from decimal import Decimal, ROUND_HALF_UP, getcontext
from statistics import median

getcontext().rounding = ROUND_HALF_UP
groups = defaultdict(list)
with open("docs/benchmarks/windirstat.csv", newline="") as data:
    for row in csv.DictReader(data):
        groups[row["mode"], row["sample"]].append(
            (Decimal(row["diskglint_ms"]), Decimal(row["windirstat_ms"]))
        )
for (mode, sample), pairs in groups.items():
    dg, wd = map(median, zip(*pairs))
    print(mode, sample, f"{dg:.2f} ms / {wd:.2f} ms", f"{wd/dg:.2f}×", f"{1-dg/wd:.1%}")
```

## Repeat the comparison

Use PowerShell 7.2 or later on Windows x64, Python 3.10 or later, Git,
Rust and a Visual Studio 2022 developer shell with MSBuild, MSVC v143,
ATL and the Windows SDK. This run used Rust 1.101.0, MSVC 19.44 and
xxHash 0.8.3. WinDirStat’s project normally selects v145. The script
selects the installed v143 toolset with C++23 preview and disables debug
symbol generation. The release optimization settings stay in effect.

Start in this repository with the Windows release tag available.
Use a short, unsynced local NTFS path. Creating and removing over a
million files takes several minutes. Keep enough free space for the
builds, files and temporary exports.

```powershell
$id = [guid]::NewGuid().ToString('N').Substring(0,8)
$work = (New-Item -ItemType Directory -Path ".local/compare-$id").FullName
git archive --format=zip --output="$work/src.zip" v1.1.0
Expand-Archive "$work/src.zip" "$work/src"
$manifest = "$work/src/Cargo.toml"
$flags = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    cargo build --manifest-path $manifest --release --locked -p diskglint-engine `
        --target x86_64-pc-windows-msvc --example measure --example populate
} finally { $env:RUSTFLAGS = $flags }
$examples = "$work/src/target/x86_64-pc-windows-msvc/release/examples"

git clone --depth 1 --branch release/v2.9.3 https://github.com/windirstat/windirstat.git "$work/wds"
git clone --depth 1 --branch v0.8.3 https://github.com/Cyan4973/xxHash.git "$work/wds/contrib/xxhash"
./scripts/benchmarks/Build-WinDirStat.ps1 -Source "$work/wds" -Destination "$work/bin"
```

For the export test, use the published Windows x64 executables.
Download the [Diskglint portable ZIP](https://github.com/AustinGarrod/diskglint/releases/download/v1.1.0/Diskglint-1.1.0-windows-x64-portable.zip)
and [WinDirStat portable ZIP](https://github.com/windirstat/windirstat/releases/download/release/v2.9.3/WinDirStat.zip)
into `$work`. These are the SHA-256 digests of the two archives tested.

```powershell
$dg = "$work/Diskglint-1.1.0-windows-x64-portable.zip"
$wd = "$work/WinDirStat.zip"
if ((Get-FileHash $dg).Hash -ne '33d63791a6373a070d01f6bbb43398a39d1fa02c05d93cb7a417f93eca86a9a4') {
    throw 'Unexpected Diskglint archive'
}
if ((Get-FileHash $wd).Hash -ne 'c980fee14389eb3a160415b0a07361900f3630f232501884863fec40f369a4a4') {
    throw 'Unexpected WinDirStat archive'
}
Expand-Archive $dg "$work/dg"
Expand-Archive $wd "$work/wd"
$null = New-Item -ItemType Directory -Path "$work/pair"
Copy-Item "$work/wd/x64/WinDirStat.exe", "$work/bin/WinDirStat-timed.exe" -Destination "$work/pair"

& "$examples/populate.exe" "$work/Million" 4000 250
& "$examples/populate.exe" "$work/Balanced" 400 250
& "$examples/populate.exe" "$work/Wide" 1 65537
& "$examples/populate.exe" "$work/Groups" 16384 1
cargo vendor --manifest-path $manifest --locked --versioned-dirs "$work/Vendor"
& "$work/src/scripts/New-Sample.ps1" -Path "$work/Studio"

python scripts/benchmarks/compare.py --fixtures $work --windirstat "$work/pair" `
    --measure "$examples/measure.exe" --diskglint "$work/dg/Diskglint/Diskglint.exe" `
    --output "$work/timings.csv"
```

For a shorter run, generate just the desired samples and add, for
example, `--samples Balanced Vendor --modes default --pairs 4`.
For exports alone, skip the WinDirStat build and the two lines that
create and populate `$work/pair`. Use `--windirstat "$work/wd/x64"`
and `--modes export`. You can omit `--measure` for this run.

The runner uses a temporary copy of WinDirStat with its own adjacent INI.
Keep the timing file if needed, then review and remove only the new
scratch directory.
