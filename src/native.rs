//! The only desktop shell handoff. No permanent-delete fallback exists.
use std::{io, path::Path};

#[cfg(windows)]
mod windows_shell {
    use super::*;
    use diskglint_engine::shell_path;
    use windows::{
        Win32::{System::Com::*, UI::Shell::*},
        core::{PCWSTR, Result as WinResult},
    };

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
    diskglint_engine::check_removal_path(path)?;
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
