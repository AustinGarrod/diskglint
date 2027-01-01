#!/bin/bash
# Build locally with an ad hoc signature. This script never uploads a package.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Darwin ]]; then
    echo "Build on macOS with Xcode Command Line Tools and rustup." >&2
    exit 1
fi

case "${1:-$(uname -m)}" in
    arm64|aarch64) arch=arm64; targets=(aarch64-apple-darwin) ;;
    x86_64) arch=x86_64; targets=(x86_64-apple-darwin) ;;
    universal) arch=universal; targets=(aarch64-apple-darwin x86_64-apple-darwin) ;;
    *) echo "Usage: $0 [arm64|x86_64|universal]" >&2; exit 2 ;;
esac

version=$(awk -F'"' '/^version = "/ {print $2; exit}' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Check the workspace version.' >&2; exit 1; }
lock=$(shasum -a 256 Cargo.lock | awk '{print $1}')
grep -Fq "Cargo.lock SHA-256 $lock" packaging/THIRD-PARTY.txt || {
    echo "Dependency notices need refreshing." >&2
    exit 1
}
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=/diskglint"$'\x1f'"--remap-path-prefix=$HOME=/developer"
mkdir -p target dist/macos
stage=$(mktemp -d "$PWD/target/diskglint-mac.XXXXXXXX")
trap 'if [[ "$stage" == "$PWD"/target/diskglint-mac.* ]]; then rm -rf -- "$stage"; fi' EXIT
app="$stage/Diskglint.app"
resources="$app/Contents/Resources"
executable="$app/Contents/MacOS/Diskglint"
mkdir -p "$resources" "$app/Contents/MacOS"
binaries=()
for target in "${targets[@]}"; do
    cargo build --release --locked -p diskglint --target "$target"
    binaries+=("$CARGO_TARGET_DIR/$target/release/diskglint")
done
if [[ "$arch" == universal ]]; then
    lipo -create "${binaries[@]}" -output "$executable"
    # Some versions of lipo treat a second architecture as another input file.
    lipo "$executable" -verify_arch arm64
    lipo "$executable" -verify_arch x86_64
else
    cp "${binaries[0]}" "$executable"
    lipo "$executable" -verify_arch "$arch"
fi
chmod 755 "$executable"
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
cp assets/diskglint.icns packaging/THIRD-PARTY.txt "$resources/"
cp LICENSE "$resources/LICENSE.txt"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$resources/Rust-Notices.html"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --all-architectures --strict --verbose=2 "$app"
archive="Diskglint-$version-macos-$arch-local.zip"
# The bundle has no resource forks. Omit AppleDouble metadata from the ZIP.
ditto -c -k --norsrc --keepParent "$app" "$stage/$archive"
cp "$stage/$archive" dist/macos/
(cd dist/macos && shasum -a 256 "$archive" > "$archive.sha256")
echo "Local ad-hoc build at dist/macos/$archive"
