use std::path::PathBuf;

use eframe::egui::ViewportBuilder;

mod i18n;
mod logic;
mod models;
mod settings;
mod storage;
mod ui;

const DEFAULT_DATA_DIR: &str = "classroom_data";

fn main() -> eframe::Result {
    let arg = std::env::args().nth(1).map(PathBuf::from);
    let dir = arg
        .clone()
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR));
    let settings = settings::Settings::load(&dir);
    let theme = settings.theme;
    let language = i18n::Lang::from_code(&settings.language).unwrap_or_default();
    i18n::set_language(language);

    let store = match arg {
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
            cc.egui_ctx.set_theme(theme);
            Ok(Box::new(ui::ClassroomManager::new(session, settings, dir)))
        }),
    )
}
