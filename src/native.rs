//! The only desktop shell handoff. No permanent-delete fallback exists.
use std::{io, path::Path};

#[cfg(windows)]
mod windows_shell {
    use super::*;
    use std::{
        ffi::{OsStr, OsString},
        os::windows::ffi::OsStrExt,
        path::{Component, Prefix},
    };
    use windows::{
        Win32::{System::Com::*, UI::Shell::*},
        core::{PCWSTR, Result as WinResult},
    };

    // The canonical scanner uses verbatim paths. The shell accepts ordinary
    // paths, which may resolve differently for DOS devices or trailing dots.
    fn ordinary(name: &OsStr) -> bool {
        let Some(value) = name.to_str() else {
            return false;
        };
        let stem = value
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        !value.is_empty()
            && !value.ends_with([' ', '.'])
            && !value
                .chars()
                .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
            && !matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !["LPT", "COM"].iter().any(|prefix| {
                stem.strip_prefix(prefix).is_some_and(|s| {
                    s.len() == 1 && s.as_bytes()[0].is_ascii_digit() || matches!(s, "¹" | "²" | "³")
                })
            })
    }

    fn shell_path(path: &Path, recycle: bool) -> io::Result<Vec<u16>> {
        let ambiguous =
            || io::Error::other("Explorer cannot safely address this path. No changes were made.");
        let mut components = path.components();
        let Some(Component::Prefix(prefix)) = components.next() else {
            return Err(ambiguous());
        };
        let mut result = match prefix.kind() {
            Prefix::VerbatimDisk(drive) | Prefix::Disk(drive) => {
                OsString::from(format!("{}:", drive as char))
            }
            Prefix::VerbatimUNC(server, share) | Prefix::UNC(server, share)
                if !recycle
                    && ordinary(server)
                    && ordinary(share)
                    && !share.eq_ignore_ascii_case("pipe") =>
            {
                let mut unc = OsString::from(r"\\");
                unc.push(server);
                unc.push(r"\");
                unc.push(share);
                unc
            }
            _ => return Err(ambiguous()),
        };
        if components.next() != Some(Component::RootDir) {
            return Err(ambiguous());
        }
        let mut count = 0;
        for part in components {
            let Component::Normal(name) = part else {
                return Err(ambiguous());
            };
            if !ordinary(name) {
                return Err(ambiguous());
            }
            if recycle
                && count == 0
                && ["$Recycle.Bin", "System Volume Information", "Windows"]
                    .iter()
                    .any(|forbidden| name.eq_ignore_ascii_case(forbidden))
            {
                return Err(io::Error::other(
                    "Diskglint protects Windows system folders.",
                ));
            }
            result.push(r"\");
            result.push(name);
            count += 1;
        }
        if count == 0 {
            if recycle {
                return Err(ambiguous());
            }
            result.push(r"\");
        }
        Ok(result.encode_wide().chain([0]).collect())
    }

    fn shell(
        path: &Path,
        recycle: bool,
        f: impl FnOnce(PCWSTR) -> WinResult<()>,
    ) -> io::Result<()> {
        let wide = shell_path(path, recycle)?;
        // SAFETY: called from a fresh worker. The UTF-16 array stays alive for
        // the entire operation and all COM references are dropped before exit.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(io::Error::other)?;
            let result = f(PCWSTR(wide.as_ptr()));
            CoUninitialize();
            result.map_err(io::Error::other)
        }
    }

    pub fn reveal(path: &Path) -> io::Result<()> {
        // SAFETY: the shell allocates the PIDL. We own it until CoTaskMemFree.
        shell(path, false, |name| unsafe {
            let mut pidl = std::ptr::null_mut();
            SHParseDisplayName(name, None, &mut pidl, 0, None)?;
            let result = SHOpenFolderAndSelectItems(pidl, None, 0);
            CoTaskMemFree(Some(pidl.cast()));
            result
        })
    }

    pub fn recycle(path: &Path) -> io::Result<()> {
        // SAFETY: shell() establishes a COM apartment. Request only the
        // transfer source's recycle operation. Never call DeleteItem, even
        // when the destination cannot accept this item.
        shell(path, true, |name| unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(name, None)?;
            let bin: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
            let from: ITransferSource = item.GetParent()?.BindToHandler(None, &BHID_Transfer)?;
            from.RecycleItem(&item, &bin, TSF_NORMAL.0 as u32)?;
            Ok(())
        })
    }

    #[test]
    fn rejects_ambiguous_and_protected_shell_targets() {
        for unsafe_path in [
            r"\\?\C:\",
            r"C:relative",
            r"\\server\share\thing",
            r"\\?\C:\trail.",
            r"C:\space ",
            r"C:\aux.txt",
            r"C:\LPT1",
            r"C:\parent\..\file",
            r"C:\Windows\System32",
            r"C:\$Recycle.Bin\file",
            r"C:\data:hidden",
        ] {
            assert!(
                shell_path(Path::new(unsafe_path), true).is_err(),
                "{unsafe_path}"
            );
        }
        let path = shell_path(Path::new(r"\\?\C:\My folder\山.txt"), true).unwrap();
        assert_eq!(
            String::from_utf16(&path[..path.len() - 1]).unwrap(),
            r"C:\My folder\山.txt"
        );
    }
}
#[cfg(windows)]
pub use windows_shell::*;

#[cfg(target_os = "macos")]
pub fn reveal(path: &Path) -> io::Result<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("Finder could not reveal this item."))
    }
}

