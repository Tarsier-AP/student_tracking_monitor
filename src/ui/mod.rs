mod modals;
mod settings_dialog;
mod tabs;
pub(crate) mod theme;
pub(crate) mod widgets;

use jiff::Timestamp;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui::{Align, Layout, Margin, RichText, Stroke};

use crate::i18n::{tr, trf};
use crate::models::note::MessageId;
use crate::models::student::{StudentStatus, TaskStatus};
use crate::models::{ComputerId, Role, StudentId, UserId};
use crate::settings::{LoadedSettings, Settings, SettingsLoadWarning, ThemeSetting};
use crate::storage::session::Session;
use settings_dialog::SettingsDialog;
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
    show_archived_users: bool,
    show_users: bool,
    student_search: String,
    student_status: Option<StudentStatus>,
    in_class_only: bool,
    computer_search: String,
    notes_limit: usize,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            show_archived: false,
            show_archived_users: false,
            show_users: false,
            student_search: String::new(),
            student_status: None,
            in_class_only: false,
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
    settings: Option<SettingsDialog>,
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
            settings: None,
        }
    }
}

#[derive(Default)]
struct Notifier {
    message: Option<String>,
    is_error: bool,
    at: Option<Instant>,
}

#[derive(Default)]
struct ClosePrompt {
    error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClosePromptAction {
    Cancel,
    Retry,
    Discard,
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
    settings_warning: Option<SettingsLoadWarning>,
    settings_save_error: Option<String>,
    tab: Tab,
    selection: Selection,
    filters: Filters,
    forms: Forms,
    close_prompt: Option<ClosePrompt>,
    discard_close: bool,
}

impl ClassroomManager {
    pub fn new(mut session: Session, loaded: LoadedSettings, data_dir: PathBuf) -> Self {
        let LoadedSettings {
            settings,
            warning: settings_warning,
        } = loaded;
        let first_computer = session
            .data()
            .lab()
            .computers()
            .first()
            .map(|computer| computer.id);
        let mut notifier = Notifier::default();

        if let Some(notice) = session.take_notice() {
            notifier.message = Some(notice);
            notifier.is_error = true;
        }

        if let Some(warning) = &settings_warning {
            let warning = warning.message();
            let message = match notifier.message.take() {
                Some(notice) => format!("{notice} {warning}"),
                None => warning,
            };
            notifier.set(message, true);
        }

        Self {
            session,
            settings,
            data_dir,
            notifier,
            settings_warning,
            settings_save_error: None,
            tab: Tab::default(),
            selection: Selection {
                selected_computer: first_computer,
                ..Selection::default()
            },
            filters: Filters::default(),
            forms: Forms::default(),
            close_prompt: None,
            discard_close: false,
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let close_requested = ctx.input(|input| input.viewport().close_requested());

        if self.intercept_close_request(close_requested) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    fn intercept_close_request(&mut self, close_requested: bool) -> bool {
        if !close_requested {
            return false;
        }

        if self.discard_close {
            self.discard_close = false;
            return false;
        }

        if !self.session.is_dirty() {
            return false;
        }

        self.close_prompt.get_or_insert_default();
        true
    }

    fn retry_close_save(&mut self) -> Result<(), String> {
        match self.session.flush() {
            Ok(()) => {
                self.close_prompt = None;
                Ok(())
            }
            Err(error) => {
                if let Some(prompt) = &mut self.close_prompt {
                    prompt.error = Some(error.clone());
                }
                self.notifier.set(error.clone(), true);
                Err(error)
            }
        }
    }

    fn cancel_close(&mut self) {
        self.close_prompt = None;
    }

    fn discard_and_close(&mut self) {
        self.close_prompt = None;
        self.discard_close = true;
    }

    fn apply_close_prompt_action(
        &mut self,
        ctx: &egui::Context,
        action: Option<ClosePromptAction>,
    ) {
        match action {
            Some(ClosePromptAction::Cancel) => self.cancel_close(),
            #[allow(clippy::collapsible_match)]
            Some(ClosePromptAction::Retry) => {
                if self.retry_close_save().is_ok() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Some(ClosePromptAction::Discard) => {
                self.discard_and_close();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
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
            name: computer.name().to_owned(),
            room: computer.room().to_owned(),
            seats: computer.max_student(),
            description: computer.description().unwrap_or_default().to_owned(),
            inventory_code: computer.inventory_code().unwrap_or_default().to_owned(),
            mac: computer.mac().unwrap_or_default().to_owned(),
            ip: computer.ip().unwrap_or_default().to_owned(),
        });
    }

    fn start_student_edit(&mut self, id: StudentId) {
        let data = self.session.data();
        let Some(student) = data.student(id) else {
            return;
        };
        let Some(user) = data
            .roster()
            .users()
            .iter()
            .find(|user| user.id == student.user_id)
        else {
            return;
        };

        let task = student.task();

        self.forms.student_edit = Some(StudentEdit {
            id,
            name: user.full_name.clone(),
            group: student.group().to_owned(),
            email: user.email.clone().unwrap_or_default(),
            phone: user.phone.clone().unwrap_or_default(),
            task_title: task.map(|task| task.title.clone()).unwrap_or_default(),
            task_status: task.map_or(TaskStatus::NotStarted, |task| task.status),
            task_deadline: task
                .and_then(|task| task.deadline)
                .map(|deadline| deadline.strftime("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            task_url: task
                .and_then(|task| task.redmine_url.as_deref())
                .map(ToString::to_string)
                .unwrap_or_default(),
            repositories: student
                .repositories()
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
        let active_computers = self
            .session
            .data()
            .lab()
            .computers()
            .iter()
            .filter(|computer| !computer.is_archived())
            .count();
        let active_students = self
            .session
            .data()
            .roster()
            .students()
            .iter()
            .filter(|student| !student.is_archived())
            .count();
        let queued = self.session.data().queue().len();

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

                    self.draw_header_tabs(ui);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.draw_header_controls(
                            ui,
                            palette,
                            active_computers,
                            active_students,
                            queued,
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

    fn draw_header_tabs(&mut self, ui: &mut egui::Ui) {
        for (tab, label) in [
            (Tab::Main, tr("Главное")),
            (Tab::Students, tr("Студенты")),
            (Tab::Queue, tr("Очередь")),
            (Tab::Computers, tr("Компьютеры")),
        ] {
            if widgets::tab_button(ui, self.tab == tab, label).clicked() {
                self.tab = tab;
                self.filters.show_users = false;
            }
        }
    }

    fn draw_header_controls(
        &mut self,
        ui: &mut egui::Ui,
        palette: theme::Palette,
        active_computers: usize,
        active_students: usize,
        queued: usize,
    ) {
        self.draw_header_theme_button(ui);
        self.draw_header_settings_button(ui);

        ui.add_space(12.0);
        ui.label(
            RichText::new(trf(
                "{0} ПК · {1} студентов · {2} в очереди",
                &[
                    &active_computers.to_string(),
                    &active_students.to_string(),
                    &queued.to_string(),
                ],
            ))
            .size(12.0)
            .color(palette.secondary),
        );
    }

    fn draw_header_theme_button(&mut self, ui: &mut egui::Ui) {
        let (icon, label, next) = match self.settings.theme {
            ThemeSetting::System => (
                widgets::Icon::Contrast,
                tr("Тема: авто"),
                ThemeSetting::Dark,
            ),
            ThemeSetting::Dark => (widgets::Icon::Moon, tr("Тема: тёмная"), ThemeSetting::Light),
            ThemeSetting::Light => (
                widgets::Icon::Sun,
                tr("Тема: светлая"),
                ThemeSetting::System,
            ),
        };

        if widgets::icon_button(ui, icon, label).clicked() {
            self.settings.theme = next;
            ui.ctx().set_theme(next);
            self.persist_settings(ui.ctx());
        }
    }

    fn draw_header_settings_button(&mut self, ui: &mut egui::Ui) {
        if widgets::icon_button(ui, widgets::Icon::Gear, tr("Настройки")).clicked() {
            self.forms.settings = Some(SettingsDialog::new());
        }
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
                    } else if self.settings_save_error.is_some() {
                        widgets::status_line(ui, palette.red, tr("Изменения не сохранены на диск"));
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

        enum Banner {
            ReadOnly(String),
            SettingsError(String),
            SettingsWarning(String),
            Dirty,
        }

        let banner = if let Some(warning) = &self.settings_warning {
            let warning_message = warning.message();
            let message = match &self.settings_save_error {
                Some(error) if error.as_str() != warning_message.as_str() => {
                    format!("{warning_message} {error}")
                }
                _ => warning_message,
            };
            Banner::SettingsWarning(message)
        } else if let Some(error) = self.settings_save_error.clone() {
            Banner::SettingsError(error)
        } else if let Some(reason) = read_only {
            Banner::ReadOnly(reason)
        } else if self.session.is_dirty() {
            Banner::Dirty
        } else {
            return;
        };

        let (color, text) = match &banner {
            Banner::ReadOnly(reason) => (
                palette.red,
                trf("Режим только чтения: {0}", &[reason.as_str()]),
            ),
            Banner::SettingsError(error) => (palette.red, error.clone()),
            Banner::SettingsWarning(warning) => (palette.red, warning.clone()),
            Banner::Dirty => (
                palette.amber,
                tr("Изменения не сохранены на диск").to_owned(),
            ),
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

                    match &banner {
                        Banner::SettingsError(_) => {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::small_button(
                                    ui,
                                    tr("Повторить"),
                                    ButtonKind::Secondary,
                                    true,
                                )
                                .clicked()
                                {
                                    self.persist_settings(ui.ctx());
                                }
                            });
                        }
                        Banner::SettingsWarning(_) => {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::small_button(
                                    ui,
                                    tr("Настройки"),
                                    ButtonKind::Secondary,
                                    true,
                                )
                                .clicked()
                                {
                                    self.forms.settings = Some(SettingsDialog::new());
                                }
                            });
                        }
                        _ => {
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
                        }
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
                if self.filters.show_users {
                    egui::CentralPanel::default()
                        .frame(Self::central_frame(palette))
                        .show(ui, |ui| self.draw_students(ui));
                } else {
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
}

impl eframe::App for ClassroomManager {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_close_request(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if theme::begin_frame(ui.ctx()) {
            let style = ui.ctx().global_style();
            ui.set_style(style);
        }

        self.draw_header(ui);
        self.draw_status(ui);
        self.draw_body(ui);

        let ctx = ui.ctx().clone();
        self.draw_modals(&ctx);
        self.notifier.expire(&ctx);
        theme::end_frame(&ctx);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::data::AppData;
    use crate::storage::store::MemoryStore;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "classroom_manager_ui_settings_{name}_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&path).unwrap();
        path
    }

    fn manager(store: MemoryStore) -> ClassroomManager {
        let session = Session::open(Box::new(store));
        ClassroomManager::new(
            session,
            LoadedSettings {
                settings: Settings::default(),
                warning: None,
            },
            PathBuf::from("."),
        )
    }

    fn dirty_manager() -> (ClassroomManager, MemoryStore) {
        let store = MemoryStore::new(AppData::default());
        store.set_fail_saves(true);
        let mut manager = manager(store.clone());

        let result = manager.session.change(|data| {
            data.add_user(String::from("Иван Иванов"), Role::Mentor)?;
            Ok(())
        });

        assert!(result.is_err());
        assert!(manager.session.is_dirty());
        assert_eq!(manager.session.data().roster().users().len(), 1);
        assert_eq!(store.stored_data().roster().users().len(), 0);

        (manager, store)
    }

    fn close_request_commands(
        manager: &mut ClassroomManager,
        ctx: &egui::Context,
    ) -> Vec<egui::ViewportCommand> {
        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .expect("root viewport")
            .events
            .push(egui::ViewportEvent::Close);

        let mut output = ctx.run_logic(&input, |ctx| manager.handle_close_request(ctx));
        output
            .viewport_commands
            .remove(&egui::ViewportId::ROOT)
            .unwrap_or_default()
    }

    fn action_commands(
        manager: &mut ClassroomManager,
        ctx: &egui::Context,
        action: ClosePromptAction,
    ) -> Vec<egui::ViewportCommand> {
        let input = egui::RawInput::default();
        let mut output = ctx.run_logic(&input, |ctx| {
            manager.apply_close_prompt_action(ctx, Some(action));
        });
        output
            .viewport_commands
            .remove(&egui::ViewportId::ROOT)
            .unwrap_or_default()
    }

    #[test]
    fn close_with_clean_session_is_not_intercepted() {
        let store = MemoryStore::new(AppData::default());
        let mut manager = manager(store);
        let ctx = egui::Context::default();

        assert!(!manager.session.is_dirty());
        assert!(!manager.intercept_close_request(true));
        assert!(manager.close_prompt.is_none());

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn close_with_read_only_session_is_not_intercepted() {
        let store = MemoryStore::default();
        store.set_fail_load(true);
        let mut manager = manager(store);
        let ctx = egui::Context::default();

        assert!(manager.session.read_only().is_some());
        assert!(!manager.session.is_dirty());
        assert!(!manager.intercept_close_request(true));
        assert!(manager.close_prompt.is_none());

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn close_with_dirty_session_waits_for_successful_retry() {
        let (mut manager, store) = dirty_manager();
        let ctx = egui::Context::default();

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(manager.close_prompt.is_some());
        assert!(manager.session.is_dirty());

        store.set_fail_saves(false);
        let commands = action_commands(&mut manager, &ctx, ClosePromptAction::Retry);

        assert!(commands.contains(&egui::ViewportCommand::Close));
        assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(!manager.session.is_dirty());
        assert!(manager.close_prompt.is_none());
        assert_eq!(store.stored_data().roster().users().len(), 1);

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn failed_retry_keeps_changes_and_blocks_close() {
        let (mut manager, store) = dirty_manager();
        let ctx = egui::Context::default();

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));

        let commands = action_commands(&mut manager, &ctx, ClosePromptAction::Retry);

        assert!(!commands.contains(&egui::ViewportCommand::Close));
        assert!(manager.session.is_dirty());
        assert!(manager.close_prompt.is_some());
        assert!(manager.close_prompt.as_ref().unwrap().error.is_some());
        assert_eq!(manager.session.data().roster().users().len(), 1);
        assert_eq!(store.stored_data().roster().users().len(), 0);

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn cancel_close_preserves_dirty_changes() {
        let (mut manager, store) = dirty_manager();
        let ctx = egui::Context::default();

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));

        let commands = action_commands(&mut manager, &ctx, ClosePromptAction::Cancel);

        assert!(!commands.contains(&egui::ViewportCommand::Close));
        assert!(manager.close_prompt.is_none());
        assert!(manager.session.is_dirty());
        assert_eq!(manager.session.data().roster().users().len(), 1);
        assert_eq!(store.stored_data().roster().users().len(), 0);

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn failed_settings_save_is_visible_and_retryable() {
        let root = temp_dir("save_retry");
        let data_dir = root.join("data");
        fs::write(&data_dir, "block").unwrap();
        let session = Session::open(Box::new(MemoryStore::new(AppData::default())));
        let mut manager = ClassroomManager::new(
            session,
            LoadedSettings {
                settings: Settings::default(),
                warning: None,
            },
            data_dir.clone(),
        );
        let ctx = egui::Context::default();

        manager.settings.theme = ThemeSetting::Dark;
        manager.persist_settings(&ctx);

        assert!(manager.settings_save_error.is_some());
        assert!(manager.settings_warning.is_none());
        assert!(
            manager
                .notifier
                .current()
                .is_some_and(|(_, is_error)| is_error)
        );
        assert!(!data_dir.join("settings.json").exists());

        fs::remove_file(&data_dir).unwrap();
        manager.persist_settings(&ctx);

        assert!(manager.settings_save_error.is_none());
        assert!(manager.settings_warning.is_none());
        assert!(
            manager
                .notifier
                .current()
                .is_some_and(|(_, is_error)| !is_error)
        );
        let loaded = Settings::load(&data_dir);
        assert!(loaded.warning.is_none());
        assert_eq!(loaded.settings.theme, ThemeSetting::Dark);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_settings_are_blocked_until_explicit_recovery() {
        let root = temp_dir("corrupt_recovery");
        let path = root.join("settings.json");
        fs::write(&path, "{ not json").unwrap();
        let loaded = Settings::load(&root);
        let session = Session::open(Box::new(MemoryStore::new(AppData::default())));
        let mut manager = ClassroomManager::new(session, loaded, root.clone());
        let ctx = egui::Context::default();

        assert!(manager.settings_warning.is_some());
        assert!(
            manager
                .notifier
                .current()
                .is_some_and(|(_, is_error)| is_error)
        );

        manager.settings.theme = ThemeSetting::Dark;
        manager.persist_settings(&ctx);

        assert!(manager.settings_save_error.is_some());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");

        manager.recover_settings(&ctx);

        assert!(manager.settings_warning.is_none());
        assert!(manager.settings_save_error.is_none());
        assert_eq!(
            fs::read_to_string(root.join("settings.json.bak")).unwrap(),
            "{ not json"
        );
        let reloaded = Settings::load(&root);
        assert!(reloaded.warning.is_none());
        assert_eq!(reloaded.settings.theme, ThemeSetting::Dark);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corruption_found_during_save_enters_recovery() {
        let root = temp_dir("save_time_corrupt");
        let path = root.join("settings.json");
        let session = Session::open(Box::new(MemoryStore::new(AppData::default())));
        let mut manager = ClassroomManager::new(
            session,
            LoadedSettings {
                settings: Settings {
                    theme: ThemeSetting::Dark,
                    ..Settings::default()
                },
                warning: None,
            },
            root.clone(),
        );
        let ctx = egui::Context::default();

        fs::write(&path, "{ not json").unwrap();
        manager.persist_settings(&ctx);

        assert!(manager.settings_warning.is_some());
        assert!(manager.settings_save_error.is_some());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");

        manager.recover_settings(&ctx);

        assert!(manager.settings_warning.is_none());
        assert!(manager.settings_save_error.is_none());
        assert_eq!(
            fs::read_to_string(root.join("settings.json.bak")).unwrap(),
            "{ not json"
        );
        let reloaded = Settings::load(&root);
        assert!(reloaded.warning.is_none());
        assert_eq!(reloaded.settings.theme, ThemeSetting::Dark);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn explicit_discard_is_the_only_dirty_close_without_save() {
        let (mut manager, store) = dirty_manager();
        let ctx = egui::Context::default();

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));

        let commands = action_commands(&mut manager, &ctx, ClosePromptAction::Discard);
        assert!(commands.contains(&egui::ViewportCommand::Close));
        assert!(manager.discard_close);
        assert!(manager.close_prompt.is_none());

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(!manager.discard_close);

        let commands = close_request_commands(&mut manager, &ctx);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(manager.close_prompt.is_some());

        store.set_fail_saves(false);
        <ClassroomManager as eframe::App>::on_exit(&mut manager, None);

        assert!(manager.session.is_dirty());
        assert_eq!(store.stored_data().roster().users().len(), 0);
    }

    fn manager_with_student() -> (ClassroomManager, StudentId) {
        let mut manager = manager(MemoryStore::new(AppData::default()));
        manager
            .session
            .change(|data| {
                data.add_student(String::from("Иван Иванов"), String::from("ИС-21"))?;
                Ok(())
            })
            .unwrap();
        let id = manager.session.data().roster().students()[0].id;
        (manager, id)
    }

    fn manager_with_computer() -> (ClassroomManager, ComputerId) {
        let mut manager = manager(MemoryStore::new(AppData::default()));
        manager
            .session
            .change(|data| {
                data.add_computer(String::from("PC-01"), String::from("101"), 2)?;
                Ok(())
            })
            .unwrap();
        let id = manager.session.data().lab().computers()[0].id;
        (manager, id)
    }

    #[test]
    fn deleted_student_selection_is_cleared() {
        let (mut manager, id) = manager_with_student();
        manager.selection.selected_student = Some(id);

        let result = manager.session.change(|data| data.delete_student(id));
        manager.report(result, tr("Удалено"));

        assert_eq!(manager.selection.selected_student, None);
    }

    #[test]
    fn archived_student_selection_is_preserved() {
        let (mut manager, id) = manager_with_student();
        manager.selection.selected_student = Some(id);

        let result = manager.session.change(|data| data.archive_student(id));
        manager.report(result, tr("Студент в архиве"));

        assert_eq!(manager.selection.selected_student, Some(id));
    }

    #[test]
    fn deleted_computer_selection_is_cleared() {
        let (mut manager, id) = manager_with_computer();
        manager.selection.selected_computer = Some(id);

        let result = manager.session.change(|data| data.delete_computer(id));
        manager.report(result, tr("Удалено"));

        assert_eq!(manager.selection.selected_computer, None);
    }

    #[test]
    fn archived_computer_selection_is_preserved() {
        let (mut manager, id) = manager_with_computer();
        manager.selection.selected_computer = Some(id);

        let result = manager.session.change(|data| data.archive_computer(id));
        manager.report(result, tr("Компьютер в архиве"));

        assert_eq!(manager.selection.selected_computer, Some(id));
    }
}
