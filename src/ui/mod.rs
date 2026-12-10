mod tabs;
pub(crate) mod theme;
pub(crate) mod widgets;

use jiff::Timestamp;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui::{Align, Layout, Margin, RichText, Stroke, ThemePreference};

use crate::models::note::MessageId;
use crate::models::student::TaskStatus;
use crate::models::{ComputerDetails, ComputerId, Role, StudentId, UserId};
use crate::storage::data::{AppData, StudentDetails};
use crate::storage::json::save_json;
use tabs::Tab;
use theme::palette;
use widgets::ButtonKind;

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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CreateForm {
    Student,
    User,
    Computer,
}

pub struct ClassroomManager {
    data: AppData,
    last_good: AppData,
    path: PathBuf,
    load_error: Option<String>,
    tab: Tab,
    theme: ThemePreference,
    selected_student: Option<StudentId>,
    selected_computer: Option<ComputerId>,
    message: Option<String>,
    message_is_error: bool,
    message_at: Option<Instant>,
    show_archived: bool,
    create_form: Option<CreateForm>,
    new_student_name: String,
    new_student_group: String,
    new_computer_name: String,
    new_computer_room: String,
    new_computer_seats: usize,
    new_user_name: String,
    new_user_role: Role,
    computer_edit: Option<ComputerEdit>,
    student_edit: Option<StudentEdit>,
    note_edit: Option<NoteEdit>,
    delete_target: Option<DeleteTarget>,
    note_text: String,
    notes_limit: usize,
    student_search: String,
    computer_search: String,
}

impl ClassroomManager {
    pub fn new(path: PathBuf) -> Self {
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

        let mut startup_error = None;

        if load_error.is_none()
            && data.normalize_layout().unwrap_or(false)
            && let Err(error) = save_json(&path, &data)
        {
            startup_error = Some(format!("Не удалось сохранить {}: {error}", path.display()));
        }

        let last_good = data.clone();
        let first_computer = data.computers.first().map(|computer| computer.id);

        let mut manager = Self {
            data,
            last_good,
            path,
            load_error,
            tab: Tab::default(),
            theme: ThemePreference::System,
            selected_student: None,
            selected_computer: first_computer,
            message: None,
            message_is_error: false,
            message_at: None,
            show_archived: false,
            create_form: None,
            new_student_name: String::new(),
            new_student_group: String::new(),
            new_computer_name: String::new(),
            new_computer_room: String::new(),
            new_computer_seats: 1,
            new_user_name: String::new(),
            new_user_role: Role::Mentor,
            computer_edit: None,
            student_edit: None,
            note_edit: None,
            delete_target: None,
            note_text: String::new(),
            notes_limit: 50,
            student_search: String::new(),
            computer_search: String::new(),
        };

        if let Some(error) = startup_error {
            manager.set_message(error, true);
        }

        manager
    }

    fn set_message(&mut self, text: String, is_error: bool) {
        self.message = Some(text);
        self.message_is_error = is_error;
        self.message_at = Some(Instant::now());
    }

