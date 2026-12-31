use std::{fs, path::Path, process::Command};

fn export(source: &Path, target: &Path) -> i32 {
    Command::new(env!("CARGO_BIN_EXE_diskglint"))
        .arg("--export")
        .arg(source)
        .arg(target)
        .output()
        .unwrap()
        .status
        .code()
        .unwrap()
}

#[test]
fn cli_writes_a_report_and_never_replaces_an_existing_file() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("café and photos");
    let dest = temp.path().join("snapshot.CSV");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("夏.jpg"), b"abcde").unwrap();
    assert_eq!(export(&root, &dest), 0);
    let report = fs::read_to_string(&dest).unwrap();
    assert!(report.contains(".,Folder,5,") && report.contains("夏.jpg,File,5,"));
    assert!(!report.contains("café and photos"));
    fs::write(&dest, b"original").unwrap();
    assert_eq!(export(&root, &dest), 1);
    assert_eq!(fs::read(&dest).unwrap(), b"original");
    assert_eq!(export(&root, &dest.with_extension("bin")), 2);
    assert_eq!(export(&dest, &dest.with_extension("new.csv")), 1);
    assert!(!dest.with_extension("new.csv").exists());
}
