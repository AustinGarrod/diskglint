# Development

[Architecture](architecture.md) · [Validation record](validation.md) · [Release procedure](releasing.md)

## Toolchain

Install [Rust with rustup](https://rustup.rs/), Git and native build tools.
The workspace declares Rust 1.95. The first Windows release used Rust 1.101.0
with the committed lockfile. Release preparation and testing run locally.

- Windows x64 uses the MSVC toolchain. Install Visual Studio 2022 Build Tools
  with **Desktop development with C++** and a Windows SDK. Resource compilation
  needs the SDK. Use PowerShell 7.2 or newer for the scripts.
- On macOS use Xcode Command Line Tools and the matching native Rust target.
  The local bundle targets macOS 13 or newer. See the [M1 Pro results](validation.md#native-macos)
  and the [Mac checklist](macos-handoff.md) for packaging, tests on disposable
  data and checks that still require hardware.
- Node and npm are only needed to regenerate artwork. NSIS is only needed to
  package the Windows installer.

```sh
rustup component add rustfmt clippy
cargo fetch --locked
cargo run --locked -p diskglint
cargo run -p diskglint --release --locked -- path/to/folder
```

Run `cargo test --locked -p diskglint-engine` to work on the scanner alone.
The [engine examples](../crates/engine/examples) build independently of the GUI.

## Local checks

Run `./scripts/Test-Local.ps1` in PowerShell or run the commands below.
The script also treats Rust documentation warnings as errors. There are
no hosted checks. Include local results in a pull request.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
```

For type checking without a Mac,

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo check --workspace --locked --all-targets --target aarch64-apple-darwin
cargo check --workspace --locked --all-targets --target x86_64-apple-darwin
```

The PowerShell equivalent after adding the targets is
`./scripts/Test-Local.ps1 -MacTargets`. It runs the full suite first.
A cross-target check does not link Apple frameworks or launch an app.

Windows tests use temporary folders on NTFS, `fsutil`, `icacls` and
PowerShell for sparse, permission and junction scenarios. The tests exercise
only disposable fixtures. Desktop interaction tests use egui_kittest and
the application’s real worker and event paths. They do not read or write the
regular preferences file.

On macOS use a local APFS temporary directory for the routine tests.
They exercise sparse files, resource forks, hard links, many batches of
Unicode names and a permission denial. One test sets the Locked flag with
`chflags` on a temporary file and clears it when the test ends. Desktop
tests use the real worker and event paths without changing desktop settings.

### Opt-in exercises

- **Mac volume** — Set `DISKGLINT_TEST_VOLUME` to a writable disposable mount
  point and run the command below. It creates a fresh temporary folder,
  compares sizes to filesystem metadata, checks that new content blocks
  permanent removal, then rescans and removes the reviewed test subtree.
  An untouched sibling must survive. It works on volumes without hard links.

  ```sh
  DISKGLINT_TEST_VOLUME="/Volumes/Diskglint Test" cargo test --locked \
    -p diskglint-engine --test removal verify_disposable_volume -- --ignored
  ```

- **Real shell move on Windows** — Running
  `cargo test -p diskglint --locked --bin diskglint recycle_disposable_folder -- --ignored`
  creates a new folder inside a temporary directory, puts that one folder
  in the Recycle Bin, checks the count and verifies a sibling is unchanged.
  The disposable item remains in the bin. The test never empties it.
- **Screenshots** — On Windows run `./scripts/Render-Desktop.ps1` on an NTFS
  volume. This generates a new `.local/Studio` directory if absent, using
  sparse lengths for the large example media, and renders WGPU frames in
  `.local/screenshots`. It requires a local graphics adapter. Keep the fixture
  on a local drive outside sync folders. Copying sparse files can expand them.
  The drive chooser uses synthetic capacities and labels. Review the frames.
  `-PublishScreenshots` copies four images into `docs/images` locally.
  Check the paths and titles before committing.
- **Mac rendering** — With `work` and `sample` set as in the
  [small APFS example](macos-handoff.md#reproduce-a-scan), run
  the following from the repository root. The desktop test checks
  1× and 2× dimensions and writes the offscreen content of each window.
  The progress examples use synthetic counters. Leave `DISKGLINT_DETAILS`
  unset for this sample. The extra interaction captures depend on the
  full Studio dataset, including its file types and counts.

  ```sh
  DISKGLINT_SAMPLE="$sample" DISKGLINT_IMAGES="$work/images" \
    cargo test --locked -p diskglint --bin diskglint render_ -- --ignored
  ```
- **Large scan** — The [benchmark instructions](validation.md#repeat-the-benchmark)
  reproduce the disk fixture and ignored interaction stress test.
- **Live progress** — Run `cargo run --locked --release -p diskglint-engine --example trace_scan -- <folder>`
  to sample aggregate counts and pass timings without printing names.
  An optional final integer sets the worker count. Samples can miss short
  passes. Compare `peak_unchanged_ms` with `peak_poll_interval_ms` so
  delays in sampling or output are visible. The gap between observed changes
  includes the polling interval. Repeat under similar cache conditions.
  With `DISKGLINT_IMAGES` set to a local output directory, run
  `cargo test -p diskglint --bin diskglint render_progress -- --ignored`
  to inspect synthetic active and waiting states at minimum window size.

## Where changes belong

| Area | Files |
| --- | --- |
| Directory enumeration, volume adapters | `crates/engine/src/platform/` |
| Identity, allocation, omissions, rescans | `crates/engine/src/model.rs`, `scan.rs` |
| Progress and verified removal | `crates/engine/src/progress.rs`, `removal.rs` |
| Derived views and export format | `crates/engine/src/analysis.rs`, `report.rs` |
| Background operations and shell handoff | `src/work.rs`, `src/native.rs`, `src/report.rs` |
| AppKit sheets and menus | `src/work/panels.rs`, `src/app/macos.rs` |
| Interaction state, panes and dialogs | `src/app/` |
| Colors, fonts, focus and settings | `src/theme.rs`, `src/preferences.rs` |
| Native resources and packaging | `assets/`, `build.rs`, `packaging/`, `scripts/` |

### Artwork

Edit [the vector mark](../assets/diskglint.svg) and the installer sidebar
in [generate.mjs](../tools/artwork/generate.mjs). From `tools/artwork`, run
`npm ci --ignore-scripts` and `npm run generate`. Commit the regenerated PNG,
ICO, ICNS and BMP alongside their sources. The normal Rust build reads the
checked-in assets.

### Dependencies

Use the smallest feature set appropriate for both desktops. Review
`cargo tree --locked --target x86_64-pc-windows-msvc` and the corresponding
Apple targets. Run `cargo audit` locally with
[cargo-audit](https://github.com/rustsec/rustsec/tree/main/cargo-audit)
installed. Check target reachability for findings in the shared lockfile.
Regenerate [notices](../THIRD_PARTY.md) after lockfile or bundled asset changes.
