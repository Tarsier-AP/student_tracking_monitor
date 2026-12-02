mod tabs;

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui;

use crate::logic::{assignment, computer, layout, queue};
use crate::models::{
    Computer, ComputerAvailability, ComputerId, ComputerPosition, PresenceStatus, Role, Student,
    StudentId, User, UserId,
};
use crate::storage::data::AppData;
use crate::storage::json::save_json;
use tabs::Tab;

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
        }
    }

    fn save(&mut self) {
        if let Some(error) = &self.load_error {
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
        let name = self.name.trim().to_owned();
        let group = self.group.trim().to_owned();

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
        let computer_room = self.computer_room.trim().to_owned();

        if computer_name.is_empty() || computer_room.is_empty() {
            return Err(String::from(
                "Имя компьютера и номер аудитории не могут быть пустыми",
            ));
        }

        let (grid_x, grid_y) = layout::next_free_position(&self.data.room_layout);
        let computer_id = self.data.new_computer_id();
        let computer = Computer::new(computer_id, computer_name, computer_room, self.seats)?;

        self.data
            .room_layout
            .add_position(ComputerPosition::new(computer_id, grid_x, grid_y))?;
        self.data.computers.push(computer);

        self.computer_name.clear();
        self.computer_room.clear();
        self.seats = 1;

        Ok(())
    }

    fn student_names(&self) -> HashMap<StudentId, String> {
        let users: HashMap<UserId, &str> = self
            .data
            .users
            .iter()
            .map(|user| (user.id, user.full_name.as_str()))
            .collect();

        self.data
            .students
            .iter()
            .map(|student| {
                (
                    student.id,
                    users
                        .get(&student.user_id)
                        .map(|name| (*name).to_owned())
                        .unwrap_or_default(),
                )
            })
            .collect()
    }
    
    fn assign_to(&mut self, computer_id: ComputerId) -> Result<(), String> {
        let Some(student_id) = self.selected_student else {
            return Err(String::from("Студент не выбран"));
        };

        let student = self
            .data
            .students
            .iter_mut()
            .find(|student| student_id == student_id)
            .ok_or_else(|| String::from("Компьютер не найден"))?;

        let target = self
            .data
            .computers
            .iter_mut()
            .find(|computer| computer.id == computer_id)
            .ok_or_else(|| String::from("Компьютер не найден"))?;

        assignment::assign_student(student, target, &mut self.data.queue)
    }

    fn enqueue_selected(&mut self) -> Result<(), String> {
        let Some(id) = self.selected_student else {
            return Err(String::from("Студент не выбран"));
        };

        let student = self
            .data
            .students
            .iter_mut()
            .find(|student| student.id == id)
            .ok_or_else(|| String::from("Студент не найден"))?;

        if student.is_archived {
            return Err(String::from("Студент в архиве"));
        }

        if student.presence_status == PresenceStatus::AtComputer {
            return Err(String::from("Студент за компьютером"));
        }

        queue::enqueue(&mut self.data.queue, id)?;

        student.presence_status = PresenceStatus::Waiting;

        Ok(())
    }

    fn unassign_selected(&mut self) -> Result<(), String> {
        let Some(student_id) = self.selected_student else {
            return Err(String::from("Студент не выбран"));
        };

        self.unassign(student_id)
    }

    fn unassign(&mut self, student_id: StudentId) -> Result<(), String> {
        let student = self
            .data
            .students
            .iter_mut()
            .find(|student| student.id == student_id)
            .ok_or_else(|| String::from("Студент не найден"))?;

        let computer = self
            .data
            .computers
            .iter_mut()
            .find(|computer| computer.current_students.contains(&student_id))
            .ok_or_else(|| String::from("Студент не за компьютером"))?;
        assignment::unassign_student(student, computer, &mut self.data.queue)
    }

    fn dequeue_selected(&mut self) -> Result<(), String> {
        let Some(id) = self.selected_student else {
            return Err(String::from("Студент не выбран"));
        };

        if !queue::remove(&mut self.data.queue, id) {
            return Err(String::from("Студента нет в очереди"));
        }

        if let Some(student) = self
            .data
            .students
            .iter_mut()
            .find(|student| student.id == id)
        {
            student.presence_status = PresenceStatus::Absent;
        }

        Ok(())
    }

    fn toggle_by_id(&mut self, computer_id: ComputerId) -> Result<(), String> {
        let availability = self
            .data
            .computers
            .iter()
            .find(|computer| computer.id == computer_id)
            .map(|computer| {
                if computer.availability == ComputerAvailability::Online {
                    ComputerAvailability::Offline
                } else {
                    ComputerAvailability::Online
                }
            })
            .ok_or_else(|| String::from("Компьютер не найден"))?;

        let target = self
            .data
            .computers
            .iter_mut()
            .find(|computer| computer.id == computer_id)
            .ok_or_else(|| String::from("Компьютер не найден"))?;

        computer::set_computer_availability(
            target,
            availability,
            &mut self.data.students,
            &mut self.data.queue,
        )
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
            let (can_enqueue, can_unassign, can_dequeue) = {
                let selected_student = self
                    .selected_student
                    .and_then(|id| self.data.students.iter().find(|student| student.id == id));

                let can_enqueue = selected_student
                    .map(|student| {
                        !student.is_archived
                            && student.presence_status != PresenceStatus::AtComputer
                            && !self.data.queue.contains(&student.id)
                    })
                    .unwrap_or(false);

                let can_unassign = selected_student
                    .map(|student| student.presence_status == PresenceStatus::AtComputer)
                    .unwrap_or(false);

                let can_dequeue = self
                    .selected_student
                    .map(|id| self.data.queue.contains(&id))
                    .unwrap_or(false);

                (can_enqueue, can_unassign, can_dequeue)
            };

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
