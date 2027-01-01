#!/bin/bash
# Check a local ZIP after extraction. All scans and reports are disposable.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Darwin ]] || { echo 'Run this check on a Mac.' >&2; exit 1; }

arch=${1:-$(uname -m)}
case "$arch" in
    arm64|x86_64) slices=("$arch"); run_as=${2:-$arch} ;;
    universal) slices=(arm64 x86_64); run_as=${2:-$(uname -m)} ;;
    *) echo "Usage: $0 [arm64|x86_64|universal] [arm64|x86_64]" >&2; exit 2 ;;
esac
if [[ $# -gt 2 || "$run_as" != arm64 && "$run_as" != x86_64 ]] ||
   [[ "$arch" != universal && "$run_as" != "$arch" ]]; then
    echo 'Choose a supported architecture present in the ZIP.' >&2
    exit 2
fi

version=$(awk -F'"' '/^version = "/ {print $2; exit}' Cargo.toml)
zip="Diskglint-$version-macos-$arch-local.zip"
(cd dist/macos && shasum -a 256 -c "$zip.sha256")
work=$(mktemp -d "${TMPDIR:-/tmp}/diskglint-verify.XXXXXXXX")
trap 'if [[ "$work" == "${TMPDIR:-/tmp}"/diskglint-verify.* ]]; then rm -rf -- "$work"; fi' EXIT
cat > "$work/expected" <<'FILES'
Diskglint.app/
Diskglint.app/Contents/
Diskglint.app/Contents/Info.plist
Diskglint.app/Contents/MacOS/
Diskglint.app/Contents/MacOS/Diskglint
Diskglint.app/Contents/Resources/
Diskglint.app/Contents/Resources/LICENSE.txt
Diskglint.app/Contents/Resources/Rust-Notices.html
Diskglint.app/Contents/Resources/THIRD-PARTY.txt
Diskglint.app/Contents/Resources/diskglint.icns
Diskglint.app/Contents/_CodeSignature/
Diskglint.app/Contents/_CodeSignature/CodeResources
FILES
unzip -Z1 "dist/macos/$zip" | LC_ALL=C sort | diff -u "$work/expected" -
ditto -x -k "dist/macos/$zip" "$work"
app="$work/Diskglint.app"
exe="$app/Contents/MacOS/Diskglint"
resources="$app/Contents/Resources"
plist="$app/Contents/Info.plist"
plutil -lint "$plist"
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist | cmp - "$plist"
codesign --verify --all-architectures --strict --verbose=2 "$app"
codesign -dv "$app" 2>&1 | grep -Fx 'Signature=adhoc'
test "$(lipo -archs "$exe" | wc -w)" -eq "${#slices[@]}"
for slice in "${slices[@]}"; do
    lipo "$exe" -verify_arch "$slice"
    xcrun vtool -arch "$slice" -show-build "$exe" | grep -E 'minos 13\.0$'
    otool -arch "$slice" -L "$exe" | awk '
        NR > 1 && $1 !~ /^\/(System\/Library|usr\/lib)\// {
            print "Unexpected library:", $1
            exit 1
        }
        END {if (NR < 2) exit 1}
    '
done
cmp assets/diskglint.icns "$resources/diskglint.icns"
cmp LICENSE "$resources/LICENSE.txt"
cmp packaging/THIRD-PARTY.txt "$resources/THIRD-PARTY.txt"
cmp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$resources/Rust-Notices.html"
iconutil -c iconset -o "$work/Check.iconset" "$resources/diskglint.icns"
test -s "$work/Check.iconset/icon_48x48.png"
for px in 16 32 128 256 512; do
    test -s "$work/Check.iconset/icon_${px}x${px}.png"
    test -s "$work/Check.iconset/icon_${px}x${px}@2x.png"
done

sample="$work/Studio"
mkdir -p "$sample/Films" "$sample/Photos"
dd if=/dev/zero of="$sample/Films/North Shore.mp4" bs=1048576 count=8 2>/dev/null
dd if=/dev/zero of="$sample/Photos/Coast.jpg" bs=1048576 count=2 2>/dev/null
ln "$sample/Films/North Shore.mp4" "$sample/Films/Second name.mp4"
printf 'keep\n' > "$sample/sibling.txt"
printf 'restore\n' > "$sample/restore.txt"
blocks=$(stat -f '%b' "$sample/Films/North Shore.mp4" "$sample/Photos/Coast.jpg" "$sample/"*.txt |
    awk '{total += $1} END {print total}')
report() {
    /usr/bin/arch "-$run_as" "$exe" --export "$sample" "$work/$1"
}
# These fixed names contain no commas, quotes or line breaks.
check_totals() {
    awk -F, -v blocks="$blocks" -v partial="$2" '
        $1 == "." && $2 == "Folder" && $3 == 18874381 && $4 == blocks * 512 &&
            $5 == 5 && $6 == 2 && $8 == partial && $9 == "false" {root++}
        $1 == "Films/Second name.mp4" && $3 == 8388608 && $4 == 0 && $10 == "true" {alias++}
        END {exit !(NR == 9 && root == 1 && alias == 1)}
    ' "$work/$1"
}

report scan.csv
check_totals scan.csv false
ln -s ../Photos "$sample/Films/Shortcut"
status=0
report partial.csv || status=$?
test "$status" = 3
check_totals partial.csv true
cp "$work/scan.csv" "$work/original.csv"
status=0
report scan.csv 2>"$work/refusal.log" || status=$?
test "$status" = 1
cmp "$work/original.csv" "$work/scan.csv"
echo "Verified $zip and disposable exports under $run_as."
