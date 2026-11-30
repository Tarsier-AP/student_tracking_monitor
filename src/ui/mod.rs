use ::std::path::PathBuf;

use eframe::egui;

use crate::models::{Computer, PresenceStatus, Role, Student, StudentId, User};
use crate::storage::data::AppData;

pub struct ClassroomManager {
    data: AppData,
    path: PathBuf,
    load_error: Option<String>,
    name: String,
    group: String,
    computer_name: String,
    computer_room: String,
    seats: usize,
    selected: Option<StudentId>,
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
            computer_name: String::new(),
            computer_room: String::new(),
            seats: 1,
            selected: None,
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

    fn add_computer(&mut self) -> Result<(), String> {
        let computer_name = self.computer_name.trim().to_owned();
        let computer_room: String = self.computer_room.trim().to_owned();

        if computer_name.is_empty() || computer_room.is_empty() {
            return Err(String::from(
                "Имя компьютера и номер аудитории не могут быть пустыми",
            ));
        }

        let computer_id = self.data.new_computer_id();

        let computer = Computer::new(computer_id, computer_name, computer_room, self.seats)?;

        self.data.computers.push(computer);

        self.computer_name.clear();
        self.computer_room.clear();
        self.seats = 1;

        Ok(())
    }

    fn user_name(&self, student: &Student) -> String {
        self.data
            .users
            .iter()
            .find(|user| user.id == student.user_id)
            .map(|user| user.full_name.clone())
            .unwrap_or_default()
    }

    fn draw_students(&mut self, ui: &mut egui::Ui) {
        let students: Vec<(StudentId, String, String, PresenceStatus)> = self
            .data
            .students
            .iter()
            .map(|student| {
                (
                    student.id,
                    self.user_name(student),
                    student.group.clone(),
                    student.presence_status,
                )
            })
            .collect();

        if students.is_empty() {
            ui.label("Студентов пока нет");
            return;
        }

        let mut clicked = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (id, name, group, status) in students {
                    let label = format!("{name} — {group} — {}", status_label(status));

                    if ui
                        .selectable_label(self.selected == Some(id), label)
                        .clicked()
                    {
                        clicked = Some(id);
                    }
                }
            });

        if clicked.is_some() {
            self.selected = clicked;
        }
    }
}

fn status_label(status: PresenceStatus) -> &'static str {
    match status {
        PresenceStatus::Absent => "нет",
        PresenceStatus::Waiting => "в очереди",
        PresenceStatus::AtComputer => "за компьютером",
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

            ui.separator();

            ui.heading("Новый Компьютер");

            ui.label("Имя компьютера");
            ui.text_edit_singleline(&mut self.computer_name);

            ui.label("Номер аудитории");
            ui.text_edit_singleline(&mut self.computer_room);

            ui.label("Количество мест");
            ui.add(egui::DragValue::new(&mut self.seats).range(1..=6));

            let can_add = !self.computer_name.trim().is_empty()
                && !self.computer_room.trim().is_empty()
                && self.seats > 0;

            if ui
                .add_enabled(can_add, egui::Button::new("Добавить компьютер"))
                .clicked()
            {
                if let Err(error) = self.add_computer() {
                    eprintln!("{error}");
                }
            }
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("ClassroomManager");
            self.draw_students(ui);
        });
    }
}
