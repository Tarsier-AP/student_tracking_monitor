#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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
    let (dir, store) = match std::env::args().nth(1).map(PathBuf::from) {
        Some(dir) => {
            let dir = std::path::absolute(&dir).unwrap_or(dir);
            let store = storage::dir_store::JsonDirStore::new(dir.clone());
            (dir, store)
        }
        None => {
            let dir = PathBuf::from(DEFAULT_DATA_DIR);
            let dir = std::path::absolute(&dir).unwrap_or(dir);
            let store = storage::dir_store::JsonDirStore::open(dir.clone());
            (dir, store)
        }
    };

    let loaded_settings = settings::Settings::load(&dir);
    let theme = loaded_settings.settings.theme;
    let ui_scale = loaded_settings.settings.ui_scale;
    i18n::set_language(
        loaded_settings
            .settings
            .language
            .resolve(&i18n::system_locales()),
    );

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
            cc.egui_ctx.set_zoom_factor(ui_scale);
            Ok(Box::new(ui::ClassroomManager::new(
                session,
                loaded_settings,
                dir,
            )))
        }),
    )
}