    fn expire_message(&mut self, ctx: &egui::Context) {
        let Some(at) = self.message_at else {
            return;
        };

        let lifetime = if self.message_is_error { 15 } else { 8 };

        if at.elapsed() >= Duration::from_secs(lifetime) {
            self.message = None;
            self.message_at = None;
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn save(&mut self) {
        if let Some(error) = &self.load_error.clone() {
            self.set_message(format!("Изменения не сохранены: {error}"), true);
            return;
        }

        if let Err(error) = commit_or_rollback(&mut self.data, &mut self.last_good) {
            self.set_message(format!("Изменения отменены: {error}"), true);
            return;
        }

        if let Err(error) = save_json(&self.path, &self.data) {
            self.set_message(
                format!("Не удалось сохранить {}: {error}", self.path.display()),
                true,
            );
        }
    }

    fn report(&mut self, result: Result<(), String>, success: &str) {
        match result {
            Ok(()) => {
                self.set_message(success.to_owned(), false);
                self.save();
            }
            Err(error) => self.set_message(error, true),
        }
    }

    fn add_student(&mut self) -> Result<(), String> {
        self.data.add_student(
            self.new_student_name.clone(),
            self.new_student_group.clone(),
        )?;

        self.new_student_name.clear();
        self.new_student_group.clear();

        Ok(())
    }

    fn add_computer(&mut self) -> Result<(), String> {
        self.data.add_computer(
            self.new_computer_name.clone(),
            self.new_computer_room.clone(),
            self.new_computer_seats,
        )?;

        self.new_computer_name.clear();
        self.new_computer_room.clear();
        self.new_computer_seats = 1;

        Ok(())
    }

    fn add_user(&mut self) -> Result<(), String> {
        self.data
            .add_user(self.new_user_name.clone(), self.new_user_role)?;
        self.new_user_name.clear();
        Ok(())
    }

    fn add_note(&mut self, recipient: UserId) -> Result<(), String> {
        self.data
            .add_note(recipient, self.note_text.clone(), Timestamp::now())?;
        self.note_text.clear();
        Ok(())
    }

    fn assign_to(&mut self, computer_id: ComputerId) -> Result<(), String> {
        self.data.assign(
            self.selected_student.ok_or("Студент не выбран")?,
            computer_id,
            Timestamp::now(),
        )
    }

    fn enqueue_selected(&mut self) -> Result<(), String> {
        self.data
            .enqueue(self.selected_student.ok_or("Студент не выбран")?)
    }

    fn unassign_selected(&mut self) -> Result<(), String> {
        self.data.unassign(
            self.selected_student.ok_or("Студент не выбран")?,
            Timestamp::now(),
        )
    }

    fn unassign_from(
        &mut self,
        computer_id: ComputerId,
        student_id: StudentId,
    ) -> Result<(), String> {
        self.data
            .unassign_from(computer_id, student_id, Timestamp::now())
    }

    fn dequeue_selected(&mut self) -> Result<(), String> {
        self.data
            .dequeue(self.selected_student.ok_or("Студент не выбран")?)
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
                .map(|deadline| deadline.strftime("%Y-%m-%d").to_string())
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

    fn start_note_edit(&mut self, id: MessageId, message: String) {
        self.note_edit = Some(NoteEdit { id, message });
    }

    fn central_frame(palette: theme::Palette) -> egui::Frame {
        egui::Frame::NONE
            .fill(palette.bg)
            .inner_margin(Margin::same(20))
    }

    fn side_frame(palette: theme::Palette) -> egui::Frame {
        egui::Frame::NONE.fill(palette.card).inner_margin(Margin {
            left: 20,
            right: 20,
            top: 18,
            bottom: 18,
        })
    }

    fn draw_header(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let active_computers = self
            .data
            .computers
            .iter()
            .filter(|computer| !computer.is_archived())
            .count();
        let active_students = self
            .data
            .students
            .iter()
            .filter(|student| !student.is_archived())
            .count();

        let response = egui::Panel::top("header")
            .exact_size(64.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(palette.card).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| {
                ui.add_space(17.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ClassroomManager")
                            .size(15.0)
                            .strong()
                            .color(palette.text),
                    );
                    ui.add_space(26.0);

                    for (tab, label) in [
                        (Tab::Main, "Главное"),
                        (Tab::Students, "Студенты"),
                        (Tab::Queue, "Очередь"),
                        (Tab::Computers, "Компьютеры"),
                    ] {
                        if widgets::tab_button(ui, self.tab == tab, label).clicked() {
                            self.tab = tab;
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (label, next) = match self.theme {
                            ThemePreference::System => ("Тема: авто", ThemePreference::Dark),
                            ThemePreference::Dark => ("Тема: тёмная", ThemePreference::Light),
                            ThemePreference::Light => ("Тема: светлая", ThemePreference::System),
                        };

                        if widgets::button(ui, label, ButtonKind::Quiet, true).clicked() {
                            self.theme = next;
                            ui.ctx().set_theme(next);
                        }

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(format!(
                                "{active_computers} ПК · {active_students} студентов · {} в очереди",
                                self.data.queue.len()
                            ))
                            .size(12.0)
                            .color(palette.secondary),
                        );
                    });
                });
            });

        ui.painter().hline(
            response.response.rect.x_range(),
            response.response.rect.bottom() - 0.5,
            Stroke::new(1.0, palette.hairline),
        );
    }

