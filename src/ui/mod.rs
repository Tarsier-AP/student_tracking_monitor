use ::std::path::PathBuf;

use eframe::egui;

use crate::storage::data::AppData;

pub struct ClassroomManager {
    data: AppData,
    path: PathBuf,
    load_error: Option<String>,
}

impl ClassroomManager {
    pub fn new() -> Self {
        let path = std::env::current_dir()
            .unwrap_or_default()
            .join("classroom.json");

        let (data, load_error) = match AppData::load(&path) {
            Ok(data) => (data, None),
            Err(error) => (
                AppData::default(),
                Some(format!(
                    "Не удалось загрузить {}: {error}. Файл не будет перезаписан.",
                    path.display()
                )),
            ),
        };

        Self {
            data,
            path,
            load_error,
        }
    }
}

impl eframe::App for ClassroomManager {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "Студентов: {} | Компьютеров: {} | В очереди: {}",
                    self.data.students.len(),
                    self.data.computers.len(),
                    self.data.queue.len()
                ));
                if let Some(error) = &self.load_error {
                    ui.colored_label(egui::Color32::RED, error);
                }
                ui.separator();
            })
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("ClassroomManager");
            ui.label("Новый интерфейс строится здесь");
        });
    }
}
