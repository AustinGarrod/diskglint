use std::env;

fn main() {
    println!("cargo:rerun-if-changed=assets/diskglint.ico");
    println!("cargo:rerun-if-changed=packaging/windows/diskglint.manifest");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/diskglint.ico")
            .set_manifest_file("packaging/windows/diskglint.manifest")
            .set("ProductName", "Diskglint")
            .set("FileDescription", "Diskglint disk space analyzer")
            .set("InternalName", "Diskglint")
            .set("OriginalFilename", "Diskglint.exe")
            .set("CompanyName", "Austin Garrod")
            .set("LegalCopyright", "Copyright © 2026 Austin Garrod")
            .set("ProductVersion", env!("CARGO_PKG_VERSION"))
            .set("FileVersion", env!("CARGO_PKG_VERSION"));
        resource
            .compile()
            .expect("Windows resource compilation failed");
    }
}
