#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! UltraMode - one click puts Windows in an "ultra performance" mode, another click undoes it.

mod app;
mod controller;
mod icon;
mod metrics;
mod paths;
mod powershell;
mod script;
mod state;
mod ui;

fn main() -> eframe::Result {
    // The mode needs administrator rights; the simulated mode used by the tests does not.
    if !paths::dry_run() && !powershell::is_admin() {
        powershell::relaunch_as_admin();
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(std::sync::Arc::new(icon::make_icon()))
            .with_title("Modo Ultra Desempenho")
            .with_inner_size([460.0, 640.0])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native(
        "Modo Ultra Desempenho",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
