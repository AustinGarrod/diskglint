//! Both exports use an adjacent temporary file. Only the graphical save
//! dialog can authorize replacing a file.
use diskglint_engine::{self as engine, Id, Options, Progress, ROOT, Tree};
use std::{ffi::OsString, io, path::Path, process::ExitCode};

pub fn save(tree: &Tree, scope: Id, path: &Path, replace: bool) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    engine::export_csv(tree, scope, temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    if replace {
        temp.persist(path)?;
    } else {
        temp.persist_noclobber(path)?;
    }
    Ok(())
}

/// Scriptable snapshot with no GUI, saved preferences or overwrite prompts.
/// Status 3 is a usable report with omissions, including skipped links.
pub fn run(mut args: impl Iterator<Item = OsString>) -> ExitCode {
    let (Some(source), Some(destination), None) = (args.next(), args.next(), args.next()) else {
        eprintln!("Usage: Diskglint --export FOLDER NEW_REPORT.csv");
        return ExitCode::from(2);
    };
    let destination = Path::new(&destination);
    if !destination
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("csv"))
    {
        eprintln!("The output file must have the .csv extension.");
        return ExitCode::from(2);
    }
    let export = || -> io::Result<bool> {
        if destination.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Choose a new report path.",
            ));
        }
        let tree = engine::scan(
            Path::new(&source),
            &Options::default(),
            &Progress::default(),
        )?;
        save(&tree, ROOT, destination, false)?;
        Ok(tree[ROOT].partial())
    };
    match export() {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(3),
        Err(e) => {
            eprintln!("Diskglint could not write the report. {e}");
            ExitCode::FAILURE
        }
    }
}
