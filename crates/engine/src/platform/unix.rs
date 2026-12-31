use super::*;
use std::{fs, os::unix::fs::MetadataExt, path::Path};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::read_dir;

pub fn volumes() -> Vec<Volume> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut volumes: Vec<_> = disks
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|d| Volume {
            path: d.mount_point().to_owned(),
            label: d.name().to_string_lossy().into_owned(),
            format: d.file_system().to_string_lossy().into_owned(),
            total: d.total_space(),
            free: d.available_space(),
        })
        .collect();
    volumes.sort_by(|a, b| a.path.cmp(&b.path));
    volumes.dedup_by(|a, b| a.path == b.path);
    #[cfg(target_os = "macos")]
    macos::prepare_volumes(&mut volumes);
    volumes
}

fn stamp(seconds: i64, nanos: i64) -> i64 {
    seconds
        .saturating_mul(10_000_000)
        .saturating_add(nanos / 100)
}

fn entry(name: OsString, meta: &fs::Metadata, device: u64) -> Entry {
    let kind = if meta.dev() != device {
        Kind::Skip
    } else if meta.is_file() {
        Kind::File
    } else if meta.is_dir() {
        Kind::Dir
    } else {
        Kind::Skip
    };
    let key = u128::from(meta.ino()).to_le_bytes();
    Entry {
        name,
        kind,
        key,
        stamp: stamp(meta.mtime(), meta.mtime_nsec()),
        logical: if meta.is_file() { meta.len() } else { 0 },
        allocated: Some(if meta.is_file() {
            meta.blocks().saturating_mul(512)
        } else {
            0
        }),
    }
}

pub(crate) fn inspect(path: &Path) -> io::Result<(Entry, u64)> {
    let meta = fs::symlink_metadata(path)?;
    let name = path.file_name().unwrap_or(path.as_os_str()).to_owned();
    Ok((entry(name, &meta, meta.dev()), meta.dev()))
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn read_dir(
    path: &Path,
    device: u64,
    key: [u8; 16],
    visit: &mut Visitor<'_>,
) -> io::Result<i64> {
    let (here, dev) = inspect(path)?;
    if here.kind != Kind::Dir || dev != device || here.key != key {
        return Err(io::Error::other("Directory changed during scan"));
    }
    for next in fs::read_dir(path)? {
        let result = match next {
            Err(e) => Err((None, e)),
            Ok(item) => item
                .metadata()
                .map(|meta| entry(item.file_name(), &meta, device))
                .map_err(|e| (Some(item.file_name()), e)),
        };
        if !visit(result) {
            break;
        }
    }
    Ok(here.stamp)
}

pub fn check_removal_path(path: &Path) -> io::Result<()> {
    if !path.is_absolute() || path.parent().is_none() || path.starts_with("/System") {
        return Err(io::Error::other("Diskglint protects the system volume."));
    }
    Ok(())
}

fn open_directory(path: &Path) -> io::Result<fs::File> {
    use rustix::fs::{Mode, OFlags, open};
    Ok(fs::File::from(open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?))
}

pub(crate) fn open_parent(path: &Path, node: crate::Node, device: u64) -> io::Result<fs::File> {
    let file = open_directory(path)?;
    let meta = file.metadata()?;
    if meta.dev() != device
        || node.key == [0; 16]
        || u128::from(meta.ino()).to_le_bytes() != node.key
    {
        return Err(crate::removal::changed());
    }
    Ok(file)
}

pub(crate) fn remove_one(
    parent: &fs::File,
    path: &Path,
    node: crate::Node,
    device: u64,
) -> io::Result<()> {
    use rustix::fs::{AtFlags, FileType, statat, unlinkat};
    let name = path.file_name().ok_or_else(crate::removal::changed)?;
    // Both operations are relative to the same pinned parent. Neither
    // follows a link at the last component or walks a replacement subtree.
    let meta = statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)?;
    let kind = FileType::from_raw_mode(meta.st_mode);
    let stamp = stamp(meta.st_mtime, meta.st_mtime_nsec);
    if node.key == [0; 16]
        || meta.st_dev as u64 != device
        || u128::from(meta.st_ino).to_le_bytes() != node.key
        || (node.is_dir() && kind != FileType::Directory)
        || (!node.is_dir()
            && (kind != FileType::RegularFile
                || meta.st_size as u64 != node.logical
                || stamp != node.stamp))
    {
        return Err(crate::removal::changed());
    }
    let flags = if node.is_dir() {
        AtFlags::REMOVEDIR
    } else {
        AtFlags::empty()
    };
    unlinkat(parent, name, flags)?;
    Ok(())
}
