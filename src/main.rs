#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod launcher;
mod model;
mod theme;

fn main() -> eframe::Result<()> {
    let icon = theme::build_window_icon();
    let options = eframe::NativeOptions {
        vsync: false,
        multisampling: 4,
        viewport: egui::ViewportBuilder::default()
            .with_title("Yuyuko Launcher")
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size([1260.0, 820.0])
            .with_min_inner_size([860.0, 560.0])
            .with_icon(icon),
        ..Default::default()
    };

    eframe::run_native(
        "Yuyuko Launcher",
        options,
        Box::new(|cc| Ok(Box::new(app::YuyukoLauncherApp::new(cc)))),
    )
}
