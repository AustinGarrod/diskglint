"""Compare Diskglint 1.1.0 and WinDirStat 2.9.3 on the fixtures in docs/windirstat.md."""

import argparse
import csv
import os
import re
import shutil
import stat
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


SAMPLES = {
    "Million": "Million",
    "Balanced": "Balanced",
    "Wide": "Wide/collection-00000",
    "Groups": "Groups",
    "Vendor": "Vendor",
    "Studio": "Studio",
}


def inventory(root):
    """Read file lengths independently and reject links in the disposable tree."""
    entries = {}
    prefix_length = len(str(root)) + 1
    pending = [root]
    while pending:
        with os.scandir(pending.pop()) as children:
            for child in children:
                info = child.stat(follow_symlinks=False)
                if info.st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT:
                    raise ValueError("Unexpected reparse point")
                folder = child.is_dir(follow_symlinks=False)
                if folder:
                    pending.append(child.path)
                entries[child.path[prefix_length:]] = None if folder else info.st_size
    return entries


def read_report(path, root, entries, diskglint):
    """Check each relative path, kind and file length exactly once. Return root totals."""
    remaining = entries.copy()
    prefix = str(root) + "\\"
    with path.open(encoding="utf-8-sig", newline="") as file:
        rows = csv.reader(file)
        next(rows)  # Column names can be localized. Positions are for the pinned versions.
        summary = next(rows)
        if diskglint:
            if summary[:2] != [".", "Folder"] or summary[7] != "false":
                raise ValueError("Missing root or partial Diskglint export")
            totals = summary[4:6] + summary[2:4]
        else:
            if summary[0].rstrip("\\") != str(root):
                raise ValueError("Unexpected WinDirStat root")
            totals = summary[1:5]
        for row in rows:
            if diskglint:
                name = row[0]
                if row[1] not in ("Folder", "File"):
                    raise ValueError("Unexpected Diskglint entry type")
                length = None if row[1] == "Folder" else int(row[2])
            else:
                if not row[0].startswith(prefix):
                    raise ValueError("Unexpected WinDirStat path")
                name = row[0][len(prefix):]
                # Low bits of ITEMTYPE distinguish directories and files.
                kind = int(row[7], 16) & 0xffff
                if kind not in (4, 8):
                    raise ValueError("Unexpected WinDirStat entry type")
                length = None if kind == 4 else int(row[3])
            if name not in remaining or remaining.pop(name) != length:
                raise ValueError("Unexpected, repeated or mismatched entry")
    if remaining:
        raise ValueError(f"Report missing {len(remaining)} entries")
    return tuple(map(int, totals))


def run(command, work):
    start = time.perf_counter_ns()
    process = subprocess.run(
        command, cwd=work, capture_output=True, timeout=300, check=True,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    return (time.perf_counter_ns() - start) / 1e6, process


def compare(args, sample, mode, writer):
    root = (args.fixtures / SAMPLES[sample]).resolve(strict=True)
    entries = inventory(root)
    folders = sum(size is None for size in entries.values())
    expected = len(entries) - folders, folders, sum(size or 0 for size in entries.values())
    export = mode == "export"
    dg_workers = min(12, max(2, os.cpu_count() or 4)) if not mode.isdigit() else int(mode)
    wd_workers = int(mode) if mode.isdigit() else 4
    results = []
    with tempfile.TemporaryDirectory(dir=root.parent) as temp:
        work = Path(temp)
        # An adjacent UTF-16 INI isolates the run from existing user preferences.
        win = work / "WinDirStat.exe"
        binary = "WinDirStat.exe" if export else "WinDirStat-timed.exe"
        shutil.copyfile(args.windirstat / binary, win)
        settings = f"[Options]\nScanningThreads={wd_workers}\n" if mode.isdigit() else ""
        dg_report, wd_report = work / "dg.csv", work / "wd.csv"
        for pair in range(args.pairs + 1):
            win.with_suffix(".ini").write_text(settings, encoding="utf-16")
            order = ("Diskglint", "WinDirStat")
            if pair % 2 == 0:
                order = order[::-1]
            for app in order:
                if app == "WinDirStat":
                    wd_ms, wd = run([win, root, "/SaveTo", wd_report], work)
                elif export:
                    dg_ms, _ = run([args.diskglint, "--export", root, dg_report], work)
                else:
                    _, dg = run([args.measure, root, str(dg_workers), "--views"], work)

            # Validation runs after both clocks stop, including on the warm-up.
            wd_totals = read_report(wd_report, root, entries, False)
            wd_report.unlink()
            if export:
                dg_totals = read_report(dg_report, root, entries, True)
                dg_report.unlink()
            else:
                fields = dict(re.findall(r"(\w+)=([\d.]+)", dg.stdout.decode()))
                if any(int(fields[k]) for k in ("omitted", "aliases", "estimated")):
                    raise ValueError("Unexpected incomplete or shared data")
                dg_totals = tuple(int(fields[k]) for k in ("files", "folders", "logical", "disk"))
                dg_ms = float(fields["scan_ms"]) + float(fields["index_ms"])
                timer = re.search(rb"model_us=(\d+) workers=(\d+)", wd.stderr)
                if not timer or int(timer[2]) != wd_workers:
                    raise ValueError("Missing WinDirStat timer or incorrect worker count")
                wd_ms = int(timer[1]) / 1000
            if dg_totals != wd_totals or dg_totals[:3] != expected:
                raise ValueError(f"Totals differ: {dg_totals}, {wd_totals}, {expected}")
            if pair:
                results.append((dg_ms, wd_ms))
                writer.writerow([sample, mode, dg_workers, wd_workers, pair, order[0],
                                 f"{dg_ms:.3f}", f"{wd_ms:.3f}"])
    dg, wd = map(statistics.median, zip(*results))
    print(f"{sample} {mode} {dg_totals}  {dg:.2f} vs {wd:.2f} ms  {wd / dg:.2f}x",
          file=sys.stderr, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("fixtures", "windirstat", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--measure", type=Path, help="Diskglint measure.exe for scan timings")
    parser.add_argument("--diskglint", type=Path, help="Diskglint.exe for CSV export timings")
    parser.add_argument("--pairs", type=int, default=10)
    parser.add_argument("--samples", nargs="+", choices=SAMPLES, default=list(SAMPLES))
    modes = ["default", "4", "12", "export"]
    parser.add_argument("--modes", nargs="+", choices=modes, default=modes)
    args = parser.parse_args()
    if args.pairs < 2 or args.pairs % 2:
        parser.error("Use an even number of pairs to balance the order")
    if "export" in args.modes and not args.diskglint:
        parser.error("--diskglint is required for export")
    if any(mode != "export" for mode in args.modes) and not args.measure:
        parser.error("--measure is required for scan timings")
    if args.diskglint:
        args.diskglint = args.diskglint.resolve(strict=True)
    if args.measure:
        args.measure = args.measure.resolve(strict=True)
    with args.output.open("x", encoding="utf-8", newline="") as output:
        writer = csv.writer(output, lineterminator="\n")
        writer.writerow(["sample", "mode", "diskglint_workers", "windirstat_workers",
                         "pair", "first", "diskglint_ms", "windirstat_ms"])
        for mode in args.modes:
            for sample in args.samples:
                compare(args, sample, mode, writer)
                output.flush()


if __name__ == "__main__":
    main()
