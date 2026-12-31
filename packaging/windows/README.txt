DISKGLINT
Explore disk usage on Windows
https://github.com/AustinGarrod/diskglint

Start Diskglint.exe. Choose a drive, browse to a folder or drop one onto
the window. Diskglint reads metadata under your current account. Scans
stay in memory. No sign-in, admin rights or Rust installation is needed.

Click a tile to find it in the tree. Double-click a folder to zoom. Select
a file type to filter. Esc clears filters. Press F1 for shortcuts and
Ctrl+, for preferences. Scan time appears beside the totals. Click Scan
details or the skipped count for more information.

Logical size counts every file name. On disk attributes reported allocations
to one name per file identity. This is not a prediction of free space after
cleanup. Links, reparse points and unreadable data can leave gaps.

Right-click and choose Show in Explorer to review a file. Diskglint always
asks for confirmation before a move to the Recycle Bin. The separate
Delete permanently command (Shift+Delete) skips the bin and cannot be
undone. Review the full path before confirming. A failed move never
triggers permanent deletion.

The installer adds a Start menu shortcut for your account. Remove it from
Installed apps. If you used the ZIP, simply close the application and remove
the extracted folder. Both editions store preferences separately under
%LOCALAPPDATA%\AustinGarrod\Diskglint\config\preferences.json.

Release notes, checksums and supported platforms
https://github.com/AustinGarrod/diskglint/releases

Report problems without private paths, screenshots or unredacted reports
https://github.com/AustinGarrod/diskglint/issues

Copyright 2026 Austin Garrod. See LICENSE.txt, THIRD-PARTY.txt and
Rust-Notices.html for software licenses and acknowledgements.
