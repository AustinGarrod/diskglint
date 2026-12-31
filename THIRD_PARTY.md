# Acknowledgements

Diskglint’s source and original tile mark are covered by the [MIT license](LICENSE).
The projects below retain their own licenses.

## Runtime and build dependencies

[Cargo.lock](Cargo.lock) pins the Rust packages. [THIRD-PARTY.txt](packaging/THIRD-PARTY.txt)
lists the Windows and macOS package versions, source links, license texts
and supplementary notices. Both Windows packages include this file and
`Rust-Notices.html` from the Rust toolchain. The Mac bundle script copies
them into Resources.

- [egui and eframe](https://github.com/emilk/egui) provide the desktop UI
  and test harness. [wgpu](https://github.com/gfx-rs/wgpu) draws the
  interface. [AccessKit](https://github.com/AccessKit/accesskit) provides
  the accessibility bridge.
- [Rayon](https://github.com/rayon-rs/rayon) schedules work.
  [hashbrown](https://github.com/rust-lang/hashbrown) stores file identity
  lookups. [globset](https://github.com/BurntSushi/ripgrep/tree/master/crates/globset)
  compiles exclusion rules. On macOS,
  [unicode-normalization](https://github.com/unicode-rs/unicode-normalization)
  matches equivalent Unicode spellings.
- [windows-rs](https://github.com/microsoft/windows-rs),
  [objc2](https://github.com/madsmtm/objc2),
  [sysinfo](https://github.com/GuillaumeGomez/sysinfo) and
  [rfd](https://github.com/PolyMeilex/rfd) support native integration.
- [Serde](https://serde.rs/), [csv](https://github.com/BurntSushi/rust-csv),
  [directories](https://github.com/soc/directories-rs),
  [time](https://github.com/time-rs/time) and
  [tempfile](https://github.com/Stebalien/tempfile) support preferences,
  dates and reports.
- The unmodified source for [option-ext 0.2.0](https://crates.io/crates/option-ext/0.2.0)
  is available under the Mozilla Public License 2.0.

## Type and artwork

- [Inter 4.1](https://github.com/rsms/inter/releases/tag/v4.1), Regular and
  SemiBold, is bundled under the [SIL Open Font License 1.1](assets/fonts/Inter-LICENSE.txt).
- [Phosphor](https://phosphoricons.com/) supplies interface icons through
  egui-phosphor under the [MIT license](assets/licenses/Phosphor-MIT.txt).
- [Additional notices](assets/licenses) cover epaint’s fallback typefaces.
- Diskglint’s [original SVG](assets/diskglint.svg) is rendered with
  [resvg-js](https://github.com/thx/resvg-js) by the local artwork script.
- [NSIS](https://nsis.sourceforge.io/) builds the Windows installer with
  zlib compression. The [relevant NSIS notices](packaging/supplement/NSIS-zlib.txt)
  are included in the packages.

[Design research](docs/design.md) credits the disk analyzers that informed
the interaction model.

## Updating the inventory

From the workspace root, with stable Rust and PowerShell 7,

```powershell
cargo install cargo-about --version 0.9.3 --locked --features cli
cargo fetch --locked
./scripts/Update-Notices.ps1
git diff -- packaging/THIRD-PARTY.txt
```

The [configuration](about.toml) includes build dependencies and excludes
development-only dependencies and unpublished workspace members. The
script adds notices for fonts, icons and libraries whose packaged
license inventory can be incomplete. Review those in
[packaging/supplement](packaging/supplement) against the upstream revisions
when upgrading. Packaging checks the recorded lockfile fingerprint.
