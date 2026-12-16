mod tabs;
pub(crate) mod theme;
pub(crate) mod widgets;

use jiff::Timestamp;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui::{Align, Layout, Margin, RichText, Stroke};

use crate::i18n::{self, tr, trf};
use crate::models::StudentDetails;
use crate::models::note::MessageId;
use crate::models::student::TaskStatus;
use crate::models::{ComputerDetails, ComputerId, Role, StudentId, UserId};
use crate::settings::{Settings, ThemeSetting};
use crate::storage::session::Session;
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
    OfflineComputer(ComputerId),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CreateForm {
    Student,
    User,
    Computer,
}

#[derive(Default)]
struct Selection {
    selected_student: Option<StudentId>,
    selected_computer: Option<ComputerId>,
}

struct Filters {
    show_archived: bool,
    student_search: String,
    computer_search: String,
    notes_limit: usize,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            show_archived: false,
            student_search: String::new(),
            computer_search: String::new(),
            notes_limit: 50,
        }
    }
}

struct Forms {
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
}

impl Default for Forms {
    fn default() -> Self {
        Self {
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
        }
    }
}

#[derive(Default)]
struct Notifier {
    message: Option<String>,
    is_error: bool,
    at: Option<Instant>,
}

impl Notifier {
    fn set(&mut self, text: String, is_error: bool) {
        self.message = Some(text);
        self.is_error = is_error;
        self.at = Some(Instant::now());
    }

