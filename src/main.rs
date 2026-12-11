use std::path::PathBuf;

use eframe::egui::ViewportBuilder;

mod logic;
mod models;
mod storage;
mod ui;

const DEFAULT_DATA_DIR: &str = "classroom_data";

fn main() -> eframe::Result {
    let store = match std::env::args().nth(1).map(PathBuf::from) {
        Some(dir) => storage::dir_store::JsonDirStore::new(dir),
        None => storage::dir_store::JsonDirStore::open(DEFAULT_DATA_DIR),
    };

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("ClassroomManager")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };

    let session = storage::session::Session::open(Box::new(store));

    eframe::run_native(
        "ClassroomManager",
        options,
        Box::new(move |cc| {
            ui::theme::install(&cc.egui_ctx);
            Ok(Box::new(ui::ClassroomManager::new(session)))
        }),
    )
}
