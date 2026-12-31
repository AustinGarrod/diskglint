#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod native;
mod preferences;
mod report;
mod theme;
mod work;

use eframe::egui;

fn main() -> std::process::ExitCode {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--export")) {
        return report::run(args);
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/diskglint.png"))
        .expect("embedded icon");
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("ca.austingarrod.diskglint")
            .with_title("Diskglint")
            .with_icon(icon)
            .with_inner_size([1240., 810.])
            .with_min_inner_size([780., 500.]),
        ..Default::default()
    };
    // The map uses modest vertex buffers. Leave adapter selection to wgpu
    // but prefer smaller allocation blocks so scans have more headroom.
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        let original = setup.device_descriptor.clone();
        setup.device_descriptor =
            std::sync::Arc::new(move |adapter| eframe::wgpu::DeviceDescriptor {
                memory_hints: eframe::wgpu::MemoryHints::MemoryUsage,
                ..original(adapter)
            });
    }
    let initial = first.map(std::path::PathBuf::from);
    if let Err(error) = eframe::run_native(
        "Diskglint",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, initial)))),
    ) {
        rfd::MessageDialog::new()
            .set_title("Diskglint could not start")
            .set_level(rfd::MessageLevel::Error)
            .set_description(format!(
                "The graphics backend could not start. Check your graphics driver.\n\n{error}"
            ))
            .show();
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
