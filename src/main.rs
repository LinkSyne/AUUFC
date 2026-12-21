#![windows_subsystem = "windows"]

mod accounts;
mod codex;
mod ui;

use eframe::egui;

const RELEASE: &str = concat!("BETA v", env!("CARGO_PKG_VERSION"));

extern "C" {
    fn begin_instance(watcher: i32) -> i32;
    fn watch_desktop();
    fn stop_instances();
    fn stopping(timeout: u32) -> i32;
}

fn main() -> eframe::Result {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--stop" {
        unsafe { stop_instances() }
        return Ok(());
    }
    let watcher = arg == "--watch";
    if unsafe { begin_instance(watcher as i32) } == 0 {
        return Ok(());
    }
    if watcher {
        unsafe { watch_desktop() }
        return Ok(());
    }
    let logo = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .unwrap()
        .thumbnail(256, 256)
        .to_rgba8();
    let icon = egui::IconData {
        rgba: logo.into_raw(),
        width: 256,
        height: 256,
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AUUFC")
            .with_inner_size([512., 570.])
            .with_icon(icon.clone())
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_maximize_button(false),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "AUUFC",
        opts,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, icon)))),
    )
}
