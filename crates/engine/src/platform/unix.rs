use super::*;
use std::{fs, os::unix::fs::MetadataExt, path::Path};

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
    volumes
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
        stamp: meta
            .mtime()
            .saturating_mul(10_000_000)
            .saturating_add(meta.mtime_nsec() / 100),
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
