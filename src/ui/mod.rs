use ::std::path::PathBuf;

use eframe::egui;

use crate::models::{Role, Student, User};
use crate::storage::data::AppData;

pub struct ClassroomManager {
    data: AppData,
    path: PathBuf,
    load_error: Option<String>,
    name: String,
    group: String,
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
            name: String::new(),
            group: String::new(),
        }
    }

    fn add_student(&mut self) -> Result<(), String> {
        let name = self.name.trim().to_owned();
        let group: String = self.group.trim().to_owned();

        if name.is_empty() || group.is_empty() {
            return Err(String::from("ФИО и группа не могут быть пустыми"));
        }

        let user_id = self.data.new_user_id();
        let student_id = self.data.new_student_id();

        let user = User::new(user_id, name, Role::Student)?;
        let student = Student::new(student_id, user_id, group, Vec::new())?;

        self.data.users.push(user);
        self.data.students.push(student);

        self.name.clear();
        self.group.clear();

        Ok(())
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

                egui::Panel::left("forms").show(ui, |ui| {
            ui.heading("Новый студент");

            ui.label("ФИО");
            ui.text_edit_singleline(&mut self.name);

            ui.label("Группа");
            ui.text_edit_singleline(&mut self.group);

            let can_add = !self.name.trim().is_empty() && !self.group.trim().is_empty();

            if ui
            .add_enabled(can_add, egui::Button::new("Добавить студента"))
            .clicked()
            {
                if let Err(error) = self.add_student() {
                    eprintln!("{error}");
                }
            }
        });
        
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("ClassroomManager");
            ui.label("Новый интерфейс строится здесь");
        });


    }
}
