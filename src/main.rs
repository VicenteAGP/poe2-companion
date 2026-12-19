#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod build_view;
mod tree_view;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 700.0])
            .with_min_inner_size([760.0, 480.0])
            .with_title("PoE 2 Companion")
            .with_icon(eframe::egui::IconData {
                rgba: include_bytes!("../assets/icon_64.rgba").to_vec(),
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "PoE 2 Companion",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
