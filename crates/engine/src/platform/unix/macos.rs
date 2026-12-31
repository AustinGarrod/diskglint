//! Darwin returns directory entries and their metadata in a single call.
//! Keep the descriptor open from the identity check through the last batch.
use super::*;
use rustix::fs::{AtFlags, Dir, FileType, statat};
use std::{
    cell::RefCell,
    ffi::{CStr, OsStr},
    fs::File,
    os::unix::{ffi::OsStrExt, io::AsRawFd},
};

const DATA_VOLUME: &str = "/System/Volumes/Data";

pub(super) fn prepare_volumes(volumes: &mut Vec<Volume>) {
    // The boot volume group is one disk in Finder. Some SDK versions also
    // report the hidden Data mount with the same name and available space.
    if volumes.iter().any(|v| v.path == Path::new("/")) {
        volumes.retain(|v| v.path != Path::new(DATA_VOLUME));
    }
    for volume in volumes {
        match volume.format.as_str() {
            "apfs" => volume.format = "APFS".into(),
            "hfs" => volume.format = "HFS+".into(),
            "exfat" => volume.format = "exFAT".into(),
            "msdos" => volume.format = "FAT".into(),
            _ => {}
        }
    }
}

// <sys/attr.h>, <sys/stat.h> and <sys/vnode.h>. These Darwin constants
// are not exposed by libc on both Apple targets.
const ATTR_CMN_ERROR: u32 = 0x2000_0000;
const SF_FIRMLINK: u32 = 0x0080_0000;
const VREG: u32 = 1;
const VDIR: u32 = 2;
const COMMON: u32 = libc::ATTR_CMN_RETURNED_ATTRS
    | ATTR_CMN_ERROR
    | libc::ATTR_CMN_NAME
    | libc::ATTR_CMN_DEVID
    | libc::ATTR_CMN_OBJTYPE
    | libc::ATTR_CMN_MODTIME
    | libc::ATTR_CMN_FLAGS
    | libc::ATTR_CMN_FILEID;
const FILE: u32 = libc::ATTR_FILE_ALLOCSIZE | libc::ATTR_FILE_DATALENGTH;
const DIRECTORY: u32 = libc::ATTR_DIR_MOUNTSTATUS;

pub(crate) fn read_dir(
    path: &Path,
    device: u64,
    key: [u8; 16],
    visit: &mut Visitor<'_>,
) -> io::Result<i64> {
    let dir = open_directory(path)?;
    let meta = dir.metadata()?;
    if meta.dev() != device || u128::from(meta.ino()).to_le_bytes() != key {
        return Err(io::Error::other("Directory changed during scan"));
    }

    // On exFAT the bulk mtime can differ from stat by a 10 ms tick.
    // Restrict batching to APFS, where the metadata matches the individual
    // identity checks used for reveal, Trash and permanent removal.
    let filesystem = rustix::fs::fstatfs(&dir)
        .map(|fs| fs.f_fstypename.map(|c| c as u8))
        .unwrap_or_default();
    if filesystem.starts_with(b"apfs\0") {
        BUFFER.with_borrow_mut(|b| bulk(&dir, path, device, &mut b.0, visit))?;
    } else {
        let fat = filesystem.starts_with(b"exfat\0") || filesystem.starts_with(b"msdos\0");
        individual(&dir, path, device, fat, visit)?;
    }
    Ok(stamp(meta.mtime(), meta.mtime_nsec()))
}

#[repr(align(8))]
struct Batch([u8; 64 * 1024]);

thread_local! {
    // The scan pool owns its workers. Reuse one aligned batch per reader.
    static BUFFER: RefCell<Box<Batch>> = RefCell::new(Box::new(Batch([0; 64 * 1024])));
}

