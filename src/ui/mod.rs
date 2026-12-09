mod tabs;

use chrono::Utc;
use std::path::PathBuf;

use eframe::egui;

use crate::models::note::MessageId;
use crate::models::student::TaskStatus;
use crate::models::{ComputerDetails, ComputerId, Role, StudentId, UserId};
use crate::storage::data::{AppData, StudentDetails};
use crate::storage::json::save_json;
use tabs::Tab;

struct ComputerEdit {
    id: ComputerId,
    name: String,
    room: String,
    seats: usize,
    description: String,
    inventory_code: String,
    mac: String,
    ip: String,
}

struct StudentEdit {
    id: StudentId,
    name: String,
    group: String,
    email: String,
    phone: String,
    task_title: String,
    task_status: TaskStatus,
    task_deadline: String,
    task_url: String,
    repositories: String,
}

struct NoteEdit {
    id: MessageId,
    message: String,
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
    note_edit: Option<NoteEdit>,
    show_archived: bool,
    delete_target: Option<DeleteTarget>,
    user_name: String,
    note_text: String,
    notes_limit: usize,
    user_role: Role,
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
            user_name: String::new(),
            user_role: Role::Mentor,
            note_text: String::new(),
            notes_limit: 50,
            note_edit: None,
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

    fn add_user(&mut self) -> Result<(), String> {
        self.data.add_user(self.user_name.clone(), self.user_role)?;
        self.user_name.clear();
        Ok(())
    }

    fn add_note(&mut self, recipient: UserId) -> Result<(), String> {
        self.data
            .add_note(recipient, self.note_text.clone(), Utc::now())?;
        self.note_text.clear();
        Ok(())
    }

    fn assign_to(&mut self, computer_id: ComputerId) -> Result<(), String> {
        self.data.assign(
            self.selected_student.ok_or("Студент не выбран")?,
            computer_id,
            Utc::now(),
        )
    }

    fn enqueue_selected(&mut self) -> Result<(), String> {
        self.data
            .enqueue(self.selected_student.ok_or("Студент не выбран")?)
    }

    fn unassign_selected(&mut self) -> Result<(), String> {
        self.data.unassign(
            self.selected_student.ok_or("Студент не выбран")?,
            Utc::now(),
        )
    }

