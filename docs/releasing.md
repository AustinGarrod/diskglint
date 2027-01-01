# Local release procedure

Release builds come from a reviewed commit and the checked-in lockfile.
All compilation, validation and packaging happen on local machines.
GitHub hosts the repository, issues and downloads. Keep Actions disabled.

## Prepare the source

1. Review outstanding changes and confirm the Git remote. Pick a semantic
   version and update the workspace version, lockfile, Windows assembly
   version, changelog, README asset links and release notes. Keep three
   numeric version components for the native packagers.
2. Follow [development setup](development.md). Regenerate the
   [third-party inventory](../THIRD_PARTY.md) when the lockfile changes.
3. Run `./scripts/Test-Local.ps1 -MacTargets` and review a local
   `cargo audit`. On Windows check the focused shell test with disposable
   data, a representative large scan and a visual pass in both themes.
   Review the [validation notes](validation.md) and update them for the
   candidate. Avoid personal filenames and paths in published material.
4. Check `git diff --check`, the staged file list, the working tree and
   the intended commit. Never include `.local`, `dist` or `target` in Git.

## Windows x64

Use an x64 Windows host with MSVC, the Windows SDK, rustup, PowerShell 7.2+
and [NSIS 3](https://nsis.sourceforge.io/Download). The first release used
NSIS 3.13. With `makensis.exe` on PATH,

```powershell
./scripts/Package-Windows.ps1
./scripts/Test-WindowsRelease.ps1
```

You can pass `-MakeNsis 'C:\path\to\Bin\makensis.exe'` for an extracted
NSIS distribution. The packaging script checks version resources and the
notices fingerprint, builds the locked MSVC release with static CRT and
remapped build paths, stages the notices, and produces the following in
`dist/windows-x64` for 1.1.0.

- `Diskglint-1.1.0-windows-x64-setup.exe`
- `Diskglint-1.1.0-windows-x64-portable.zip`
- `SHA256SUMS.txt`

Use a test account without an existing Diskglint installation to exercise
the real installer. Run only with a trusted artifact. The switch installs,
reinstalls and uninstalls for the current user. It stops if an installation,
associated shortcut or registration already exists.

```powershell
./scripts/Test-WindowsRelease.ps1 -Install
```

Check a normal launch and the icon and metadata on the actual binary.
Inspect the import table with the MSVC `dumpbin /dependents` tool.
The Windows builds are unsigned. If signing is added, sign before archiving
and generate checksums from the final downloadable bytes.

## Publish and verify

Windows 1.1.0 uses `v1.1.0`. The [Mac release](#publish-a-mac-build)
uses a separate tag for the later Mac changes. Keep both tags intact.

The following example assumes a clean, pushed `main` with GitHub CLI
authenticated as a maintainer. Verify the repository, branch, version and
paths before running it. Each version has a fresh tag. Do not retarget a
published release.

```powershell
$repo = 'AustinGarrod/diskglint'
$version = '1.1.0'
$tag = "v$version"
$dir = 'dist/windows-x64'
$base = "Diskglint-$version-windows-x64"
gh repo view $repo --json nameWithOwner,visibility,defaultBranchRef
git status --short --branch
git tag -a $tag -m "Diskglint $version"
git push origin "refs/tags/$tag"
gh release create $tag "$dir/$base-setup.exe" "$dir/$base-portable.zip" "$dir/SHA256SUMS.txt" --repo $repo --verify-tag --title "Diskglint $version" --notes-file "docs/releases/$tag.md" --latest
gh release view $tag --repo $repo --json url,isDraft,isPrerelease,assets
```

Download into a **new** directory and compare the manifest with the
locally prepared manifest before running the public artifacts.

```powershell
$fresh = Join-Path $env:TEMP ("Diskglint-download-" + [guid]::NewGuid())
gh release download $tag --repo $repo --dir $fresh
if ($LASTEXITCODE) { throw 'Release download failed.' }
if ((Get-FileHash "$fresh/SHA256SUMS.txt").Hash -ne (Get-FileHash "$dir/SHA256SUMS.txt").Hash) {
    throw 'The release manifest differs.'
}
./scripts/Test-WindowsRelease.ps1 -Directory $fresh -Install
```

Check the anonymous download links, open the published executable, verify
it starts without any developer directories on PATH and close it promptly.
Read back the public release, tag commit and repository settings. Record
the outcome. If a defect needs a new binary, increment the version and
repeat the process.

## macOS development builds

The [native Mac checklist](macos-handoff.md) includes archive verification,
a disposable APFS sample and desktop checks for a fresh clone.

The local script supports a host build, a selected architecture or a
universal archive. It targets macOS 13 and requires Apple’s command line
tools. The following commands must run on a Mac.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --locked --workspace
./scripts/package-macos.sh
./scripts/verify-macos.sh
./scripts/package-macos.sh universal
./scripts/verify-macos.sh universal
```

The optional single-architecture arguments are `arm64` and `x86_64`.
The script assembles `Diskglint.app`, validates its plist, includes native
icons and notices, applies an ad-hoc signature for local development,
verifies it and creates a ZIP plus checksum under `dist/macos`.

The verifier extracts the ZIP to a fresh temporary location, checks the
checksum, bundle, deployment target, architecture slices, icon sizes and
notices, then runs complete and partial exports. It also verifies that the
CLI refuses to replace a report. Use a local APFS temporary directory.
Single-architecture checks run the one slice in the archive. For a universal
ZIP the verifier defaults to the shell architecture. On Apple Silicon
with Rosetta installed, `./scripts/verify-macos.sh universal x86_64`
exercises the translated CLI. Run the [desktop checks](macos-handoff.md#exercise-the-desktop)
from a separate extraction.

The [local verification record](validation.md#native-macos) covers the
M1 Pro run. Native Intel, physical removable storage, privacy prompts and
VoiceOver remain separate checks.

## Publish a Mac build

The first Mac release uses `macos-v1.1.0`. The Windows tag predates the
Mac changes. Keep GitHub’s **Latest** link on Windows for this release.
For subsequent builds, choose a new version and tag.

Run the universal checks above and the [desktop checklist](macos-handoff.md).
Assess the extracted app with `syspolicy_check distribution Diskglint.app`
on a Mac with that tool installed. Record the result separately from
`codesign --verify`. The first Mac download is ad hoc signed. It lacks
Developer ID signing and Apple notarization and failed the Gatekeeper
assessment. Disclose these limits alongside the download.

Copy the verified ZIP without repacking it. Generate a checksum that
names the public file. For example, from the repository root,

```sh
version=1.1.0
tag="macos-v$version"
dir="dist/macos/$tag"
base="Diskglint-$version-macos-universal"
zip="$base.zip"
mkdir "$dir" &&
  cp "dist/macos/$base-local.zip" "$dir/$zip" &&
  (cd "$dir" && shasum -a 256 "$zip" > "$zip.sha256" && shasum -a 256 -c "$zip.sha256")
```

Check that the reviewed source, release notes and links are committed.
Use a fresh annotated tag at that commit and publish from a draft.
Stop if the tag, release or staging directory already exists. Compare
the draft downloads byte for byte with the staged files before publishing.

```sh
repo=AustinGarrod/diskglint
git tag -a "$tag" -m "Diskglint $version for macOS"
git push origin "refs/tags/$tag"
gh release create "$tag" "$dir/$zip" "$dir/$zip.sha256" --repo "$repo" \
  --verify-tag --draft --latest=false --title "Diskglint $version for macOS" \
  --notes-file "docs/releases/$tag.md"
fresh=$(mktemp -d)
gh release download "$tag" --repo "$repo" --dir "$fresh" &&
  cmp "$dir/$zip" "$fresh/$zip" &&
  cmp "$dir/$zip.sha256" "$fresh/$zip.sha256" &&
  (cd "$fresh" && shasum -a 256 -c "$zip.sha256")
```

After verification, publish with
`gh release edit "$tag" --repo "$repo" --draft=false --latest=false`.
Download both files anonymously and compare them again. Check the tag,
its source archives, the Windows download links and the repository’s
Latest release. Keep all build products outside Git.
