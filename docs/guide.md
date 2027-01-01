# Using Diskglint

[Home](../README.md) · [Installation](#install-and-verify) · [Reading sizes](#understand-the-totals) · [Shortcuts](#keyboard-shortcuts) · [Limits](#known-limitations)

## Install and verify

Choose [Windows x64](#windows-x64) or [macOS 13 or later](#macos-13-or-later).

### Windows x64

Get the Windows x64 [installer or portable ZIP](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0)
and `SHA256SUMS.txt` from the same release. Version 1.1.0 was tested on
Windows 11 x64. The binaries are unsigned. Windows may warn about an
unknown publisher. Follow your device’s security policy.

In PowerShell, run this from the download directory. Change the filename
to the ZIP if you chose that package.

```powershell
$file = 'Diskglint-1.1.0-windows-x64-setup.exe'
$sum = (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash.ToLowerInvariant()
if ((Get-Content -LiteralPath .\SHA256SUMS.txt) -cnotcontains "$sum  $file") {
    throw 'Checksum mismatch. Do not run this download.'
}
```

A match checks your download against the release manifest. The checksum
file has no independent signature.

- **Setup** installs in `%LOCALAPPDATA%\Programs\Diskglint` and adds a
  shortcut to your Start menu. Close Diskglint before installing a newer
  version. Use **Settings → Apps → Installed apps** to uninstall.
- **Portable ZIP** contains a folder with `Diskglint.exe` and notices.
  Extract it before running. Close the app and remove the extracted folder
  to uninstall. Both editions use the same user preferences.

### macOS 13 or later

**Read before opening.** The universal app has an ad hoc signature. It has
no Developer ID signature or Apple notarization. Gatekeeper rejected this
build in our distribution check. macOS may block it from opening. Review
[Apple’s guidance on downloaded apps](https://support.apple.com/en-us/102445)
and follow your device’s security policy.

1. Get the [universal ZIP](https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip)
   and [checksum](https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip.sha256)
   from the [Mac release](https://github.com/AustinGarrod/diskglint/releases/tag/macos-v1.1.0).
   Keep the original ZIP. It includes Apple Silicon and Intel code.
2. In Terminal, change to the folder containing both downloads and run
   the following command.

   ```sh
   shasum -a 256 -c Diskglint-1.1.0-macos-universal.zip.sha256
   ```

   Expect `Diskglint-1.1.0-macos-universal.zip: OK`. If the check fails,
   stop. A match verifies the bytes against the release checksum. It
   does not establish the identity of the developer.
3. If you trust the download and your device policy permits it, extract
   the ZIP in Finder and move **Diskglint** to Applications.

The app runs under your account. To remove it, quit and move the app to
Trash. This leaves your [settings](#known-limitations) in place.

## Your first scan

Click a drive row or select **Choose folder…** for a smaller location.
You can also drop a folder on the window or pass a directory as the first
argument to the executable. The arrow next to **Scan folder** lists drives
and has a **Return to drives** command.

On macOS choose **File → Open Folder…** or press **⌘O**. The arrow beside
the folder button lists mounted volumes and **Return to volumes**.
Choose a volume to scan it directly. If macOS denies access to a folder,
review the omissions in **Scan details**. See the [Mac interface](images/macos.png).

During **Reading folders**, the bar shows completed folder visits out of
all folders discovered so far, including the root. Finding more folders
can lower the percentage. A single large folder may stay at zero while
its file count and byte total climb. Later steps, such as checking hard
links and building the map, each have their own bar and fixed item count.

Long paths keep the last folders visible. Hover to read the full path.
When several workers are reading, Diskglint shows the longest active read
and the recent rate across all workers. After two seconds without a
counter change it shows how long the counters have been quiet and how
many folder reads are still pending. A slow filesystem call can still
be in progress. Moving files during a scan
can change what the scanner sees. Rescan after the move for fresh totals.

| [Active scan](images/scanning.png) | [Waiting for folder reads](images/waiting.png) |
| --- | --- |
| ![The path ends in Take 04 and the scan shows a recent processing rate](images/scanning.png) | ![Twelve folder reads are pending with no change for 8.9 seconds](images/waiting.png) |

These two examples use simulated counts. Click either image to enlarge it.

**Cancel** or **Esc** returns to the previous snapshot. Pending operating
system calls may finish in the background. A cancelled result cannot
replace a later scan.

The bottom bar keeps the last scan time beside the totals, including minutes
and hours for longer scans. At bottom left, click **Scan details** or the
skipped count. **Scan details** shows the root path, totals, extra hard
links, estimated allocations,
exclusion patterns and a sample of any read errors. An unreadable root
produces an error and leaves any existing scan available.

## Find the space

- **Tree** shows direct children. Click the disclosure arrows to expand
  in place. **Largest files** and **Largest folders** compare items at
  every depth under the current folder. Click column headers to sort.
- **Treemap** gives more room to larger items. Folder headers provide
  context. Colors identify categories such as images, archives and video.
  The list and tooltips provide names, sizes and percentages independently
  of color. Very small items can share a tile. Use the tree for exact values.
- **Click a file tile** to open its ancestors in the list. A double-click
  zooms into a folder or the containing folder of a nested file. A
  double-click on a file directly in the current folder reveals it in the
  file manager. Scroll up on a tile to zoom in and down to go up.
  Use the breadcrumbs, Back, Forward or Up to change scope.
  The copy icon at the end of the path copies the current folder path.
  The action above the map reveals the selected item in Explorer or Finder.
- **File types** groups extensions without regard to case. Click a type
  to filter, then click again to remove it. Sorting this pane leaves the
  map in place. Choose **By type** above the map to group tiles by extension.
  This view comes up automatically if the largest item is too small to draw.
- **Search** matches part of a file or folder name, ignoring case. On
  macOS you can type **café** even if the volume stores the accent and
  the letter as separate characters. Add
  a minimum size with the funnel. Active filters produce a flat list
  and dim unrelated tiles. The map and percentages retain their full
  folder context. Selecting a tile outside the result can clear filters
  to locate the item. Changing folders starts a fresh view.
- **Resize** the two dividers by dragging. The expand button gives the
  map the whole workspace. The **…** menu hides or restores panes and
  resets the layout. Use Preferences (**Diskglint → Settings…** on macOS)
  to adjust row spacing, motion, units, appearance, scan workers and exclusions.

## Understand the totals

| Measurement | Meaning |
| --- | --- |
| Logical | Sum of file lengths for the names included in this scan. Each hard-link name counts. A sparse file may be mostly empty space. |
| On disk | File allocations reported by the filesystem. One name carries each identified hard-linked allocation. A link icon marks a shared file. |
| Share | Item size divided by the current folder’s total in the selected mode. Nested folders already include their descendants. |
| Estimated | If an allocation cannot be obtained, the file’s logical length is used. Inspect the item or Scan details for the indication. |
| Partial | At least one entry in the folder was skipped. This can be intentional, such as an exclusion or a link. |

A hard link is another name for the same file. Diskglint attributes the
allocation to the first native path in lexical order across the scan.
Zooming keeps that owner. Rescanning can change it. Links outside the scan,
shared blocks, compression, clones, snapshots, filesystem metadata and the
Recycle Bin or Trash can all affect free space. Moving an item to the bin
can leave the volume’s free space unchanged.

The volume picker reports capacity and available space from the operating
system. On macOS, **Available** can include space the system can reclaim.
The usage bar subtracts that amount from capacity. A folder scan adds up
the files it could see. Switch to **On disk** for a closer view of their
allocations. The two totals can still differ.

## Rescan and review changes

Right-click a folder and choose **Rescan this folder**. The equivalent
action on a file rereads its parent. Use **F5** on Windows or **⌘R** on
macOS to rescan the entire original location. Changes elsewhere only appear
after those folders are scanned. The completion message shows how much
the selected size measure changed. An unchanged total can still include
new, deleted or renamed files.
After a refresh, open **Scan details** for the updated path and the change
in logical size, allocation and file count across the snapshot.

The comparison uses the previous scan in this window. If exclusion rules
change, the next refresh covers the entire location and omits the comparison.
The application does not keep a historical database.

## Exclude paths

Enter one glob per line under **Excluded names and paths** in Preferences
or Mac Settings. For example,

```text
node_modules
*.tmp
Projects/cache
**/target/debug
```

Names without a slash match at every level. Paths containing a slash
start at the scan root. `*` stays within one component and `**` can
match multiple levels. Use forward slashes. Matches are case-insensitive
on Windows. On macOS, exclusions match equivalent Unicode spellings and
remain case-sensitive. Matching a folder skips its whole subtree. Save
and rescan to apply changes. If the rules exclude every item in the current
folder, the table says so. **Scan details** lists the rules used for that
scan. Leave the worker setting at **Auto** unless you need to limit disk
activity.

## Reviewing a cleanup

Press **Space** to inspect the full path. Use **Show in Explorer** or
**Show in Finder** to check the item in context. Diskglint never runs a
selected executable.

**Move to Recycle Bin** or **Move to Trash** opens a confirmation for one
item. Check the path, size and any descendant counts. After confirmation
Diskglint checks the path and filesystem identity again. For a directory
it reads the subtree again without exclusions and compares the contents.
If an item has changed, rescan and review it again.

The scan root, folders with omissions and targets without verifiable
identities are protected. Windows also refuses ambiguous shell paths,
UNC cleanup targets and selected system locations. If the native recycling
operation fails, Diskglint has no permanent-delete fallback. To restore a
trashed item on a Mac, select it in Finder’s Trash and choose **File → Put Back**.
A move within a synchronized folder can propagate to
other devices. Avoid cleanup while another process is replacing files.

### Delete permanently

Right-click one file or folder in the list or map and choose **Delete
permanently…**. On Windows, **Shift+Delete** opens the same confirmation.
Check the path and the number of items in the folder.
Confirm with **Delete permanently** only if you want to bypass the
Recycle Bin or Trash. **This cannot be undone in Diskglint.** Choose
**Cancel** or press **Esc** to leave the item in place.

The same identity and completeness checks apply. A folder is checked
before deletion starts. Diskglint then removes the reviewed entries one
at a time. If a later entry is busy or changes, the operation can stop
partway through. Diskglint reports the count removed and attempts to
refresh the parent. Earlier deletions remain in effect.

## Export a report

**… → Export folder as CSV…** or **File → Export Folder as CSV…** on a Mac
exports the current folder and all scanned
descendants, including items outside active list filters. The first row
after the header represents the current folder as `.`. Sizes are exact
byte counts. Dates are Unix seconds. Columns flag partial results,
estimates and hard links counted elsewhere. Treat a report as private
because relative paths can identify people and projects.

For unattended use, pass `--export FOLDER NEW_REPORT.csv` to the same
executable. This uses default scan settings, independent of saved
preferences. It writes a new file and refuses to replace an existing one.
On Windows, use PowerShell to wait for the GUI-subsystem process and
inspect its exit code.

```powershell
$exe = "$env:LOCALAPPDATA\Programs\Diskglint\Diskglint.exe"
$folder = "$HOME\Downloads"
$report = "$HOME\Downloads-sizes.csv"
$arguments = '--export "{0}" "{1}"' -f $folder, $report
$run = Start-Process -FilePath $exe -ArgumentList $arguments -Wait -PassThru
$run.ExitCode
```

| Code | Result |
| --- | --- |
| 0 | Report saved with no omissions |
| 1 | Scan or write failed, including an existing destination |
| 2 | Wrong arguments or missing `.csv` extension |
| 3 | Report saved with skipped items, including links |

## Keyboard shortcuts

On a Mac, **⌘** means Command and **⌥** means Option. During text editing,
copy and delete apply to the text. If **⌘?** opens the macOS Help search,
choose **Help → Diskglint Help** to see the shortcut list.

| Windows | macOS | Action |
| --- | --- | --- |
| Ctrl+O | ⌘O | Choose a folder |
| Ctrl+F | ⌘F | Search names |
| Ctrl+R or F5 | ⌘R | Rescan the original location or refresh volumes |
| Up / Down | Up / Down | Move through the visible list |
| Home / End, Page Up / Down | Home / End, Page Up / Down | Jump through the list |
| Right / Left | Right / Left | Expand, enter or collapse a branch |
| Enter | Return | Zoom to a folder or reveal a file |
| Space | Space | Inspect the selected item |
| Alt+Left / Alt+Right | ⌥← / ⌥→ or ⌘[ / ⌘] | Back / Forward |
| Alt+Up or Backspace | ⌥↑ or ⌘↑ | Go to the parent folder |
| Ctrl+C | ⌘C | Copy the selected path |
| Ctrl+E | ⌘E | Export the current folder |
| Delete | ⌘Delete (⌘⌫) | Review a move to the Recycle Bin or Trash |
| Shift+Delete | Context menu only | Review permanent deletion |
| Ctrl+, | ⌘, | Preferences or Settings |
| F1 | F1 or Help → Diskglint Help | Show keyboard shortcuts |
| Esc | Esc | Close a dialog, clear filters, restore panels or cancel a scan |

## Known limitations

- Diskglint resolves an explicitly chosen root once. It skips descendant
  symbolic links, junctions, other Windows reparse points (including some
  cloud placeholders), special files and cross-device mount points on Unix.
  Choose a mounted location directly to scan it.
- Scans are live observations. Open files can change during enumeration.
  Filesystem providers can return stale metadata or lack stable identifiers.
  Diskglint checks again before cleanup. The final system handoff is a
  separate operation and cannot exclude concurrent changes.
- The index covers the usual file data and excludes directory bookkeeping
  and separately enumerated alternate streams. It does not identify
  duplicate content or estimate reclaimable bytes.
- Detailed error samples are capped at 512. Unavailable drives can take
  time to respond. Each index needs fewer than 4 GiB of encoded names and
  supports up to 4,294,967,295 entries, subject to available memory.
  Refreshes can temporarily hold both snapshots.
- Names preserve native bytes internally. Display text and CSV may use
  replacement characters for unrepresentable names. Some controls are
  sanitized on screen. Dates use the time offset captured at
  startup, so daylight-saving boundaries can affect the displayed day.
- A compatible graphics driver is needed. Local tests cover Windows 11 x64
  and [Apple Silicon](validation.md#native-macos). Native Intel hardware and
  [screen reader acceptance](https://github.com/AustinGarrod/diskglint/issues/2)
  remain open.
- Preferences are stored in
  `%LOCALAPPDATA%\AustinGarrod\Diskglint\config\preferences.json` on
  Windows and under `~/Library/Application Support/ca.AustinGarrod.Diskglint/`
  on macOS. Close the app and rename that file to reset preferences.
  Uninstalling keeps it. Scan results are held in memory unless exported.
