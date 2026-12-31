//! Enumerate by directory handle so NTFS can supply both sizes and the
//! 128-bit file ID in a single request for a batch of entries.
use super::*;
mod paths;
pub use paths::shell_path;
use std::{
    cell::RefCell,
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    mem::offset_of,
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::Path,
    ptr,
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, ERROR_NOT_SUPPORTED,
    },
    Storage::FileSystem::*,
    System::{
        Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode},
        WindowsProgramming::*,
    },
};

pub fn volumes() -> Vec<Volume> {
    let mut volumes = Vec::new();
    // SAFETY: all strings passed to Win32 are terminated and every output
    // buffer lives for the call. Error mode only changes on this worker.
    unsafe {
        let mut old = 0;
        let changed = SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mut old) != 0;
        let mask = GetLogicalDrives();
        for i in 0..26u8 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let drive = format!("{}:\\", (b'A' + i) as char);
            let root: Vec<_> = drive.encode_utf16().chain([0]).collect();
            let kind = GetDriveTypeW(root.as_ptr());
            if !matches!(
                kind,
                DRIVE_FIXED | DRIVE_REMOTE | DRIVE_REMOVABLE | DRIVE_RAMDISK | DRIVE_CDROM
            ) {
                continue;
            }
            let (mut total, mut free) = (0, 0);
            if GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, ptr::null_mut()) == 0 {
                continue;
            }
            let mut label = [0u16; 261];
            let mut format = [0u16; 261];
            GetVolumeInformationW(
                root.as_ptr(),
                label.as_mut_ptr(),
                label.len() as u32,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                format.as_mut_ptr(),
                format.len() as u32,
            );
            let decode = |a: &[u16]| {
                String::from_utf16_lossy(a.split(|&u| u == 0).next().unwrap_or_default())
            };
            let mut label = decode(&label);
            if label.is_empty() {
                label = match kind {
                    DRIVE_REMOVABLE => "Removable disk",
                    DRIVE_REMOTE => "Network drive",
                    DRIVE_CDROM => "Optical disc",
                    _ => "Local disk",
                }
                .to_owned();
            }
            volumes.push(Volume {
                path: drive.into(),
                label,
                format: decode(&format),
                total,
                free,
            });
        }
        if changed {
            SetThreadErrorMode(old, ptr::null_mut());
        }
    }
    volumes
}

fn kind(attrs: u32) -> Kind {
    if attrs & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DEVICE) != 0 {
        Kind::Skip
    } else if attrs & FILE_ATTRIBUTE_DIRECTORY != 0 {
        Kind::Dir
    } else {
        Kind::File
    }
}

fn open(path: &Path, access: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

fn identity(file: &File) -> io::Result<([u8; 16], u64)> {
    let mut id = FILE_ID_INFO::default();
    // SAFETY: file holds the live handle, the output type and capacity
    // correspond exactly to the indicated information class.
    unsafe {
        if GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            ptr::from_mut(&mut id).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        ) != 0
        {
            return Ok((id.FileId.Identifier, id.VolumeSerialNumber));
        }
        let mut old = BY_HANDLE_FILE_INFORMATION::default();
        if GetFileInformationByHandle(file.as_raw_handle(), &mut old) == 0 {
            return Err(io::Error::last_os_error());
        }
        let index = (u128::from(old.nFileIndexHigh) << 32) | u128::from(old.nFileIndexLow);
        Ok((index.to_le_bytes(), u64::from(old.dwVolumeSerialNumber)))
    }
}

const EPOCH: i64 = 116444736000000000;

pub(crate) fn inspect(path: &Path) -> io::Result<(Entry, u64)> {
    let handle = open(path, FILE_READ_ATTRIBUTES)?;
    let meta = handle.metadata()?;
    let (key, device) = identity(&handle)?;
    let mut info = FILE_STANDARD_INFO::default();
    // SAFETY: the output buffer holds a single FILE_STANDARD_INFO.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            handle.as_raw_handle(),
            FileStandardInfo,
            ptr::from_mut(&mut info).cast(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
    };
    let name = path
        .file_name()
        .map(OsStr::to_owned)
        .unwrap_or_else(|| OsString::from(crate::UserPath(path).to_string()));
    Ok((
        Entry {
            name,
            key,
            kind: kind(meta.file_attributes()),
            stamp: (meta.last_write_time() as i64).saturating_sub(EPOCH),
            logical: if meta.is_dir() { 0 } else { meta.len() },
            allocated: if meta.is_dir() {
                Some(0)
            } else if ok != 0 {
                u64::try_from(info.AllocationSize).ok()
            } else {
                None
            },
        },
        device,
    ))
}

fn fallback(path: &Path, visit: &mut Visitor<'_>) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let result = match entry {
            Ok(item) => match inspect(&item.path()) {
                Ok((data, _)) => Ok(data),
                Err(e) => Err((Some(item.file_name()), e)),
            },
            Err(e) => Err((None, e)),
        };
        if !visit(result) {
            break;
        }
    }
    Ok(())
}

