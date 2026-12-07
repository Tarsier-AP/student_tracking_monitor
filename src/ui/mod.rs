mod tabs;

use std::path::PathBuf;

use eframe::egui;

use crate::models::{ComputerId, Student, StudentId};
use crate::storage::data::AppData;
use crate::storage::json::save_json;
use tabs::Tab;

struct ComputerEdit {
    id: ComputerId,
    name: String,
    room: String,
    seats: usize,
}

struct StudentEdit {
    id: StudentId,
    name: String,
    group: String,
}

#[derive(Clone, Copy)]
enum DeleteTarget {
    Student(StudentId),
    Computer(ComputerId),
}

pub struct ClassroomManager {
    data: AppData,
    path: PathBuf,
    load_error: Option<String>,
    name: String,
    group: String,
    computer_name: String,
    computer_room: String,
    seats: usize,
    selected_student: Option<StudentId>,
    selected_computer: Option<ComputerId>,
    tab: Tab,
    message: Option<String>,
    message_is_error: bool,
    computer_edit: Option<ComputerEdit>,
    student_edit: Option<StudentEdit>,
    show_archived: bool,
    delete_target: Option<DeleteTarget>,
}

impl ClassroomManager {
    pub fn new() -> Self {
        let path = std::env::current_dir()
            .unwrap_or_default()
            .join("classroom.json");

        let (mut data, load_error) = match AppData::load(&path) {
            Ok(data) => (data, None),
            Err(error) => (
                AppData::default(),
                Some(format!(
                    "Не удалось загрузить {}: {error}. Файл не будет перезаписан.",
                    path.display()
                )),
            ),
        };

        if load_error.is_none() && data.normalize_layout().unwrap_or(false) {
            let _ = save_json(&path, &data);
        }

        Self {
            data,
            path,
            load_error,
            name: String::new(),
            group: String::new(),
            computer_name: String::new(),
            computer_room: String::new(),
            seats: 1,
            selected_student: None,
            tab: Tab::default(),
            message: None,
            message_is_error: false,
            selected_computer: None,
            computer_edit: None,
            student_edit: None,
            show_archived: false,
            delete_target: None,
        }
    }

    fn save(&mut self) {
        if let Some(error) = &self.load_error {
            self.message = Some(format!("Изменения не сохранены: {error}"));
            self.message_is_error = true;
            return;
        }

        if let Err(error) = self.data.validate() {
            self.message = Some(format!("Изменения не сохранены: {error}"));
            self.message_is_error = true;
            return;
        }

        if let Err(error) = save_json(&self.path, &self.data) {
            self.message = Some(format!(
                "Не удалось сохранить {}: {error}",
                self.path.display()
            ));
            self.message_is_error = true;
        }
    }

    fn report(&mut self, result: Result<(), String>, success: &str) {
        match result {
            Ok(()) => {
                self.message = Some(success.to_owned());
                self.message_is_error = false;
                self.save();
            }
            Err(error) => {
                self.message = Some(error);
                self.message_is_error = true;
            }
        }
    }

    fn add_student(&mut self) -> Result<(), String> {
        self.data
            .add_student(self.name.clone(), self.group.clone())?;

        self.name.clear();
        self.group.clear();

        Ok(())
    }

    fn add_computer(&mut self) -> Result<(), String> {
        self.data.add_computer(
            self.computer_name.clone(),
            self.computer_room.clone(),
            self.seats,
        )?;

        self.computer_name.clear();
        self.computer_room.clear();
        self.seats = 1;

        Ok(())
    }

    fn assign_to(&mut self, computer_id: ComputerId) -> Result<(), String> {
        self.data.assign(
            self.selected_student.ok_or("Студент не выбран")?,
            computer_id,
        )
    }

    fn enqueue_selected(&mut self) -> Result<(), String> {
        self.data
            .enqueue(self.selected_student.ok_or("Студент не выбран")?)
    }

    fn unassign_selected(&mut self) -> Result<(), String> {
        self.data
            .unassign(self.selected_student.ok_or("Студент не выбран")?)
    }

    fn unassign(&mut self, student_id: StudentId) -> Result<(), String> {
        self.data.unassign(student_id)
    }

    fn dequeue_selected(&mut self) -> Result<(), String> {
        self.data
            .dequeue(self.selected_student.ok_or("Студент не выбран")?)
    }

