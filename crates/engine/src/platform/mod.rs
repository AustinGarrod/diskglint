use std::{ffi::OsString, io, path::PathBuf};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[derive(Clone, Debug)]
pub struct Volume {
    pub path: PathBuf,
    pub label: String,
    pub format: String,
    pub total: u64,
    pub free: u64,
}

#[derive(PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Dir,
    File,
    Skip,
}

pub(crate) struct Entry {
    pub name: OsString,
    pub kind: Kind,
    pub key: [u8; 16],
    pub stamp: i64, // 100 ns ticks since 1970
    pub logical: u64,
    pub allocated: Option<u64>,
}

pub(crate) type Visitor<'a> = dyn FnMut(Result<Entry, (Option<OsString>, io::Error)>) -> bool + 'a;
