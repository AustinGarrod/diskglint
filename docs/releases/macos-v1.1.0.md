Diskglint’s first Mac release maps the space used by files and folders.
Drop a folder from Finder or press **⌘O** to start. The universal app
includes Apple Silicon and Intel code and targets **macOS 13 or later**.

> [!IMPORTANT]
> This build is signed ad hoc. It has no Developer ID signature or Apple
> notarization. **Gatekeeper rejected it during our distribution check.**
> macOS may block the app from opening. Review [Apple’s guidance on downloaded apps](https://support.apple.com/en-us/102445)
> and follow your device’s security policy.

### Download and verify

**[Download Diskglint for Mac](https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip)**
· [SHA-256 checksum](https://github.com/AustinGarrod/diskglint/releases/download/macos-v1.1.0/Diskglint-1.1.0-macos-universal.zip.sha256)
· [Installation guide](https://github.com/AustinGarrod/diskglint/blob/macos-v1.1.0/docs/guide.md#macos-13-or-later)

Keep both files together. In Terminal, run this in the download directory.

```sh
shasum -a 256 -c Diskglint-1.1.0-macos-universal.zip.sha256
```

Expect `Diskglint-1.1.0-macos-universal.zip: OK`. Stop if verification fails.
The checksum verifies the downloaded bytes. It does not authenticate the
developer. If you trust the download and your device policy permits it,
extract the ZIP and move Diskglint to Applications.

### On the Mac

- Use **⌘F** to search, **⌘R** to rescan and **⌘E** to export a CSV report.
- Pick a tile or row and choose **Show in Finder** to locate the item.
- Compare logical size and disk allocation. APFS scans account for shared
  hard links and skip nested mount points.
- Press **⌘⌫** to review a move to Trash. **Delete permanently…** has a
  separate confirmation and can’t be undone. A failed move to Trash
  never triggers permanent deletion.

Tested on an M1 Pro running macOS 27.3.1, including the Intel build
under Rosetta. Native Intel hardware and macOS 13 remain untested.
[See the Mac interface](https://github.com/AustinGarrod/diskglint/blob/macos-v1.1.0/docs/images/macos.png)
and [validation results](https://github.com/AustinGarrod/diskglint/blob/main/docs/validation.md#native-macos).

Looking for Windows? [Download Diskglint 1.1.0 for Windows x64](https://github.com/AustinGarrod/diskglint/releases/tag/v1.1.0).
