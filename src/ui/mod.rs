use std::default;
use std::path::PathBuf;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::logic::{assignment, computer, queue};
use crate::models::{
    Computer, ComputerAvailability, PresenceStatus, Role, Student, StudentId, User, student,
};
use crate::storage::data::AppData;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
enum Tab {
    #[default]
    Main,
    Students,
    Queue,
    Computers,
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
    selected: Option<StudentId>,
    tab: Tab,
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
            tab: Tab::default(),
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

    fn assign_selected(&mut self, index: usize) -> Result<(), String> {
        let Some(student_id) = self.selected else {
            return Err(String::from("Студент не выбран"));
        };

        let student = self
            .data
            .students
            .iter_mut()
            .find(|student| student.id == student_id)
            .ok_or_else(|| String::from("Студент не найден"))?;

        let target = self
            .data
            .computers
            .get_mut(index)
            .ok_or_else(|| String::from("Компьютер не найден"))?;

        assignment::assign_student(student, target, &mut self.data.queue)
    }

    fn enqueue_selected(&mut self) -> Result<(), String> {
        let Some(id) = self.selected else {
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
        let Some(id) = self.selected else {
            return Err(String::from("Студент не выбран"));
        };

        let student = self
            .data
            .students
            .iter_mut()
            .find(|student| student.id == id)
            .ok_or_else(|| String::from("Студент не найден"))?;

        let computer = self
            .data
            .computers
            .iter_mut()
            .find(|computer| computer.current_students.contains(&id))
            .ok_or_else(|| String::from("Студент не за компьютером"))?;
        assignment::unassign_student(student, computer, &mut self.data.queue)
    }

    fn dequeue_selected(&mut self) -> Result<(), String> {
        let Some(id) = self.selected else {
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

    fn toggle_computer(&mut self, index: usize) -> Result<(), String> {
        let availability = self
            .data
            .computers
            .get(index)
            .map(|pc| {
                if pc.availability == ComputerAvailability::Online {
                    ComputerAvailability::Offline
                } else {
                    ComputerAvailability::Online
                }
            })
            .ok_or_else(|| String::from("Компьютер не найден"))?;

        let target = self
            .data
            .computers
            .get_mut(index)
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
            if let Err(error) = self.add_student() {
                eprintln!("{error}");
            }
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
            if let Err(error) = self.add_computer() {
                eprintln!("{error}");
            }
        }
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

        for (id, name, group, status) in students {
            let label = format!("{name} — {group} — {}", status_label(status));

            if ui
                .selectable_label(self.selected == Some(id), label)
                .clicked()
            {
                clicked = Some(id);
            }
        }

        if clicked.is_some() {
            self.selected = clicked;
        }
    }

    fn draw_queue(&mut self, ui: &mut egui::Ui) {
        let queued: Vec<(StudentId, String)> = self
            .data
            .queue
            .iter()
            .map(|id| {
                let name = self
                    .data
                    .students
                    .iter()
                    .find(|student| student.id == *id)
                    .map(|student| self.user_name(student))
                    .unwrap_or_default();

                (*id, name)
            })
            .collect();

        if queued.is_empty() {
            ui.label("Очередь пуста");
            return;
        }

        let mut clicked = None;

        for (index, (id, name)) in queued.into_iter().enumerate() {
            let label = format!("{}. {name}", index + 1);

            if ui
                .selectable_label(self.selected == Some(id), label)
                .clicked()
            {
                clicked = Some(id);
            }
        }

        if clicked.is_some() {
            self.selected = clicked;
        }
    }

    fn draw_computers(&mut self, ui: &mut egui::Ui) {
        let selected_ready = self
            .selected
            .and_then(|id| self.data.students.iter().find(|student| student.id == id))
            .map(|student| {
                !student.is_archived && student.presence_status != PresenceStatus::AtComputer
            })
            .unwrap_or(false);

        let computers: Vec<(usize, String, String, usize, usize, ComputerAvailability)> = self
            .data
            .computers
            .iter()
            .enumerate()
            .map(|(index, pc)| {
                (
                    index,
                    pc.name.clone(),
                    pc.room.clone(),
                    pc.current_students.len(),
                    pc.max_student,
                    pc.availability,
                )
            })
            .collect();

        if computers.is_empty() {
            ui.label("Компьютеров пока нет");
            return;
        }

        for (index, name, room, occupied, max, availability) in computers {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{name} ({room}) {occupied}/{max}{}",
                    availability_suffix(availability)
                ));

                let can_assign = selected_ready
                    && availability == ComputerAvailability::Online
                    && occupied < max;

                if ui
                    .add_enabled(can_assign, egui::Button::new("Назначить"))
                    .clicked()
                {
                    if let Err(error) = self.assign_selected(index) {
                        eprintln!("{error}");
                    }
                }

                let toggle_label = if availability == ComputerAvailability::Online {
                    "Выключить"
                } else {
                    "Включить"
                };

                if ui.button(toggle_label).clicked() {
                    if let Err(error) = self.toggle_computer(index) {
                        eprintln!("{error}");
                    }
                }
            });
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

fn availability_suffix(availability: ComputerAvailability) -> &'static str {
    match availability {
        ComputerAvailability::Online => "",
        ComputerAvailability::Offline => " — выключен",
        ComputerAvailability::Maintenance => " — обслуживание",
    }
}

impl eframe::App for ClassroomManager {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Main, "Главное");
            ui.selectable_value(&mut self.tab, Tab::Students, "Студенты");
            ui.selectable_value(&mut self.tab, Tab::Queue, "Очередь");
            ui.selectable_value(&mut self.tab, Tab::Computers, "Компьютеры");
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
            ui.horizontal(|ui| {
                let has_selection = self.selected.is_some();
                if matches!(self.tab, Tab::Students | Tab::Queue) {
                    if ui
                        .add_enabled(has_selection, egui::Button::new("В очередь"))
                        .clicked()
                    {
                        eprintln!("В очередь: {:?}", self.selected);
                    }

                    if ui
                        .add_enabled(has_selection, egui::Button::new("Освободить"))
                        .clicked()
                    {
                        eprintln!("Освободить: {:?}", self.selected);
                    }
                    if ui
                        .add_enabled(has_selection, egui::Button::new("Убрать из очереди"))
                        .clicked()
                    {
                        eprintln!("Убрать из очереди: {:?}", self.selected);
                    }
                }
            });
        });

        egui::Panel::bottom("bottom").show(ui, |ui| {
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
        });
    }
}