    fn expire(&mut self, ctx: &egui::Context) {
        let Some(at) = self.at else {
            return;
        };

        let lifetime = if self.is_error { 15 } else { 8 };

        if at.elapsed() >= Duration::from_secs(lifetime) {
            self.message = None;
            self.at = None;
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn current(&self) -> Option<(&str, bool)> {
        self.message
            .as_deref()
            .map(|message| (message, self.is_error))
    }
}

pub struct ClassroomManager {
    session: Session,
    settings: Settings,
    data_dir: PathBuf,
    notifier: Notifier,
    tab: Tab,
    selection: Selection,
    filters: Filters,
    forms: Forms,
}

impl ClassroomManager {
    pub fn new(session: Session, settings: Settings, data_dir: PathBuf) -> Self {
        let first_computer = session
            .data()
            .lab
            .computers
            .first()
            .map(|computer| computer.id);
        let notice = session.take_notice();

        Self {
            session,
            settings,
            data_dir,
            notifier: Notifier {
                message: notice,
                ..Notifier::default()
            },
            tab: Tab::default(),
            selection: Selection {
                selected_computer: first_computer,
                ..Selection::default()
            },
            filters: Filters::default(),
            forms: Forms::default(),
        }
    }

    fn report(&mut self, result: Result<(), String>, success: &str) {
        match result {
            Ok(()) => self.notifier.set(success.to_owned(), false),
            Err(error) => self.notifier.set(error, true),
        }

        let data = self.session.data();

        if self
            .selection
            .selected_student
            .is_some_and(|id| data.student(id).is_none())
        {
            self.selection.selected_student = None;
        }

        if self
            .selection
            .selected_computer
            .is_some_and(|id| data.computer(id).is_none())
        {
            self.selection.selected_computer = None;
        }
    }

    fn add_student(&mut self) -> Result<(), String> {
        self.session.change(|data| {
            data.add_student(
                self.forms.new_student_name.clone(),
                self.forms.new_student_group.clone(),
            )?;
            Ok(())
        })?;

        self.forms.new_student_name.clear();
        self.forms.new_student_group.clear();

        Ok(())
    }

    fn add_computer(&mut self) -> Result<(), String> {
        self.session.change(|data| {
            data.add_computer(
                self.forms.new_computer_name.clone(),
                self.forms.new_computer_room.clone(),
                self.forms.new_computer_seats,
            )?;
            Ok(())
        })?;

        self.forms.new_computer_name.clear();
        self.forms.new_computer_room.clear();
        self.forms.new_computer_seats = 1;

        Ok(())
    }

    fn add_user(&mut self) -> Result<(), String> {
        self.session.change(|data| {
            data.add_user(self.forms.new_user_name.clone(), self.forms.new_user_role)?;
            Ok(())
        })?;
        self.forms.new_user_name.clear();
        Ok(())
    }

    fn add_note(&mut self, recipient: UserId) -> Result<(), String> {
        self.session.change(|data| {
            data.add_note(recipient, self.forms.note_text.clone(), Timestamp::now())?;
            Ok(())
        })?;
        self.forms.note_text.clear();
        Ok(())
    }

    fn assign_to(&mut self, computer_id: ComputerId) -> Result<(), String> {
        let student = self
            .selection
            .selected_student
            .ok_or(tr("Студент не выбран"))?;
        self.session
            .change(|data| data.assign(student, computer_id, Timestamp::now()))
    }

    fn enqueue_selected(&mut self) -> Result<(), String> {
        let student = self
            .selection
            .selected_student
            .ok_or(tr("Студент не выбран"))?;
        self.session.change(|data| data.enqueue(student))
    }

    fn unassign_selected(&mut self) -> Result<(), String> {
        let student = self
            .selection
            .selected_student
            .ok_or(tr("Студент не выбран"))?;
        self.session
            .change(|data| data.unassign(student, Timestamp::now()))
    }

    fn unassign_from(
        &mut self,
        computer_id: ComputerId,
        student_id: StudentId,
    ) -> Result<(), String> {
        self.session
            .change(|data| data.unassign_from(computer_id, student_id, Timestamp::now()))
    }

    fn dequeue_selected(&mut self) -> Result<(), String> {
        let student = self
            .selection
            .selected_student
            .ok_or(tr("Студент не выбран"))?;
        self.session.change(|data| data.dequeue(student))
    }

    fn start_computer_edit(&mut self, id: ComputerId) {
        let Some(computer) = self.session.data().computer(id) else {
            return;
        };

        self.forms.computer_edit = Some(ComputerEdit {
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
        let data = self.session.data();
        let Some(student) = data.student(id) else {
            return;
        };
        let Some(user) = data
            .roster
            .users
            .iter()
            .find(|user| user.id == student.user_id)
        else {
            return;
        };

        let task = student.task.as_ref();

        self.forms.student_edit = Some(StudentEdit {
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
        self.forms.note_edit = Some(NoteEdit { id, message });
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
        let data = self.session.data();
        let active_computers = data
            .lab
            .computers
            .iter()
            .filter(|computer| !computer.is_archived())
            .count();
        let active_students = data
            .roster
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
                        (Tab::Main, tr("Главное")),
                        (Tab::Students, tr("Студенты")),
                        (Tab::Queue, tr("Очередь")),
                        (Tab::Computers, tr("Компьютеры")),
                    ] {
                        if widgets::tab_button(ui, self.tab == tab, label).clicked() {
                            self.tab = tab;
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (icon, label, next) = match self.settings.theme {
                            ThemeSetting::System => (
                                widgets::Icon::Contrast,
                                tr("Тема: авто"),
                                ThemeSetting::Dark,
                            ),
                            ThemeSetting::Dark => {
                                (widgets::Icon::Moon, tr("Тема: тёмная"), ThemeSetting::Light)
                            }
                            ThemeSetting::Light => (
                                widgets::Icon::Sun,
                                tr("Тема: светлая"),
                                ThemeSetting::System,
                            ),
                        };

                        if widgets::icon_button(ui, icon, label).clicked() {
                            self.settings.theme = next;
                            ui.ctx().set_theme(next);
                            if let Err(error) = self.settings.save(&self.data_dir) {
                                self.notifier.set(error, true);
                            }
                        }

                        let (code, next) = match i18n::language() {
                            i18n::Lang::Ru => ("RU", i18n::Lang::En),
                            i18n::Lang::En => ("EN", i18n::Lang::Ru),
                        };

                        if widgets::small_button(ui, code, ButtonKind::Quiet, true)
                            .on_hover_text(tr("Сменить язык"))
                            .clicked()
                        {
                            i18n::set_language(next);
                            self.settings.language = next.code().to_owned();

                            if let Err(error) = self.settings.save(&self.data_dir) {
                                self.notifier.set(error, true);
                            }

                            ui.ctx().request_repaint();
                        }

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(trf(
                                "{0} ПК · {1} студентов · {2} в очереди",
                                &[
                                    &active_computers.to_string(),
                                    &active_students.to_string(),
                                    &data.queue.len().to_string(),
                                ],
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
        let location = self.session.location();
        let file_name = Path::new(&location)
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
                    if let Some((message, is_error)) = self.notifier.current() {
                        let color = if is_error { palette.red } else { palette.green };
                        widgets::status_line(ui, color, message);
                    } else if let Some(error) = self.session.read_only() {
                        widgets::status_line(ui, palette.red, error);
                    } else if self.session.is_dirty() {
                        widgets::status_line(
                            ui,
                            palette.amber,
                            tr("Изменения не сохранены на диск"),
                        );
                    } else {
                        widgets::status_line(ui, palette.green, tr("Готово"));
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

    fn draw_banner(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let read_only = self.session.read_only().map(str::to_owned);

        let (color, text) = if let Some(reason) = read_only {
            (palette.red, trf("Режим только чтения: {0}", &[&reason]))
        } else if self.session.is_dirty() {
            (
                palette.amber,
                tr("Изменения не сохранены на диск").to_owned(),
            )
        } else {
            return;
        };

        let response = egui::Panel::top("state_banner")
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(widgets::blend(palette.card, color, 0.12))
                    .inner_margin(Margin {
                        left: 20,
                        right: 20,
                        top: 8,
                        bottom: 8,
                    }),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    widgets::status_line(ui, color, &text);

                    if self.session.is_dirty() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::small_button(
                                ui,
                                tr("Повторить"),
                                ButtonKind::Secondary,
                                true,
                            )
                            .clicked()
                            {
                                let result = self.session.flush();
                                self.report(result, tr("Изменения сохранены"));
                            }
                        });
                    }
                });
            });

        ui.painter().hline(
            response.response.rect.x_range(),
            response.response.rect.bottom() - 0.5,
            Stroke::new(1.0, palette.hairline),
        );
    }

    fn draw_body(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        self.draw_banner(ui);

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
            widgets::modal_title(ui, tr("Новый студент"));
            ui.add_space(12.0);
            widgets::field(ui, tr("ФИО"), &mut self.forms.new_student_name);
            ui.add_space(8.0);
            widgets::field(ui, tr("Группа"), &mut self.forms.new_student_group);
            ui.add_space(2.0);
            ui.label(
                RichText::new(tr("Студент появится в списке как отсутствующий."))
                    .size(12.0)
                    .color(palette.muted),
            );

            let can_add = !self.forms.new_student_name.trim().is_empty()
                && !self.forms.new_student_group.trim().is_empty();
            widgets::form_footer(ui, tr("Добавить"), ButtonKind::Primary, can_add)
        });

        if action.cancel || should_close {
            self.forms.create_form = None;
            return;
        }

        if action.save {
            let result = self.add_student();
            let saved = result.is_ok();
            self.report(result, tr("Студент добавлен"));
            if saved {
                self.forms.create_form = None;
            }
        }
    }

    fn create_user_modal(&mut self, ctx: &egui::Context) {
        let palette = palette(ctx);
        let (action, should_close) = widgets::modal(ctx, "create_user", 380.0, |ui| {
            widgets::modal_title(ui, tr("Новый пользователь"));
            ui.add_space(12.0);
            widgets::field(ui, tr("ФИО"), &mut self.forms.new_user_name);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new(tr("Роль")).size(12.0).color(palette.muted));
                egui::ComboBox::from_id_salt("new_user_role")
                    .width(ui.available_width())
                    .selected_text(role_label(self.forms.new_user_role))
                    .show_ui(ui, |ui| {
                        for role in [Role::Mentor, Role::Supervisor, Role::Admin] {
                            ui.selectable_value(
                                &mut self.forms.new_user_role,
                                role,
                                role_label(role),
                            );
                        }
                    });
            });

            let can_add = !self.forms.new_user_name.trim().is_empty();
            widgets::form_footer(ui, tr("Добавить"), ButtonKind::Primary, can_add)
        });