fn bulk(
    dir: &File,
    path: &Path,
    device: u64,
    buffer: &mut [u8],
    visit: &mut Visitor<'_>,
) -> io::Result<()> {
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: COMMON,
        volattr: 0,
        dirattr: DIRECTORY,
        fileattr: FILE,
        forkattr: 0,
    };
    let mut first = true;
    loop {
        // SAFETY: the descriptor stays open, the attrlist is fully initialized
        // and the writable buffer has exactly the capacity passed to Darwin.
        // No returned bytes are interpreted as pointers or aligned structures.
        let count = unsafe {
            libc::getattrlistbulk(
                dir.as_raw_fd(),
                (&raw mut request).cast(),
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                libc::FSOPT_PACK_INVAL_ATTRS.into(),
            )
        };
        if count == 0 {
            break;
        }
        if count < 0 {
            let error = io::Error::last_os_error();
            if first
                && matches!(
                    error.raw_os_error(),
                    Some(libc::ENOTSUP | libc::EINVAL | libc::ENOSYS | libc::ERANGE)
                )
            {
                // Reopen "." relative to the pinned directory. Never restart
                // after publishing part of a directory and double count it.
                return individual(dir, path, device, false, visit);
            }
            return Err(error);
        }
        first = false;
        let mut remaining = &*buffer;
        for _ in 0..count {
            let (record, rest) = split_record(remaining)?;
            remaining = rest;
            if !publish(record, dir, path, device, visit)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid directory metadata")
}

fn split_record(batch: &[u8]) -> io::Result<(&[u8], &[u8])> {
    let len = u32::from_ne_bytes(*batch.first_chunk().ok_or_else(invalid)?) as usize;
    if len < NAME_REF || !len.is_multiple_of(8) {
        return Err(invalid());
    }
    batch.split_at_checked(len).ok_or_else(invalid)
}

// getattrlistbulk packs the length, five returned bitmaps, per-entry errno,
// then the requested attributes in bitmap order, with 4-byte alignment.
// FSOPT_PACK_INVAL_ATTRS reserves slots even for missing attributes. Only
// read values whose bits are set. Both supported targets use 64-bit times.
const RETURNED_COMMON: usize = 4;
const RETURNED_DIR: usize = 12;
const RETURNED_FILE: usize = 16;
const ERROR: usize = 24;
const NAME_REF: usize = 28;
const DEVICE: usize = 36;
const OBJTYPE: usize = 40;
const MTIME: usize = 44;
const FLAGS: usize = 60;
const FILE_ID: usize = 64;
// The common header is followed by *either* the directory or file fields.
const MOUNT_STATUS: usize = 72;
const ALLOC_SIZE: usize = 72;
const DATA_LENGTH: usize = 80;

fn word(record: &[u8], offset: usize) -> io::Result<u32> {
    let bytes = record
        .get(offset..)
        .and_then(<[_]>::first_chunk)
        .ok_or_else(invalid)?;
    Ok(u32::from_ne_bytes(*bytes))
}

fn wide(record: &[u8], offset: usize) -> io::Result<u64> {
    let bytes = record
        .get(offset..)
        .and_then(<[_]>::first_chunk)
        .ok_or_else(invalid)?;
    Ok(u64::from_ne_bytes(*bytes))
}

fn entry_name(record: &[u8], fixed_end: usize) -> io::Result<&OsStr> {
    referenced_name(record, NAME_REF, fixed_end)
}

fn referenced_name(record: &[u8], reference: usize, fixed_end: usize) -> io::Result<&OsStr> {
    // attrreference_t is relative to its own address. Its variable-length
    // payload must lie entirely after the fixed fields of this record.
    let offset = word(record, reference)? as i32;
    let len = word(record, reference + 4)? as usize;
    let start = reference
        .checked_add_signed(offset as isize)
        .ok_or_else(invalid)?;
    if start < fixed_end {
        return Err(invalid());
    }
    let bytes = record
        .get(start..)
        .and_then(|rest| rest.get(..len))
        .and_then(|name| name.strip_suffix(&[0]))
        .ok_or_else(invalid)?;
    if bytes.is_empty()
        || bytes == b"."
        || bytes == b".."
        || bytes.contains(&0)
        || bytes.contains(&b'/')
    {
        return Err(invalid());
    }
    Ok(OsStr::from_bytes(bytes))
}

fn publish(
    record: &[u8],
    dir: &File,
    path: &Path,
    device: u64,
    visit: &mut Visitor<'_>,
) -> io::Result<bool> {
    let common = word(record, RETURNED_COMMON)?;
    let errno = word(record, ERROR)?;
    if common & ATTR_CMN_ERROR != 0 && errno != 0 {
        let error = io::Error::from_raw_os_error(errno as i32);
        let name = if common & libc::ATTR_CMN_NAME != 0 {
            entry_name(record, NAME_REF + 8).ok().map(OsStr::to_owned)
        } else {
            None
        };
        return Ok(visit(Err((name, error))));
    }
    if common & libc::ATTR_CMN_NAME == 0 {
        return Err(invalid());
    }
    let object = word(record, OBJTYPE)?;
    let directory = word(record, RETURNED_DIR)? & DIRECTORY != 0;
    let file = word(record, RETURNED_FILE)? & FILE == FILE;
    let fixed_end = match object {
        VDIR if directory => MOUNT_STATUS + 4,
        VREG if file => DATA_LENGTH + 8,
        _ => FILE_ID + 8,
    };
    let name = entry_name(record, fixed_end)?;
    // Check the mount flag before considering statat. Looking up the child
    // could activate an automount or return the mounted root's attributes.
    let boundary = (directory && word(record, MOUNT_STATUS)? != 0) || data_mount(path, name);
    if !boundary
        && (common & COMMON != COMMON
            || (object == VDIR && !directory)
            || (object == VREG && !file)
            || word(record, FLAGS)? & SF_FIRMLINK != 0)
    {
        // Bulk attributes describe the firmlink itself. statat returns the
        // target identity in the unified namespace used to open the child.
        return Ok(visit(stat_entry(dir, path, name, device)));
    }
    let (kind, logical, allocated) = match object {
        VDIR if !boundary => (Kind::Dir, 0, 0),
        VREG => (
            Kind::File,
            wide(record, DATA_LENGTH)?,
            wide(record, ALLOC_SIZE)?,
        ),
        _ => (Kind::Skip, 0, 0),
    };
    let same_device = word(record, DEVICE)? as i32 as u64 == device;
    Ok(visit(Ok(Entry {
        name: name.to_owned(),
        kind: if same_device { kind } else { Kind::Skip },
        key: u128::from(wide(record, FILE_ID)?).to_le_bytes(),
        stamp: stamp(wide(record, MTIME)? as i64, wide(record, MTIME + 8)? as i64),
        logical,
        allocated: Some(allocated),
    })))
}

fn data_mount(parent: &Path, name: &OsStr) -> bool {
    // The system and Data mounts can share st_dev. Descending through this
    // alias would count Users, Applications, etc. a second time.
    name == "Data" && parent == Path::new("/System/Volumes")
}

fn stat_entry(
    dir: &File,
    path: &Path,
    name: &OsStr,
    device: u64,
) -> Result<Entry, (Option<OsString>, io::Error)> {
    let meta = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|e| (Some(name.to_owned()), e.into()))?;
    let (kind, logical, allocated) = match FileType::from_raw_mode(meta.st_mode) {
        FileType::Directory if !data_mount(path, name) => (Kind::Dir, 0, 0),
        FileType::RegularFile => (
            Kind::File,
            meta.st_size as u64,
            (meta.st_blocks as u64).saturating_mul(512),
        ),
        _ => (Kind::Skip, 0, 0),
    };
    Ok(Entry {
        name: name.to_owned(),
        kind: if meta.st_dev as u64 == device {
            kind
        } else {
            Kind::Skip
        },
        key: u128::from(meta.st_ino).to_le_bytes(),
        stamp: stamp(meta.st_mtime, meta.st_mtime_nsec),
        logical,
        allocated: Some(allocated),
    })
}

