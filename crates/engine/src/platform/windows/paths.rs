//! Shared Windows target policy for the desktop shell and explicit removal.
use std::{
    ffi::{OsStr, OsString},
    io,
    os::windows::ffi::OsStrExt,
    path::{Component, Path, Prefix},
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

pub fn shell_path(path: &Path, removing: bool) -> io::Result<Vec<u16>> {
    let ambiguous =
        || io::Error::other("Diskglint cannot safely address this path. No changes were made.");
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(ambiguous());
    };
    let mut result = match prefix.kind() {
        Prefix::VerbatimDisk(drive) | Prefix::Disk(drive) => {
            OsString::from(format!("{}:", drive as char))
        }
        Prefix::VerbatimUNC(server, share) | Prefix::UNC(server, share)
            if !removing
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
        if removing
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
        if removing {
            return Err(ambiguous());
        }
        result.push(r"\");
    }
    Ok(result.encode_wide().chain([0]).collect())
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