#[cfg(target_os = "macos")]
pub fn recycle(path: &Path) -> io::Result<()> {
    use objc2_foundation::{NSFileManager, NSURL};
    if !path.is_absolute() || path.parent().is_none() || path.starts_with("/System") {
        return Err(io::Error::other("Diskglint protects the system volume."));
    }
    objc2::rc::autoreleasepool(|_| {
        let url = if path.is_dir() {
            NSURL::from_directory_path(path)
        } else {
            NSURL::from_file_path(path)
        }
        .ok_or_else(|| io::Error::other("Finder cannot represent this path."))?;
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, None)
            .map_err(|e| io::Error::other(e.to_string()))
    })
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn reveal(_: &Path) -> io::Result<()> {
    Err(io::Error::other(
        "File manager integration requires Windows or macOS.",
    ))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn recycle(_: &Path) -> io::Result<()> {
    Err(io::Error::other(
        "Moving items to the trash requires Windows or macOS.",
    ))
}

pub const MANAGER: &str = if cfg!(windows) {
    "Show in Explorer"
} else {
    "Show in Finder"
};
pub const TRASH: &str = if cfg!(windows) {
    "Move to Recycle Bin"
} else {
    "Move to Trash"
};

/// Exercises the shell itself with a single, freshly created disposable item.
/// No existing bin entries are enumerated or removed.
#[cfg(all(test, windows))]
#[test]
#[ignore = "puts a newly generated disposable folder in the Windows Recycle Bin"]
fn recycle_disposable_folder() -> io::Result<()> {
    use diskglint_engine::{Options, Progress, scan, verify_trash};
    use std::fs;
    use windows::{
        Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW},
        core::PCWSTR,
    };
    fn count() -> io::Result<i64> {
        let mut info = SHQUERYRBINFO {
            cbSize: size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: null queries aggregate counts, the output buffer is correctly sized.
        unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.map_err(io::Error::other)?;
        Ok(info.i64NumItems)
    }
    let temp = tempfile::tempdir()?;
    let disposable = temp.path().join("Diskglint disposable verification folder");
    let untouched = temp.path().join("keep.txt");
    fs::create_dir(&disposable)?;
    fs::write(
        disposable.join("disposable.txt"),
        "Diskglint Recycle Bin test",
    )?;
    fs::write(&untouched, "keep")?;
    let tree = scan(temp.path(), &Options::default(), &Progress::default())?;
    let id = tree
        .find(&tree.root().join(disposable.file_name().unwrap()))
        .unwrap();
    let path = verify_trash(&tree, id, &Progress::default())?;
    let before = count()?;
    recycle(&path)?;
    assert!(!disposable.try_exists()?);
    assert_eq!(fs::read_to_string(untouched)?, "keep");
    assert!(count()? > before, "expected a new Recycle Bin entry");
    Ok(())
}