// On FAT filesystems readdir can decompose the spelling of an accented
// name. statat accepts that alias but unlinkat can require the on-disk
// spelling. Ask the filesystem for the component rather than guessing a
// normalization. Match its identity against the enumerated entry.
fn stored_name(dir: &File, name: &CStr, inode: u64) -> io::Result<OsString> {
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_NAME | libc::ATTR_CMN_FILEID,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut buffer = [0u8; 2048];
    // SAFETY: the directory and NUL-terminated name are live for the call.
    // The attrlist and writable buffer have their exact declared sizes.
    let result = unsafe {
        libc::getattrlistat(
            dir.as_raw_fd(),
            name.as_ptr(),
            (&raw mut request).cast(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            libc::FSOPT_NOFOLLOW.into(),
        )
    };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    let record = buffer
        .get(..word(&buffer, 0)? as usize)
        .ok_or_else(invalid)?;
    // Length, attrreference_t, 64-bit file ID, then the name.
    if wide(record, 12)? != inode {
        return Err(io::Error::other("Directory entry changed during scan"));
    }
    Ok(referenced_name(record, 4, 20)?.to_owned())
}

fn individual(
    dir: &File,
    path: &Path,
    device: u64,
    fat: bool,
    visit: &mut Visitor<'_>,
) -> io::Result<()> {
    for result in Dir::read_from(dir)? {
        let item = result?;
        let name = OsStr::from_bytes(item.file_name().to_bytes());
        if name == "." || name == ".." {
            continue;
        }
        let result = if fat && !name.as_bytes().is_ascii() {
            stored_name(dir, item.file_name(), item.ino())
                .map_err(|e| (Some(name.to_owned()), e))
                .and_then(|stored| stat_entry(dir, path, &stored, device))
        } else {
            stat_entry(dir, path, name, device)
        };
        if !visit(result) {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_group_is_one_volume_without_hiding_other_disks() {
        let volume = |path: &str| Volume {
            path: path.into(),
            label: "Macintosh HD".into(),
            format: "apfs".into(),
            total: 100,
            free: 25,
        };
        let mut list = vec![volume(DATA_VOLUME), volume("/Volumes/External")];
        prepare_volumes(&mut list);
        assert_eq!(list.len(), 2);
        list.push(volume("/"));
        prepare_volumes(&mut list);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].path, Path::new("/Volumes/External"));
        assert_eq!(list[1].path, Path::new("/"));
        assert_eq!(list[1].format, "APFS");
    }

    #[test]
    fn bounds_and_component_checks_reject_corrupt_records() {
        for len in [0u32, 24, 33, 128, u32::MAX] {
            let mut batch = [0; 96];
            batch[..4].copy_from_slice(&len.to_ne_bytes());
            assert!(split_record(&batch).is_err());
        }
        let mut record = [0; 96];
        record[..4].copy_from_slice(&96u32.to_ne_bytes());
        assert!(split_record(&record).unwrap().1.is_empty());
        const END: usize = DATA_LENGTH + 8;
        let offset = (END - NAME_REF) as u32;
        record[NAME_REF..NAME_REF + 4].copy_from_slice(&offset.to_ne_bytes());
        for name in [b"\0".as_slice(), b".\0", b"..\0", b"a/b\0", b"a\0b\0", b"a"] {
            record[NAME_REF + 4..DEVICE].copy_from_slice(&(name.len() as u32).to_ne_bytes());
            record[END..END + name.len()].copy_from_slice(name);
            assert!(entry_name(&record, END).is_err());
        }
        record[END..END + 2].copy_from_slice(b"a\0");
        record[NAME_REF + 4..DEVICE].copy_from_slice(&2u32.to_ne_bytes());
        assert_eq!(entry_name(&record, END).unwrap(), "a");
        for bad in [8, offset - 1, offset + 7, i32::MAX as u32, u32::MAX] {
            record[NAME_REF..NAME_REF + 4].copy_from_slice(&bad.to_ne_bytes());
            assert!(entry_name(&record, END).is_err());
        }
    }

    #[test]
    fn mount_status_takes_precedence_over_missing_attributes() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let dir = open_directory(folder.path())?;
        let mut record = [0; 88];
        for (offset, value) in [
            (RETURNED_COMMON, COMMON & !libc::ATTR_CMN_FLAGS),
            (RETURNED_DIR, DIRECTORY),
            (NAME_REF, 48),
            (NAME_REF + 4, 6),
            (OBJTYPE, VDIR),
            (MOUNT_STATUS, 1),
        ] {
            record[offset..offset + 4].copy_from_slice(&value.to_ne_bytes());
        }
        record[76..82].copy_from_slice(b"mount\0");
        // No such child exists. Even a same-device mount must never trigger
        // the individual lookup or appear as a traversable folder.
        let mut calls = 0;
        publish(&record, &dir, folder.path(), 0, &mut |item| {
            assert_eq!(item.unwrap().kind, Kind::Skip);
            calls += 1;
            true
        })?;
        assert_eq!(calls, 1);
        assert!(data_mount(Path::new("/System/Volumes"), OsStr::new("Data")));
        assert!(!data_mount(Path::new("/Volumes"), OsStr::new("Data")));
        Ok(())
    }

    #[test]
    fn fallback_reads_the_pinned_directory_and_skips_links() -> io::Result<()> {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir()?;
        let path = root.path().join("old");
        let moved = root.path().join("moved");
        fs::create_dir(&path)?;
        fs::write(path.join("café"), b"abc")?;
        fs::create_dir(path.join("subfolder"))?;
        symlink("café", path.join("link"))?;
        let dir = open_directory(&path)?;
        let device = dir.metadata()?.dev();
        fs::rename(&path, &moved)?;
        fs::create_dir(&path)?;
        fs::write(path.join("replacement"), b"new")?;
        let mut entries = vec![];
        individual(&dir, &path, device, false, &mut |item| {
            entries.push(item.unwrap());
            true
        })?;
        assert_eq!(entries.len(), 3);
        for item in entries {
            let (expected, _) = inspect(&moved.join(&item.name))?;
            assert_eq!(item.kind, expected.kind);
            assert_eq!(item.logical, expected.logical);
            assert_eq!(item.allocated, expected.allocated);
            assert_eq!(item.stamp, expected.stamp);
            assert_eq!(item.key, expected.key);
        }
        Ok(())
    }
}