    fn draw_student_form(&mut self, ui: &mut egui::Ui) {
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
            let result = self.add_student();
            self.report(result, "Студент добавлен");
        }
    }

    fn draw_computer_form(&mut self, ui: &mut egui::Ui) {
        ui.heading("Новый компьютер");

        ui.label("Имя компьютера");
        ui.text_edit_singleline(&mut self.computer_name);

        ui.label("Номер аудитории");
        ui.text_edit_singleline(&mut self.computer_room);

        ui.label("Количество мест");
        ui.add(egui::DragValue::new(&mut self.seats).range(1..=99));

        let can_add = !self.computer_name.trim().is_empty()
            && !self.computer_room.trim().is_empty()
            && self.seats > 0;

        if ui
            .add_enabled(can_add, egui::Button::new("Добавить компьютер"))
            .clicked()
        {
            let result = self.add_computer();
            self.report(result, "Компьютер добавлен");
        }
    }

    fn start_computer_edit(&mut self, id: ComputerId, name: String, room: String, seats: usize) {
        self.computer_edit = Some(ComputerEdit {
            id,
            name,
            room,
            seats,
        });
    }

    fn draw_computer_edit(&mut self, ui: &mut egui::Ui) {
        let Some(mut edit) = self.computer_edit.take() else {
            return;
        };

        ui.horizontal(|ui| {
            ui.label("Имя");
            ui.text_edit_singleline(&mut edit.name);
        });
        ui.horizontal(|ui| {
            ui.label("Аудитория");
            ui.text_edit_singleline(&mut edit.room);
        });
        ui.horizontal(|ui| {
            ui.label("Мест");
            ui.add(egui::DragValue::new(&mut edit.seats).range(1..=99));
        });

        let mut save = false;
        let mut cancel = false;

        ui.horizontal(|ui| {
            save = ui.button("Сохранить").clicked();
            cancel = ui.button("Отмена").clicked();
        });

        if cancel {
            return;
        }

        if save {
            let result = self.data.update_computer(
                edit.id,
                edit.name.clone(),
                edit.room.clone(),
                edit.seats,
            );

            if result.is_err() {
                self.computer_edit = Some(edit);
            }

            self.report(result, "Компьютер обновлён");
        } else {
            self.computer_edit = Some(edit);
        }
    }

    fn start_student_edit(&mut self, id: StudentId, name: String, group: String) {
        self.student_edit = Some(StudentEdit { id, name, group });
    }

    fn draw_student_edit(&mut self, ui: &mut egui::Ui) {
        let Some(mut edit) = self.student_edit.take() else {
            return;
        };

        ui.horizontal(|ui| {
            ui.label("ФИО");
            ui.text_edit_singleline(&mut edit.name);
        });
        ui.horizontal(|ui| {
            ui.label("Группа");
            ui.text_edit_singleline(&mut edit.group);
        });

        let mut save = false;
        let mut cancel = false;

        ui.horizontal(|ui| {
            save = ui.button("Сохранить").clicked();
            cancel = ui.button("Отмена").clicked();
        });

        if cancel {
            return;
        }

        if save {
            let result = self
                .data
                .update_student(edit.id, edit.name.clone(), edit.group.clone());

            if result.is_err() {
                self.student_edit = Some(edit);
            }

            self.report(result, "Студент обновлён");
        } else {
            self.student_edit = Some(edit);
        }
    }

    fn draw_delete_confirm(&mut self, ui: &mut egui::Ui) {
        let Some(target) = self.delete_target else {
            return;
        };

        egui::Window::new("Подтверждение удаления")
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label("Удаление необратимо.");
                ui.horizontal(|ui| {
                    if ui.button("Удалить").clicked() {
                        let result = match target {
                            DeleteTarget::Student(id) => self.data.delete_student(id),
                            DeleteTarget::Computer(id) => self.data.archive_computer(id),
                        };
                        self.report(result, "Удалено");
                        self.delete_target = None;
                    }

                    if ui.button("Отмена").clicked() {
                        self.delete_target = None;
                    }
                });
            });
    }
}

impl eframe::App for ClassroomManager {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Main, "Главное");
                ui.selectable_value(&mut self.tab, Tab::Students, "Студенты");
                ui.selectable_value(&mut self.tab, Tab::Queue, "Очередь");
                ui.selectable_value(&mut self.tab, Tab::Computers, "Компьютеры");
            });
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("ClassroomManager");
                ui.separator();
                ui.label(format!("Студентов: {}", self.data.students.len()));
                ui.separator();
                ui.label(format!("Компьютеров: {}", self.data.computers.len()));
                ui.separator();
                ui.label(format!("В очереди: {}", self.data.queue.len()));
            });

            if let Some(error) = &self.load_error {
                ui.colored_label(egui::Color32::RED, error);
            }

            if let Some(message) = &self.message {
                let color = if self.message_is_error {
                    egui::Color32::RED
                } else {
                    egui::Color32::GREEN
                };

                ui.colored_label(color, message);
            }
        });

        if self.tab == Tab::Students {
            egui::Panel::right("forms")
                .default_size(260.0)
                .show(ui, |ui| self.draw_student_form(ui));
        } else if self.tab == Tab::Computers {
            egui::Panel::right("forms")
                .default_size(260.0)
                .show(ui, |ui| self.draw_computer_form(ui));
        }

        egui::CentralPanel::default().show(ui, |ui| {
            let selected = self.selected_student;
            let can_enqueue = selected.is_some_and(|id| self.data.can_enqueue(id));
            let can_unassign = selected.is_some_and(|id| self.data.can_unassign(id));
            let can_dequeue = selected.is_some_and(|id| self.data.can_dequeue(id));

            if matches!(self.tab, Tab::Students | Tab::Queue) {
                ui.horizontal(|ui| {
                    if self.tab == Tab::Students
                        && ui
                            .add_enabled(can_enqueue, egui::Button::new("В очередь"))
                            .clicked()
                    {
                        let result = self.enqueue_selected();
                        self.report(result, "Студент поставлен в очередь");
                    }

                    if self.tab == Tab::Students
                        && ui
                            .add_enabled(can_unassign, egui::Button::new("Освободить"))
                            .clicked()
                    {
                        let result = self.unassign_selected();
                        self.report(result, "Студент освобождён и поставлен в очередь");
                    }

                    if ui
                        .add_enabled(can_dequeue, egui::Button::new("Убрать из очереди"))
                        .clicked()
                    {
                        let result = self.dequeue_selected();
                        self.report(result, "Студент убран из очереди");
                    }
                });

                ui.separator();
            }

            egui::ScrollArea::vertical()
                .id_salt("central")
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    Tab::Main => self.draw_main(ui),
                    Tab::Students => self.draw_students(ui),
                    Tab::Computers => self.draw_computers(ui),
                    Tab::Queue => self.draw_queue(ui),
                });
        });
    }
}
