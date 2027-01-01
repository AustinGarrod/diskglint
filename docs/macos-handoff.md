# Native macOS verification

Start from the latest `main` in [AustinGarrod/diskglint](https://github.com/AustinGarrod/diskglint).
The Windows release is [1.1.0](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0).
It includes scan progress, the revised desktop UI and permanent deletion.
The first [native results](validation.md#native-macos) cover an M1 Pro and
translated x86_64 code. Use [issue #1](https://github.com/AustinGarrod/diskglint/issues/1)
to track the remaining hardware checks.
The [accessibility checks](https://github.com/AustinGarrod/diskglint/issues/2)
are separate. Record the hardware, operating system and commit for each run.

## Build on the Mac

Check the remote and working tree before pulling. Preserve any local changes.
For an unmodified clone on `main`, run `git pull --ff-only origin main`.
Run these commands at the repository root on macOS 13 or later. See
[development setup](development.md) for prerequisites. All checks and builds
run locally. Keep GitHub Actions and hosted CI disabled.

```sh
git remote -v
git status -sb
git rev-parse HEAD
sw_vers
uname -m
xcode-select -p
rustc -Vv
rustup component add rustfmt clippy
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
./scripts/package-macos.sh
./scripts/verify-macos.sh
```

Start with the host architecture. Note whether the shell runs through Rosetta.
For a universal build, add both Rust targets and run the packager again.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/package-macos.sh universal
./scripts/verify-macos.sh universal
```

With Rosetta installed, run `cargo test --workspace --locked --target x86_64-apple-darwin`
and `./scripts/verify-macos.sh universal x86_64` on Apple Silicon. Repeat
the host checks on an Intel Mac for a native Intel result.

## Verify the archive someone would open

The [verifier](../scripts/verify-macos.sh) checks an extracted copy and
removes its own temporary files. For live testing, keep a separate copy
open in Finder.
These commands select the native ZIP. For the second pass, set `arch=universal`
and repeat with a new temporary directory.

```sh
arch=$(uname -m)
version=$(awk -F'"' '/^version = "/ {print $2; exit}' Cargo.toml)
zip="Diskglint-$version-macos-$arch-local.zip"
(cd dist/macos && shasum -a 256 -c "$zip.sha256")
work=$(mktemp -d "${TMPDIR:-/tmp}/diskglint.XXXXXXXX")
ditto -x -k "dist/macos/$zip" "$work"
app="$work/Diskglint.app"
exe="$app/Contents/MacOS/Diskglint"
plutil -lint "$app/Contents/Info.plist"
codesign --verify --all-architectures --strict --verbose=2 "$app"
codesign -dv --verbose=4 "$app"
lipo -archs "$exe"
```

Check the icon, version, resources and third-party notices. For a universal
binary, use `lipo "$exe" -verify_arch arm64` and
`lipo "$exe" -verify_arch x86_64` separately. Some toolchains interpret a
second architecture as a second input file.
The script signs ad hoc. Verify the ZIP locally before following the
[Mac release procedure](releasing.md#publish-a-mac-build). Developer ID
signing and Apple notarization remain separate steps.

## Reproduce a scan

With the same `work` and `exe` variables, create a small folder with spaces,
a hard link and a sibling for the Trash test. Use an APFS location outside
any synced folder. Stop if any setup command fails.

```sh
sample="$work/Studio"
mkdir -p "$sample/Films" "$sample/Photos"
dd if=/dev/zero of="$sample/Films/North Shore.mp4" bs=1048576 count=8
dd if=/dev/zero of="$sample/Photos/Coast.jpg" bs=1048576 count=2
ln "$sample/Films/North Shore.mp4" "$sample/Films/Second name.mp4"
printf 'keep\n' > "$sample/sibling.txt"
printf 'restore\n' > "$sample/restore.txt"
shasum -a 256 "$sample/sibling.txt" "$sample/restore.txt" > "$work/before.sha256"
"$exe" --export "$sample" "$work/before.csv"
ln -s ../Photos "$sample/Films/Shortcut"
result=0
"$exe" --export "$sample" "$work/with-link.csv" || result=$?
test "$result" = 3
open -R "$app"
```

Before Finder adds metadata the first scan has five file names, two folders
and 18,874,381 logical bytes. The two movie names share one allocation.
Check the inode, size and allocated blocks with `stat -f '%i %z %b %N'` on
those files. The second report should exit with status 3 for the skipped
symbolic link. Check the omission and total. Compare the results with the
[accounting rules](guide.md#understand-the-totals).

## Exercise the desktop

Prepare separate test copies for **Delete permanently…**. Run this once
in the fresh workspace from the previous section, before opening the sample.

```sh
backup="$work/BackupForTest"
mkdir "$backup" "$work/Reports"
mkdir -p "$backup/Discard folder/Nested"
printf 'disposable file\n' > "$backup/Discard file.txt"
printf 'original test child\n' > "$backup/Discard folder/Nested/Old.txt"
printf 'new child for review\n' > "$backup/Addition.txt"
cp "$backup/Discard file.txt" "$sample/"
cp -R "$backup/Discard folder" "$sample/"
cmp "$backup/Discard file.txt" "$sample/Discard file.txt"
diff -r "$backup/Discard folder" "$sample/Discard folder"
```

- Launch the extracted app from Finder. Check the [icon](../assets/diskglint.png)
  in the Dock, volume names, available space and the folder picker. macOS
  can include reclaimable space in the available capacity. Drop a folder
  from Finder and check its name in the window title and its file count.
  Scan only disposable data.
  Check light, dark and system appearance, Retina scaling, minimum window size,
  resizing and keyboard focus. Check VoiceOver when available.
- Compare the tree, largest files and folders, type list and both map modes.
  Check the progress bar against known folder counts, the changing end of
  long paths, elapsed time beside the totals and cancellation on a larger
  disposable folder. The Windows worker limit is separate from the Mac limit.
  Select a tile, reveal it in Finder and compare the copied folder path.
  Verify search, filters, zoom, navigation, rescan, cancel, exclusions and CSV
  export. Check Command+O, Command+F, Command+R, Command+C, Command+E,
  Command+comma, Option+arrows and Escape.
- Return to the sample root and rescan after Finder has created any metadata.
  In the Save sheet, try ⌘A, ⌘C and ⌘V with a disposable filename.
  Cancel and check that the scan stays available. Reopen the sheet
  and export to the empty `$work/Reports` folder,
  then run `"$exe" --export "$sample" "$work/Reports/command.csv"`.
  Expect exit 3 for the skipped link. Compare both reports, including
  the root row and the shared allocation flag for the two movie names.
- Cancel a Trash confirmation first. Then move **only the new restore.txt**
  to Trash, restore it in Finder and run
  `shasum -a 256 -c "$work/before.sha256"`. Never empty Trash. Verify that
  a failed move leaves the source intact on a suitable test volume.
- Test **Delete permanently…** only on the copies named `Discard folder`
  and `Discard file.txt` under the sample. Cancel first and check that each
  item remains. Reopen the folder review. While it shows one file, run
  `cp "$backup/Addition.txt" "$sample/Discard folder/"`. Confirm and verify
  Diskglint refuses deletion and both files are intact. Rescan, review
  the two files and one subfolder, then confirm. Test the single file
  separately. Check each parent refresh and recheck the untouched sibling.
  Command+Backspace must still open the Trash confirmation.
- Test permission denials, external volumes and mount boundaries where
  available. The [disposable volume test](development.md#opt-in-exercises)
  also works on writable disk images. Mount one inside a fresh test
  parent and check that the parent scan skips the mount. Run a second
  scan of a disposable folder on the volume itself. Eject the image before
  removing its mount directory. Record whether the volume was virtual or
  a physical device. Avoid granting broad disk access just to clear a warning.
  Report anything unavailable, including untested hardware, as outstanding.
- Close test windows and processes. Preserve existing files, user preferences
  and unrelated Trash contents. Keep private paths, host details and local
  packages out of Git.

Fix reproducible defects, add regression tests and rerun the affected checks.
Update [validation](validation.md), [release instructions](releasing.md)
and the [README](../README.md) to describe exactly what ran. Distinguish a
cross-target check, a linked slice, a translated process and a native run.
A universal ZIP alone cannot establish testing on both kinds of hardware.
