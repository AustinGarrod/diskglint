use std::{ffi::OsString, io, path::PathBuf};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

// Finder and different Mac volumes can supply canonically equivalent names
// in different forms. Only normalize text used for matching. Every actual
// path, including names used for removal, keeps the filesystem's spelling.
pub(crate) fn matching_text(text: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(target_os = "macos")]
    if !text.is_ascii() {
        use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};
        if is_nfc_quick(text.chars()) != IsNormalized::Yes {
            return text.nfc().collect::<String>().into();
        }
    }
    text.into()
}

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