    fn draw_status(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let file_name = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("classroom.json");

        let response = egui::Panel::bottom("status")
            .exact_size(30.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(palette.bg).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| {
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    if let Some(message) = &self.message {
                        let color = if self.message_is_error {
                            palette.red
                        } else {
                            palette.green
                        };
                        widgets::status_line(ui, color, message);
                    } else if let Some(error) = &self.load_error {
                        widgets::status_line(ui, palette.red, error);
                    } else {
                        widgets::status_line(ui, palette.green, "Готово");
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(file_name)
                                .monospace()
                                .size(11.0)
                                .color(palette.muted),
                        );
                    });
                });
            });

        ui.painter().hline(
            response.response.rect.x_range(),
            response.response.rect.top() + 0.5,
            Stroke::new(1.0, palette.hairline),
        );
    }

    fn draw_body(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());

        match self.tab {
            Tab::Main => {
                egui::CentralPanel::default()
                    .frame(Self::central_frame(palette))
                    .show(ui, |ui| self.draw_main(ui));
            }
            Tab::Students => {
                let rect = egui::Panel::right("student_details")
                    .exact_size(340.0)
                    .show_separator_line(false)
                    .frame(Self::side_frame(palette))
                    .show(ui, |ui| self.draw_students_details(ui))
                    .response
                    .rect;

                egui::CentralPanel::default()
                    .frame(Self::central_frame(palette))
                    .show(ui, |ui| self.draw_students(ui));

                ui.painter().vline(
                    rect.left() + 0.5,
                    rect.y_range(),
                    Stroke::new(1.0, palette.hairline),
                );
            }
            Tab::Queue => {
                let rect = egui::Panel::right("queue_details")
                    .exact_size(320.0)
                    .show_separator_line(false)
                    .frame(Self::side_frame(palette))
                    .show(ui, |ui| self.draw_queue_details(ui))
                    .response
                    .rect;

                egui::CentralPanel::default()
                    .frame(Self::central_frame(palette))
                    .show(ui, |ui| self.draw_queue(ui));

                ui.painter().vline(
                    rect.left() + 0.5,
                    rect.y_range(),
                    Stroke::new(1.0, palette.hairline),
                );
            }
            Tab::Computers => {
                let rect = egui::Panel::right("computer_details")
                    .exact_size(340.0)
                    .show_separator_line(false)
                    .frame(Self::side_frame(palette))
                    .show(ui, |ui| self.draw_computers_details(ui))
                    .response
                    .rect;

                egui::CentralPanel::default()
                    .frame(Self::central_frame(palette))
                    .show(ui, |ui| self.draw_computers(ui));

                ui.painter().vline(
                    rect.left() + 0.5,
                    rect.y_range(),
                    Stroke::new(1.0, palette.hairline),
                );
            }
        }
    }

    fn create_student_modal(&mut self, ctx: &egui::Context) {
        let palette = palette(ctx);
        let (action, should_close) = widgets::modal(ctx, "create_student", 420.0, |ui| {
            widgets::modal_title(ui, "Новый студент");
            ui.add_space(12.0);
            widgets::field(ui, "ФИО", &mut self.new_student_name);
            ui.add_space(8.0);
            widgets::field(ui, "Группа", &mut self.new_student_group);
            ui.add_space(2.0);
            ui.label(
                RichText::new("Студент появится в списке как отсутствующий.")
                    .size(12.0)
                    .color(palette.muted),
            );

            let can_add = !self.new_student_name.trim().is_empty()
                && !self.new_student_group.trim().is_empty();
            widgets::form_footer(ui, "Добавить", ButtonKind::Primary, can_add)
        });

        if action.cancel || should_close {
            self.create_form = None;
            return;
        }

        if action.save {
            let result = self.add_student();
            let saved = result.is_ok();
            self.report(result, "Студент добавлен");
            if saved {
                self.create_form = None;
            }
        }
    }

    fn create_user_modal(&mut self, ctx: &egui::Context) {
        let palette = palette(ctx);
        let (action, should_close) = widgets::modal(ctx, "create_user", 380.0, |ui| {
            widgets::modal_title(ui, "Новый пользователь");
            ui.add_space(12.0);
            widgets::field(ui, "ФИО", &mut self.new_user_name);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new("Роль").size(12.0).color(palette.muted));
                egui::ComboBox::from_id_salt("new_user_role")
                    .width(ui.available_width())
                    .selected_text(role_label(self.new_user_role))
                    .show_ui(ui, |ui| {
                        for role in [Role::Mentor, Role::Supervisor, Role::Admin] {
                            ui.selectable_value(&mut self.new_user_role, role, role_label(role));
                        }
                    });
            });

            let can_add = !self.new_user_name.trim().is_empty();
            widgets::form_footer(ui, "Добавить", ButtonKind::Primary, can_add)
        });

        if action.cancel || should_close {
            self.create_form = None;
            return;
        }

        if action.save {
            let result = self.add_user();
            let saved = result.is_ok();
            self.report(result, "Пользователь добавлен");
            if saved {
                self.create_form = None;
            }
        }
    }

    fn create_computer_modal(&mut self, ctx: &egui::Context) {
        let palette = palette(ctx);
        let (action, should_close) = widgets::modal(ctx, "create_computer", 420.0, |ui| {
            widgets::modal_title(ui, "Новый компьютер");
            ui.add_space(12.0);
            widgets::field(ui, "Имя компьютера", &mut self.new_computer_name);
            ui.add_space(8.0);
            widgets::field(ui, "Номер аудитории", &mut self.new_computer_room);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(
                    RichText::new("Количество мест")
                        .size(12.0)
                        .color(palette.muted),
                );
                ui.add(egui::DragValue::new(&mut self.new_computer_seats).range(1..=99));
            });

            let can_add = !self.new_computer_name.trim().is_empty()
                && !self.new_computer_room.trim().is_empty()
                && self.new_computer_seats > 0;
            widgets::form_footer(ui, "Добавить", ButtonKind::Primary, can_add)
        });

        if action.cancel || should_close {
            self.create_form = None;
            return;
        }

        if action.save {
            let result = self.add_computer();
            let saved = result.is_ok();
            self.report(result, "Компьютер добавлен");
            if saved {
                self.create_form = None;
            }
        }
    }

    fn student_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.student_edit.take() else {
            return;
        };
        let palette = palette(ctx);

        let (action, should_close) = widgets::modal(ctx, "edit_student", 540.0, |ui| {
            widgets::modal_title(ui, "Редактирование студента");
            ui.add_space(12.0);
            widgets::field(ui, "ФИО", &mut edit.name);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], "Группа", &mut edit.group);
                widgets::field(&mut cols[1], "Email", &mut edit.email);
            });
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], "Телефон", &mut edit.phone);
                cols[1].vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(
                        RichText::new("Статус задания")
                            .size(12.0)
                            .color(palette.muted),
                    );
                    egui::ComboBox::from_id_salt("edit_task_status")
                        .width(ui.available_width())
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
            });
            ui.add_space(8.0);
            widgets::field(ui, "Задание", &mut edit.task_title);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], "Дедлайн, ГГГГ-ММ-ДД", &mut edit.task_deadline);
                widgets::field(&mut cols[1], "Ссылка на задание", &mut edit.task_url);
            });
            ui.add_space(8.0);
            widgets::field_multiline(
                ui,
                "Репозитории, по одному в строке",
                &mut edit.repositories,
                3,
            );
            widgets::form_footer(ui, "Сохранить", ButtonKind::Primary, true)
        });

        if action.cancel || should_close {
            return;
        }

        if action.save {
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

    fn computer_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.computer_edit.take() else {
            return;
        };

        let (action, should_close) = widgets::modal(ctx, "edit_computer", 480.0, |ui| {
            widgets::modal_title(ui, "Редактирование компьютера");
            ui.add_space(12.0);
            widgets::field(ui, "Имя", &mut edit.name);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], "Аудитория", &mut edit.room);
                cols[1].vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(RichText::new("Мест").size(12.0).color(palette(ctx).muted));
                    ui.add(egui::DragValue::new(&mut edit.seats).range(1..=99));
                });
            });
            ui.add_space(8.0);
            widgets::field(ui, "Описание", &mut edit.description);
            ui.add_space(8.0);
            widgets::field(ui, "Инвентарный код", &mut edit.inventory_code);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], "MAC", &mut edit.mac);
                widgets::field(&mut cols[1], "IP", &mut edit.ip);
            });
            widgets::form_footer(ui, "Сохранить", ButtonKind::Primary, true)
        });

        if action.cancel || should_close {
            return;
        }

        if action.save {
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

    fn note_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.note_edit.take() else {
            return;
        };

        let (action, should_close) = widgets::modal(ctx, "edit_note", 460.0, |ui| {
            widgets::modal_title(ui, "Редактирование заметки");
            ui.add_space(12.0);
            widgets::field_multiline(ui, "Сообщение", &mut edit.message, 6);
            widgets::form_footer(ui, "Сохранить", ButtonKind::Primary, true)
        });

        if action.cancel || should_close {
            return;
        }

        if action.save {
            let result = self
                .data
                .edit_note(edit.id, edit.message.clone(), Timestamp::now());

            if result.is_err() {
                self.note_edit = Some(edit);
            }

            self.report(result, "Заметка обновлена");
        } else {
            self.note_edit = Some(edit);
        }
    }

    fn delete_modal(&mut self, ctx: &egui::Context, target: DeleteTarget) {
        let (title, name) = match target {
            DeleteTarget::Student(id) => {
                let name = self
                    .data
                    .student_names()
                    .get(&id)
                    .copied()
                    .unwrap_or("студента")
                    .to_owned();
                ("Удалить студента", name)
            }
            DeleteTarget::Computer(id) => {
                let name = self
                    .data
                    .computer(id)
                    .map(|computer| computer.name.clone())
                    .unwrap_or_else(|| "компьютер".to_owned());
                ("Удалить компьютер", name)
            }
        };

        let palette = palette(ctx);
        let (action, should_close) = widgets::modal(ctx, "delete_confirm", 400.0, |ui| {
            widgets::modal_title(ui, title);
            ui.add_space(10.0);
            ui.label(
                RichText::new(format!(
                    "{name} будет удалён без возможности восстановления."
                ))
                .size(13.0)
                .color(palette.secondary),
            );
            widgets::form_footer(ui, "Удалить", ButtonKind::Danger, true)
        });

        if action.cancel || should_close {
            self.delete_target = None;
            return;
        }

        if action.save {
            let result = match target {
                DeleteTarget::Student(id) => self.data.delete_student(id),
                DeleteTarget::Computer(id) => self.data.delete_computer(id),
            };
            self.report(result, "Удалено");
            self.delete_target = None;
        }
    }

    fn draw_modals(&mut self, ctx: &egui::Context) {
        match self.create_form {
            Some(CreateForm::Student) => self.create_student_modal(ctx),
            Some(CreateForm::User) => self.create_user_modal(ctx),
            Some(CreateForm::Computer) => self.create_computer_modal(ctx),
            None => {}
        }

        if self.student_edit.is_some() {
            self.student_edit_modal(ctx);
        }

        if self.computer_edit.is_some() {
            self.computer_edit_modal(ctx);
        }

        if self.note_edit.is_some() {
            self.note_edit_modal(ctx);
        }

        if let Some(target) = self.delete_target {
            self.delete_modal(ctx, target);
        }
    }
}