thread_local! {
    static BUFFER: RefCell<Vec<u64>> = RefCell::new(vec![0; 8192]);
}

pub(crate) fn read_dir(
    path: &Path,
    device: u64,
    key: [u8; 16],
    visit: &mut Visitor<'_>,
) -> io::Result<i64> {
    let dir = open(path, FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES)?;
    let meta = dir.metadata()?;
    if kind(meta.file_attributes()) != Kind::Dir || identity(&dir)? != (key, device) {
        return Err(io::Error::other("Directory changed during scan"));
    }
    BUFFER.with_borrow_mut(|buf| {
        let mut first = true;
        loop {
            // SAFETY: the initialized u64 array is aligned and the byte
            // length is exactly the capacity offered to the OS.
            let ok = unsafe {
                GetFileInformationByHandleEx(
                    dir.as_raw_handle(),
                    FileIdExtdDirectoryInfo,
                    buf.as_mut_ptr().cast(),
                    size_of_val(buf.as_slice()) as u32,
                )
            };
            if ok == 0 {
                let e = io::Error::last_os_error();
                match e.raw_os_error().map(|c| c as u32) {
                    Some(ERROR_NO_MORE_FILES) => return Ok(()),
                    Some(
                        ERROR_INVALID_FUNCTION | ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED,
                    ) if first => return fallback(path, visit),
                    _ => return Err(e),
                }
            }
            first = false;
            if !read_batch(buf, visit)? {
                return Ok(());
            }
        }
    })?;
    // NTFS may cache a stale last-write time in the parent's directory index.
    Ok((meta.last_write_time() as i64).saturating_sub(EPOCH))
}

fn read_batch(buf: &[u64], visit: &mut Visitor<'_>) -> io::Result<bool> {
    type Record = FILE_ID_EXTD_DIR_INFO;
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "Invalid directory metadata");
    let mut offset = 0;
    let len = size_of_val(buf);
    let base = buf.as_ptr().cast::<u8>();
    loop {
        if offset + size_of::<Record>() > len {
            return Err(bad());
        }
        // SAFETY: checked the full record fits. All fields are integers or
        // byte arrays. FileName is variable length and checked separately.
        let rec = unsafe { base.add(offset).cast::<Record>().read_unaligned() };
        let name = offset + offset_of!(Record, FileName);
        let bytes = rec.FileNameLength as usize;
        let next = rec.NextEntryOffset as usize;
        if bytes == 0
            || !bytes.is_multiple_of(2)
            || name + bytes > len
            || (next != 0 && (offset + next < name + bytes || next % 2 != 0))
        {
            return Err(bad());
        }
        // SAFETY: offset is even and the entire UTF-16 array lies in buf.
        let units = unsafe { std::slice::from_raw_parts(base.add(name).cast::<u16>(), bytes / 2) };
        if units != [46] && units != [46, 46] {
            if units.iter().any(|u| matches!(u, 0 | 47 | 58 | 92)) {
                return Err(bad());
            }
            let item = Entry {
                name: OsString::from_wide(units),
                key: rec.FileId.Identifier,
                stamp: rec.LastWriteTime.saturating_sub(EPOCH),
                logical: rec.EndOfFile.max(0) as u64,
                allocated: u64::try_from(rec.AllocationSize).ok(),
                kind: kind(rec.FileAttributes),
            };
            if !visit(Ok(item)) {
                return Ok(false);
            }
        }
        if next == 0 {
            return Ok(true);
        }
        offset += next;
    }
}

pub fn check_removal_path(path: &Path) -> io::Result<()> {
    shell_path(path, true).map(drop)
}

fn checked_handle(path: &Path, node: crate::Node, device: u64, removing: bool) -> io::Result<File> {
    // Pin the opened name against renames. Writers must finish before we
    // compare the file's length and modification time with the scan.
    let handle = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | if removing { DELETE } else { 0 })
        .share_mode(if removing {
            FILE_SHARE_READ
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE
        })
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = handle.metadata()?;
    let expected = if node.is_dir() { Kind::Dir } else { Kind::File };
    if node.key == [0; 16]
        || identity(&handle)? != (node.key, device)
        || kind(meta.file_attributes()) != expected
        || (!node.is_dir()
            && (meta.len() != node.logical
                || (meta.last_write_time() as i64).saturating_sub(EPOCH) != node.stamp))
    {
        return Err(crate::removal::changed());
    }
    Ok(handle)
}

pub(crate) fn open_parent(path: &Path, node: crate::Node, device: u64) -> io::Result<File> {
    checked_handle(path, node, device, false)
}

pub(crate) fn remove_one(
    _parent: &File,
    path: &Path,
    node: crate::Node,
    device: u64,
) -> io::Result<()> {
    let handle = checked_handle(path, node, device, true)?;
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: use the same live handle whose identity was just checked.
    // The disposition and size match FileDispositionInfo. Closing the
    // handle releases it. No recursive call or read-only override is used.
    let ok = unsafe {
        SetFileInformationByHandle(
            handle.as_raw_handle(),
            FileDispositionInfo,
            ptr::from_ref(&disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
