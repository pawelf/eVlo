#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod dialogs;
mod excel;
mod model;
mod sync;
mod theme;
mod ui;
mod widgets;

use eframe::egui;
use ui::EvloApp;

fn load_app_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/evlo_64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([900.0, 640.0])
            .with_icon(load_app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "eVlo – Verfahrenslotsen",
        options,
        Box::new(|cc| {
            // Immer helles Design – wie die Website (kein Dark-Mode).
            cc.egui_ctx.set_theme(egui::Theme::Light);
            theme::install_fonts(&cc.egui_ctx);
            theme::apply_fresh_theme(&cc.egui_ctx);
            Ok(Box::new(EvloApp::default()))
        }),
    )
}