impl eframe::App for ClassroomManager {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_header(ui);
        self.draw_status(ui);
        self.draw_body(ui);

        let ctx = ui.ctx().clone();
        self.draw_modals(&ctx);
        self.expire_message(&ctx);
    }
}

fn commit_or_rollback(data: &mut AppData, last_good: &mut AppData) -> Result<(), String> {
    match data.validate() {
        Ok(_) => {
            *last_good = data.clone();
            Ok(())
        }
        Err(error) => {
            *data = last_good.clone();
            Err(error)
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::student::Student;
    use crate::models::user::User;

    fn valid_data() -> AppData {
        let mut data = AppData::default();

        data.users
            .push(User::new(UserId::new(1), "Иван Иванов".into(), Role::Mentor).unwrap());

        data.students.push(
            Student::new(StudentId::new(10), UserId::new(1), "ИС-21".into(), vec![]).unwrap(),
        );

        data
    }

    #[test]
    fn valid_data_updates_last_good() {
        let mut data = valid_data();
        let mut last_good = AppData::default();

        commit_or_rollback(&mut data, &mut last_good).unwrap();

        assert_eq!(last_good.users.len(), 1);
        assert_eq!(last_good.students.len(), 1);
        assert_eq!(last_good.students[0].id, StudentId::new(10));
    }

    #[test]
    fn invalid_data_is_rolled_back() {
        let mut last_good = valid_data();
        let mut data = valid_data();

        data.students.push(
            Student::new(StudentId::new(10), UserId::new(1), "ИС-21".into(), vec![]).unwrap(),
        );

        let result = commit_or_rollback(&mut data, &mut last_good);

        assert!(result.is_err());
        assert_eq!(data.students.len(), last_good.students.len());
        assert_eq!(data.students[0].id, last_good.students[0].id);
        assert_eq!(data.users.len(), last_good.users.len());
    }
}