    fn unassign_from(
        &mut self,
        computer_id: ComputerId,
        student_id: StudentId,
    ) -> Result<(), String> {
        self.data.unassign_from(computer_id, student_id, Utc::now())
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

    fn start_computer_edit(&mut self, id: ComputerId) {
        let Some(computer) = self.data.computer(id) else {
            return;
        };

        self.computer_edit = Some(ComputerEdit {
            id,
            name: computer.name.clone(),
            room: computer.room.clone(),
            seats: computer.max_student(),
            description: computer.description.clone().unwrap_or_default(),
            inventory_code: computer.inventory_code.clone().unwrap_or_default(),
            mac: computer.mac.clone().unwrap_or_default(),
            ip: computer.ip.clone().unwrap_or_default(),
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
        ui.horizontal(|ui| {
            ui.label("Описание");
            ui.text_edit_singleline(&mut edit.description);
        });
        ui.horizontal(|ui| {
            ui.label("Инвентарный код");
            ui.text_edit_singleline(&mut edit.inventory_code);
        });
        ui.horizontal(|ui| {
            ui.label("MAC");
            ui.text_edit_singleline(&mut edit.mac);
        });
        ui.horizontal(|ui| {
            ui.label("IP");
            ui.text_edit_singleline(&mut edit.ip);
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
                ComputerDetails {
                    description: edit.description.clone(),
                    inventory_code: edit.inventory_code.clone(),
                    mac: edit.mac.clone(),
                    ip: edit.ip.clone(),
                },
            );

            if result.is_err() {
                self.computer_edit = Some(edit);
            }

            self.report(result, "Компьютер обновлён");
        } else {
            self.computer_edit = Some(edit);
        }
    }

    fn start_student_edit(&mut self, id: StudentId) {
        let Some(student) = self.data.student(id) else {
            return;
        };
        let Some(user) = self
            .data
            .users
            .iter()
            .find(|user| user.id == student.user_id)
        else {
            return;
        };

        let task = student.task.as_ref();

        self.student_edit = Some(StudentEdit {
            id,
            name: user.full_name.clone(),
            group: student.group.clone(),
            email: user.email.clone().unwrap_or_default(),
            phone: user.phone.clone().unwrap_or_default(),
            task_title: task.map(|task| task.title.clone()).unwrap_or_default(),
            task_status: task.map_or(TaskStatus::NotStarted, |task| task.status),
            task_deadline: task
                .and_then(|task| task.deadline)
                .map(|deadline| deadline.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            task_url: task
                .and_then(|task| task.redmine_url.as_ref())
                .map(ToString::to_string)
                .unwrap_or_default(),
            repositories: student
                .repositories
                .iter()
                .map(|repository| repository.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        });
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
        ui.horizontal(|ui| {
            ui.label("Email");
            ui.text_edit_singleline(&mut edit.email);
        });
        ui.horizontal(|ui| {
            ui.label("Телефон");
            ui.text_edit_singleline(&mut edit.phone);
        });
        ui.horizontal(|ui| {
            ui.label("Задание");
            ui.text_edit_singleline(&mut edit.task_title);
        });
        ui.horizontal(|ui| {
            ui.label("Статус");
            egui::ComboBox::from_id_salt("student_task_status")
                .selected_text(edit.task_status.label())
                .show_ui(ui, |ui| {
                    for status in [
                        TaskStatus::NotStarted,
                        TaskStatus::InProgress,
                        TaskStatus::Done,
                    ] {
                        ui.selectable_value(&mut edit.task_status, status, status.label());
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label("Дедлайн (ГГГГ-ММ-ДД)");
            ui.text_edit_singleline(&mut edit.task_deadline);
        });
        ui.horizontal(|ui| {
            ui.label("Ссылка");
            ui.text_edit_singleline(&mut edit.task_url);
        });
        ui.label("Репозитории (по одному в строке)");
        ui.add(egui::TextEdit::multiline(&mut edit.repositories).desired_rows(4));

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
            let result = self.data.update_student(
                edit.id,
                edit.name.clone(),
                edit.group.clone(),
                Some(StudentDetails {
                    email: edit.email.clone(),
                    phone: edit.phone.clone(),
                    task_title: edit.task_title.clone(),
                    task_status: edit.task_status,
                    task_deadline: edit.task_deadline.clone(),
                    task_url: edit.task_url.clone(),
                    repositories: edit.repositories.clone(),
                }),
            );

            if result.is_err() {
                self.student_edit = Some(edit);
            }

            self.report(result, "Студент обновлён");
        } else {
            self.student_edit = Some(edit);
        }
    }

    fn start_note_edit(&mut self, id: MessageId, message: String) {
        self.note_edit = Some(NoteEdit { id, message });
    }

    fn draw_note_edit(&mut self, ui: &mut egui::Ui) {
        let Some(mut edit) = self.note_edit.take() else {
            return;
        };

        ui.add(egui::TextEdit::multiline(&mut edit.message));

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
                .edit_note(edit.id, edit.message.clone(), Utc::now());

            if result.is_err() {
                self.note_edit = Some(edit);
            }

            self.report(result, "Заметка обновлена");
        } else {
            self.note_edit = Some(edit);
        }
    }

    fn draw_user_form(&mut self, ui: &mut egui::Ui) {
        ui.heading("Новый пользователь");

        ui.label("ФИО");
        ui.text_edit_singleline(&mut self.user_name);

        egui::ComboBox::from_id_salt("user_role")
            .selected_text(role_label(self.user_role))
            .show_ui(ui, |ui| {
                for role in [Role::Mentor, Role::Supervisor, Role::Admin] {
                    ui.selectable_value(&mut self.user_role, role, role_label(role));
                }
            });

        let can_add = !self.user_name.trim().is_empty();

        if ui
            .add_enabled(can_add, egui::Button::new("Добавить пользователя"))
            .clicked()
        {
            let result = self.add_user();
            self.report(result, "Пользователь добавлен");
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
                            DeleteTarget::Computer(id) => self.data.delete_computer(id),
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
                .show(ui, |ui| {
                    self.draw_student_form(ui);
                    ui.separator();
                    self.draw_user_form(ui);
                });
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
        self.draw_delete_confirm(ui);
    }
}

fn role_label(role: Role) -> &'static str {
    match role {
        Role::Admin => "Администратор",
        Role::Supervisor => "Руководитель",
        Role::Mentor => "Ментор",
        Role::Student => "Студент",
    }
}