        if action.cancel || should_close {
            self.forms.create_form = None;
            return;
        }

        if action.save {
            let result = self.add_user();
            let saved = result.is_ok();
            self.report(result, tr("Пользователь добавлен"));
            if saved {
                self.forms.create_form = None;
            }
        }
    }

    fn create_computer_modal(&mut self, ctx: &egui::Context) {
        let palette = palette(ctx);
        let (action, should_close) = widgets::modal(ctx, "create_computer", 420.0, |ui| {
            widgets::modal_title(ui, tr("Новый компьютер"));
            ui.add_space(12.0);
            widgets::field(ui, tr("Имя компьютера"), &mut self.forms.new_computer_name);
            ui.add_space(8.0);
            widgets::field(ui, tr("Номер аудитории"), &mut self.forms.new_computer_room);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(
                    RichText::new(tr("Количество мест"))
                        .size(12.0)
                        .color(palette.muted),
                );
                ui.add(egui::DragValue::new(&mut self.forms.new_computer_seats).range(1..=99));
            });

            let can_add = !self.forms.new_computer_name.trim().is_empty()
                && !self.forms.new_computer_room.trim().is_empty()
                && self.forms.new_computer_seats > 0;
            widgets::form_footer(ui, tr("Добавить"), ButtonKind::Primary, can_add)
        });

        if action.cancel || should_close {
            self.forms.create_form = None;
            return;
        }

        if action.save {
            let result = self.add_computer();
            let saved = result.is_ok();
            self.report(result, tr("Компьютер добавлен"));
            if saved {
                self.forms.create_form = None;
            }
        }
    }

    fn student_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.forms.student_edit.take() else {
            return;
        };
        let palette = palette(ctx);

        let (action, should_close) = widgets::modal(ctx, "edit_student", 540.0, |ui| {
            widgets::modal_title(ui, tr("Редактирование студента"));
            ui.add_space(12.0);
            widgets::field(ui, tr("ФИО"), &mut edit.name);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], tr("Группа"), &mut edit.group);
                widgets::field(&mut cols[1], "Email", &mut edit.email);
            });
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], tr("Телефон"), &mut edit.phone);
                cols[1].vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(
                        RichText::new(tr("Статус задания"))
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
            widgets::field(ui, tr("Задание"), &mut edit.task_title);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(
                    &mut cols[0],
                    tr("Дедлайн, ГГГГ-ММ-ДД"),
                    &mut edit.task_deadline,
                );
                widgets::field(&mut cols[1], tr("Ссылка на задание"), &mut edit.task_url);
            });
            ui.add_space(8.0);
            widgets::field_multiline(
                ui,
                tr("Репозитории, по одному в строке"),
                &mut edit.repositories,
                3,
            );
            widgets::form_footer(ui, tr("Сохранить"), ButtonKind::Primary, true)
        });

        if action.cancel || should_close {
            return;
        }

        if action.save {
            let result = self.session.change(|data| {
                data.update_student(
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
                )
            });

            if result.is_err() {
                self.forms.student_edit = Some(edit);
            }

            self.report(result, tr("Студент обновлён"));
        } else {
            self.forms.student_edit = Some(edit);
        }
    }

    fn computer_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.forms.computer_edit.take() else {
            return;
        };

        let (action, should_close) = widgets::modal(ctx, "edit_computer", 480.0, |ui| {
            widgets::modal_title(ui, tr("Редактирование компьютера"));
            ui.add_space(12.0);
            widgets::field(ui, tr("Имя"), &mut edit.name);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], tr("Аудитория"), &mut edit.room);
                cols[1].vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(
                        RichText::new(tr("Мест"))
                            .size(12.0)
                            .color(palette(ctx).muted),
                    );
                    ui.add(egui::DragValue::new(&mut edit.seats).range(1..=99));
                });
            });
            ui.add_space(8.0);
            widgets::field(ui, tr("Описание"), &mut edit.description);
            ui.add_space(8.0);
            widgets::field(ui, tr("Инвентарный код"), &mut edit.inventory_code);
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                widgets::field(&mut cols[0], "MAC", &mut edit.mac);
                widgets::field(&mut cols[1], "IP", &mut edit.ip);
            });
            widgets::form_footer(ui, tr("Сохранить"), ButtonKind::Primary, true)
        });

        if action.cancel || should_close {
            return;
        }

        if action.save {
            let result = self.session.change(|data| {
                data.update_computer(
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
                )
            });

            if result.is_err() {
                self.forms.computer_edit = Some(edit);
            }

            self.report(result, tr("Компьютер обновлён"));
        } else {
            self.forms.computer_edit = Some(edit);
        }
    }

    fn note_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.forms.note_edit.take() else {
            return;
        };

        let (action, should_close) = widgets::modal(ctx, "edit_note", 460.0, |ui| {
            widgets::modal_title(ui, tr("Редактирование заметки"));
            ui.add_space(12.0);
            widgets::field_multiline(ui, tr("Сообщение"), &mut edit.message, 6);
            widgets::form_footer(ui, tr("Сохранить"), ButtonKind::Primary, true)
        });

        if action.cancel || should_close {
            return;
        }

        if action.save {
            let result = self
                .session
                .change(|data| data.edit_note(edit.id, edit.message.clone(), Timestamp::now()));

            if result.is_err() {
                self.forms.note_edit = Some(edit);
            }

            self.report(result, tr("Заметка обновлена"));
        } else {
            self.forms.note_edit = Some(edit);
        }
    }

    fn delete_modal(&mut self, ctx: &egui::Context, target: DeleteTarget) {
        let (title, message, save_label, save_kind) = match target {
            DeleteTarget::Student(id) => {
                let name = self
                    .session
                    .data()
                    .student_names()
                    .get(&id)
                    .copied()
                    .unwrap_or_else(|| tr("студента"))
                    .to_owned();
                let message = trf("{0} будет удалён без возможности восстановления.", &[&name]);
                (
                    tr("Удалить студента"),
                    message,
                    tr("Удалить"),
                    ButtonKind::Danger,
                )
            }
            DeleteTarget::Computer(id) => {
                let name = self
                    .session
                    .data()
                    .computer(id)
                    .map(|computer| computer.name.clone())
                    .unwrap_or_else(|| tr("компьютер").to_owned());
                let message = trf("{0} будет удалён без возможности восстановления.", &[&name]);
                (
                    tr("Удалить компьютер"),
                    message,
                    tr("Удалить"),
                    ButtonKind::Danger,
                )
            }
            DeleteTarget::OfflineComputer(id) => {
                let seated = self
                    .session
                    .data()
                    .computer(id)
                    .map_or(0, |computer| computer.students().len());
                let message = trf("{0} студентов вернутся в очередь", &[&seated.to_string()]);
                (
                    tr("Выключить компьютер"),
                    message,
                    tr("Выключить"),
                    ButtonKind::Secondary,
                )
            }
        };

        let palette = palette(ctx);
        let (action, should_close) = widgets::modal(ctx, "delete_confirm", 400.0, |ui| {
            widgets::modal_title(ui, title);
            ui.add_space(10.0);
            ui.label(RichText::new(message).size(13.0).color(palette.secondary));
            widgets::form_footer(ui, save_label, save_kind, true)
        });

        if action.cancel || should_close {
            self.forms.delete_target = None;
            return;
        }

        if action.save {
            let result = self.session.change(|data| match target {
                DeleteTarget::Student(id) => data.delete_student(id),
                DeleteTarget::Computer(id) => data.delete_computer(id),
                DeleteTarget::OfflineComputer(id) => data.toggle_computer(id, Timestamp::now()),
            });
            let success = match target {
                DeleteTarget::OfflineComputer(_) => tr("Состояние компьютера изменено"),
                DeleteTarget::Student(_) | DeleteTarget::Computer(_) => tr("Удалено"),
            };
            self.report(result, success);
            self.forms.delete_target = None;
        }
    }

    fn draw_modals(&mut self, ctx: &egui::Context) {
        match self.forms.create_form {
            Some(CreateForm::Student) => self.create_student_modal(ctx),
            Some(CreateForm::User) => self.create_user_modal(ctx),
            Some(CreateForm::Computer) => self.create_computer_modal(ctx),
            None => {}
        }

        if self.forms.student_edit.is_some() {
            self.student_edit_modal(ctx);
        }

        if self.forms.computer_edit.is_some() {
            self.computer_edit_modal(ctx);
        }

        if self.forms.note_edit.is_some() {
            self.note_edit_modal(ctx);
        }

        if let Some(target) = self.forms.delete_target {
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
        self.notifier.expire(&ctx);
    }

    fn on_exit(&mut self, _gl: std::option::Option<&eframe::glow::Context>) {
        let _ = self.session.flush();
    }
}

fn role_label(role: Role) -> &'static str {
    match role {
        Role::Admin => tr("Администратор"),
        Role::Supervisor => tr("Руководитель"),
        Role::Mentor => tr("Ментор"),
        Role::Student => tr("Студент"),
    }
}
