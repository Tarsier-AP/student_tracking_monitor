use eframe::egui::ViewportBuilder;

mod logic;
mod models;
mod storage;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("ClassroomManager")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ClassroomManager",
        options,
        Box::new(|cc| {
            ui::theme::install(&cc.egui_ctx);
            Ok(Box::new(ui::ClassroomManager::new()))
        }),
    )
}
