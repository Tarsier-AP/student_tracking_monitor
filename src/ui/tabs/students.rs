use super::matches_search;

use eframe::egui;
use eframe::egui::RichText;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use std::collections::HashMap;

use crate::i18n::{tr, trf};
use crate::models::student::{StudentStatus, TaskStatus};
use crate::models::{PresenceStatus, Role, StudentId, UserId};
use crate::storage::data::AppData;
use crate::ui::theme::{Palette, palette};
use crate::ui::widgets::{self, ButtonKind};
use crate::ui::{ClassroomManager, CreateForm, Filters, role_label};

struct StudentView {
    name: String,
    group: String,
    presence: PresenceStatus,
    status: StudentStatus,
    archived: bool,
    email: Option<String>,
    phone: Option<String>,
    task_title: Option<String>,
    task_status: Option<TaskStatus>,
    task_deadline: Option<String>,
    task_url: Option<String>,
    repositories: Vec<String>,
    last_visit: String,
    last_exit: String,
    user_id: UserId,
}

fn note_author_options(data: &AppData) -> Vec<(UserId, String)> {
    data.roster()
        .users()
        .iter()
        .filter(|user| !user.is_archived() && user.role.can_author_notes())
        .map(|user| (user.id, user.full_name.clone()))
        .collect()
}

fn can_add_note(current: Option<UserId>, authors: &[(UserId, String)], text: &str) -> bool {
    authors.iter().any(|(id, _)| Some(*id) == current) && !text.trim().is_empty()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StudentListEmptyState {
    EmptyDataset,
    NoMatches,
}

fn has_active_student_filters(filters: &Filters, has_archived_students: bool) -> bool {
    !filters.student_search.trim().is_empty()
        || filters.student_status.is_some()
        || filters.in_class_only
        || (!filters.show_archived && has_archived_students)
}

fn student_list_empty_state(
    has_students: bool,
    has_archived_students: bool,
    items_empty: bool,
    filters: &Filters,
) -> Option<StudentListEmptyState> {
    if !items_empty {
        return None;
    }

    if !has_students || !has_active_student_filters(filters, has_archived_students) {
        Some(StudentListEmptyState::EmptyDataset)
    } else {
        Some(StudentListEmptyState::NoMatches)
    }
}

impl ClassroomManager {
    pub(crate) fn draw_students(&mut self, ui: &mut egui::Ui) {
        if self.filters.show_users {
            self.draw_users(ui);
            return;
        }

        let palette = palette(ui.ctx());
        let active = self
            .session
            .data()
            .roster()
            .students()
            .iter()
            .filter(|student| !student.is_archived())
            .count();
        let archived = self.session.data().roster().students().len() - active;

        self.draw_students_header(ui, palette, active, archived);

        ui.add_space(8.0);
        widgets::divider(ui);
        ui.add_space(4.0);

        ui.add(
            egui::TextEdit::singleline(&mut self.filters.student_search)
                .hint_text(tr("Поиск по имени или группе"))
                .desired_width(f32::INFINITY),
        );

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("student_status_filter")
                .selected_text(
                    self.filters
                        .student_status
                        .map_or_else(|| tr("Все статусы"), |status| status.label()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filters.student_status, None, tr("Все статусы"));
                    for status in StudentStatus::ALL {
                        ui.selectable_value(
                            &mut self.filters.student_status,
                            Some(status),
                            status.label(),
                        );
                    }
                });
            ui.checkbox(&mut self.filters.in_class_only, tr("Только в классе"));
        });

        let items = self.student_list_items(palette);
        self.draw_student_list(ui, items);
    }

    fn draw_students_header(
        &mut self,
        ui: &mut egui::Ui,
        palette: Palette,
        active: usize,
        archived: usize,
    ) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Студенты")).size(18.0).color(palette.text));
            ui.label(
                RichText::new(active.to_string())
                    .monospace()
                    .size(13.0)
                    .color(palette.muted),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, tr("+ Студент"), ButtonKind::Primary, true).clicked()
                {
                    self.forms.create_form = Some(CreateForm::Student);
                }
                if widgets::button(ui, tr("+ Пользователь"), ButtonKind::Secondary, true).clicked()
                {
                    self.forms.create_form = Some(CreateForm::User);
                }
                if widgets::button(ui, tr("Пользователи"), ButtonKind::Secondary, true).clicked()
                {
                    self.filters.show_users = true;
                }
                ui.add_space(6.0);
                ui.checkbox(&mut self.filters.show_archived, tr("Архив"));
            });
        });

        if archived > 0 {
            ui.label(
                RichText::new(trf("В архиве: {0}", &[&archived.to_string()]))
                    .size(12.0)
                    .color(palette.muted),
            );
        }
    }

    fn draw_users(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let active = self
            .session
            .data()
            .roster()
            .users()
            .iter()
            .filter(|user| user.role != Role::Student && !user.is_archived())
            .count();
        let archived = self
            .session
            .data()
            .roster()
            .users()
            .iter()
            .filter(|user| user.role != Role::Student && user.is_archived())
            .count();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr("Пользователи"))
                    .size(18.0)
                    .color(palette.text),
            );
            ui.label(
                RichText::new(active.to_string())
                    .monospace()
                    .size(13.0)
                    .color(palette.muted),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, tr("+ Пользователь"), ButtonKind::Primary, true).clicked()
                {
                    self.forms.create_form = Some(CreateForm::User);
                }
                if widgets::button(ui, tr("Студенты"), ButtonKind::Secondary, true).clicked()
                {
                    self.filters.show_users = false;
                }
                ui.add_space(6.0);
                ui.checkbox(&mut self.filters.show_archived_users, tr("Архив"));
            });
        });

        if archived > 0 {
            ui.label(
                RichText::new(trf("В архиве: {0}", &[&archived.to_string()]))
                    .size(12.0)
                    .color(palette.muted),
            );
        }

        ui.add_space(8.0);
        widgets::divider(ui);
        ui.add_space(4.0);

        let show_archived = self.filters.show_archived_users;
        let rows: Vec<(UserId, String, String, bool)> = self
            .session
            .data()
            .roster()
            .users()
            .iter()
            .filter(|user| user.role != Role::Student && (show_archived || !user.is_archived()))
            .map(|user| {
                let role = role_label(user.role);
                let archived = user.is_archived();
                let meta = if archived {
                    trf("Архив · {0}", &[role])
                } else {
                    role.to_owned()
                };
                (user.id, user.full_name.clone(), meta, archived)
            })
            .collect();

        if rows.is_empty() {
            if archived > 0 && !show_archived {
                widgets::empty_state(
                    ui,
                    tr("Нет активных пользователей"),
                    tr("Отметьте «Архив», чтобы увидеть архивных"),
                );
            } else {
                widgets::empty_state(
                    ui,
                    tr("Пользователей пока нет"),
                    tr("Добавьте первого пользователя кнопкой «+ Пользователь»"),
                );
            }
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("users_list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;

                for (id, name, meta, archived) in rows {
                    ui.horizontal(|ui| {
                        let action_width = 96.0;
                        let spacing = ui.spacing().item_spacing.x;
                        let text_width = (ui.available_width() - action_width - spacing).max(0.0);

                        ui.allocate_ui_with_layout(
                            egui::vec2(text_width, 48.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(text_width);
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.add_space(7.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&name).size(14.0).color(palette.text),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&meta).size(12.0).color(palette.secondary),
                                    )
                                    .truncate(),
                                );
                            },
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let archive_label = if archived {
                                tr("Вернуть")
                            } else {
                                tr("В архив")
                            };
                            if widgets::small_button(ui, archive_label, ButtonKind::Quiet, true)
                                .clicked()
                            {
                                let was_current =
                                    !archived && self.session.data().current_user() == Some(id);
                                let result = self.session.change(|data| {
                                    if archived {
                                        data.restore_user(id)
                                    } else {
                                        data.archive_user(id)
                                    }
                                });
                                let message = if archived {
                                    tr("Пользователь восстановлен")
                                } else if was_current {
                                    tr("Пользователь в архиве, автор заметок сброшен")
                                } else {
                                    tr("Пользователь в архиве")
                                };
                                self.report(result, message);
                            }
                        });
                    });
                }
            });
    }

    fn student_list_items(
        &self,
        palette: Palette,
    ) -> Vec<(StudentId, String, String, egui::Color32)> {
        let names = self.session.data().student_names();
        self.session
            .data()
            .roster()
            .students()
            .iter()
            .filter(|student| {
                if !self.filters.show_archived && student.is_archived() {
                    return false;
                }

                let status = student.status();

                if self
                    .filters
                    .student_status
                    .is_some_and(|selected| selected != status)
                {
                    return false;
                }

                if self.filters.in_class_only && !status.in_class() {
                    return false;
                }

                let name = names.get(&student.id).copied().unwrap_or("");
                matches_search(name, student.group(), &self.filters.student_search)
            })
            .map(|student| {
                let name = names
                    .get(&student.id)
                    .copied()
                    .unwrap_or_else(|| tr("Без имени"))
                    .to_owned();
                let presence = student.presence_status();
                let status = student.status();
                let meta = if student.is_archived() {
                    trf("Архив · {0} · {1}", &[student.group(), status.label()])
                } else {
                    trf("{0} · {1}", &[student.group(), status.label()])
                };

                (
                    student.id,
                    name,
                    meta,
                    widgets::presence_led(palette, presence),
                )
            })
            .collect()
    }

    fn draw_student_list(
        &mut self,
        ui: &mut egui::Ui,
        items: Vec<(StudentId, String, String, egui::Color32)>,
    ) {
        let students = self.session.data().roster().students();
        let empty_state = student_list_empty_state(
            !students.is_empty(),
            students.iter().any(|student| student.is_archived()),
            items.is_empty(),
            &self.filters,
        );

        match empty_state {
            Some(StudentListEmptyState::EmptyDataset) => widgets::empty_state(
                ui,
                tr("Студентов пока нет"),
                tr("Добавьте первого студента кнопкой «+ Студент»"),
            ),
            Some(StudentListEmptyState::NoMatches) => {
                let hint = if self.filters.student_search.trim().is_empty() {
                    tr("Измените фильтры")
                } else {
                    tr("Измените поисковый запрос")
                };
                widgets::empty_state(ui, tr("Ничего не найдено"), hint);
            }
            None => {}
        }
        egui::ScrollArea::vertical()
            .id_salt("students_list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;

                for (id, name, meta, led) in items {
                    let row = widgets::Row {
                        title: &name,
                        meta: &meta,
                        led,
                        leading: None,
                        right: None,
                    };

                    if widgets::list_row(ui, self.selection.selected_student == Some(id), row)
                        .clicked()
                    {
                        self.selection.selected_student = Some(id);
                    }
                }
            });
    }

    pub(crate) fn draw_students_details(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("student_details_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_student_details_contents(ui));
    }

    fn draw_student_details_contents(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let Some(student_id) = self.selection.selected_student else {
            widgets::empty_state(
                ui,
                tr("Студент не выбран"),
                tr("Выберите строку в списке, чтобы увидеть профиль"),
            );
            return;
        };

        let Some(view) = self.student_view(student_id) else {
            self.selection.selected_student = None;
            return;
        };

        Self::draw_student_header(ui, &view, palette);
        Self::draw_student_task(ui, &view, palette);
        Self::draw_student_contacts(ui, &view);
        Self::draw_student_repositories(ui, &view, palette);
        Self::draw_student_activity(ui, &view);

        self.draw_notes(ui, view.user_id);
        self.draw_student_actions(ui, &view, student_id);
    }

    fn draw_student_header(ui: &mut egui::Ui, view: &StudentView, palette: Palette) {
        ui.label(
            RichText::new(&view.name)
                .size(19.0)
                .strong()
                .color(palette.text),
        );
        ui.label(
            RichText::new(&view.group)
                .size(13.0)
                .color(palette.secondary),
        );
        ui.add_space(4.0);
        widgets::status_line(
            ui,
            widgets::presence_led(palette, view.presence),
            view.status.label(),
        );
        if view.archived {
            ui.label(
                RichText::new(tr("В архиве"))
                    .size(12.0)
                    .color(palette.muted),
            );
        }
    }

    fn draw_student_actions(
        &mut self,
        ui: &mut egui::Ui,
        view: &StudentView,
        student_id: StudentId,
    ) {
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if self.session.data().can_enqueue(student_id)
                && widgets::small_button(ui, tr("В очередь"), ButtonKind::Secondary, true).clicked()
            {
                let result = self.enqueue_selected();
                self.report(result, tr("Студент поставлен в очередь"));
            }

            if self.session.data().can_unassign(student_id)
                && widgets::small_button(ui, tr("Освободить"), ButtonKind::Secondary, true)
                    .clicked()
            {
                let result = self.unassign_selected();
                self.report(result, tr("Студент освобождён и поставлен в очередь"));
            }

            if self.session.data().can_dequeue(student_id)
                && widgets::small_button(ui, tr("Убрать из очереди"), ButtonKind::Quiet, true)
                    .clicked()
            {
                let result = self.dequeue_selected();
                self.report(result, tr("Студент убран из очереди"));
            }

            if widgets::small_button(ui, tr("Изменить"), ButtonKind::Secondary, true).clicked()
            {
                self.start_student_edit(student_id);
            }

            let archive_label = if view.archived {
                tr("Вернуть")
            } else {
                tr("В архив")
            };
            if widgets::small_button(ui, archive_label, ButtonKind::Quiet, true).clicked() {
                let result = self.session.change(|data| {
                    if view.archived {
                        data.restore_student(student_id)
                    } else {
                        data.archive_student(student_id)
                    }
                });
                let message = if view.archived {
                    tr("Студент восстановлен")
                } else {
                    tr("Студент в архиве")
                };
                self.report(result, message);
            }

            if view.presence == PresenceStatus::Absent
                && widgets::small_button(ui, tr("Удалить"), ButtonKind::Danger, true).clicked()
            {
                self.forms.delete_target = Some(crate::ui::DeleteTarget::Student(student_id));
            }
        });
    }

    fn draw_student_task(ui: &mut egui::Ui, view: &StudentView, palette: Palette) {
        widgets::section_title(ui, tr("Задание"));
        match &view.task_title {
            Some(title) => {
                ui.label(RichText::new(title).size(14.0).color(palette.text));
                ui.add_space(4.0);

                let mut rows = Vec::new();
                if let Some(status) = view.task_status {
                    rows.push((tr("Статус"), status.label().to_owned()));
                }
                rows.push((
                    tr("Дедлайн"),
                    view.task_deadline.clone().unwrap_or_else(|| "—".to_owned()),
                ));
                widgets::label_value_grid(ui, "student_task_details", &rows, 72.0);

                if let Some(url) = &view.task_url {
                    ui.add_space(4.0);
                    widgets::link(ui, tr("Открыть задание"), url);
                }
            }
            None => {
                ui.label(
                    RichText::new(tr("Задание не назначено"))
                        .size(13.0)
                        .color(palette.muted),
                );
            }
        }
    }

    fn draw_student_contacts(ui: &mut egui::Ui, view: &StudentView) {
        widgets::section_title(ui, tr("Контакты"));
        let contacts = vec![
            (
                "Email",
                view.email.clone().unwrap_or_else(|| "—".to_owned()),
            ),
            (
                tr("Телефон"),
                view.phone.clone().unwrap_or_else(|| "—".to_owned()),
            ),
        ];

        widgets::label_value_grid(ui, "student_contacts", &contacts, 72.0);
    }

    fn draw_student_repositories(ui: &mut egui::Ui, view: &StudentView, palette: Palette) {
        widgets::section_title(ui, tr("Репозитории"));
        if view.repositories.is_empty() {
            ui.label(
                RichText::new(tr("Репозитории не добавлены"))
                    .size(12.0)
                    .color(palette.muted),
            );
        } else {
            for repository in &view.repositories {
                ui.add(egui::Hyperlink::from_label_and_url(
                    RichText::new(repository).size(12.0),
                    repository,
                ));
            }
        }
    }

    fn draw_student_activity(ui: &mut egui::Ui, view: &StudentView) {
        widgets::section_title(ui, tr("Активность"));
        widgets::detail(ui, tr("Последний вход"), &view.last_visit);
        widgets::detail(ui, tr("Последний выход"), &view.last_exit);
    }

    fn student_view(&self, student_id: StudentId) -> Option<StudentView> {
        let data = self.session.data();
        let student = data.student(student_id)?;
        let user = data
            .roster()
            .users()
            .iter()
            .find(|user| user.id == student.user_id)?;
        let task = student.task();

        let tz = TimeZone::try_system().unwrap_or(TimeZone::UTC);

        let format_activity = |time: Timestamp| {
            time.to_zoned_datetime(tz.clone())
                .strftime("%d.%m.%Y %H:%M")
                .to_string()
        };

        Some(StudentView {
            name: user.full_name.clone(),
            group: student.group().to_owned(),
            presence: student.presence_status(),
            status: student.status(),
            archived: student.is_archived(),
            email: user.email.clone(),
            phone: user.phone.clone(),
            task_title: task.map(|task| task.title.clone()),
            task_status: task.map(|task| task.status),
            task_deadline: task
                .and_then(|task| task.deadline)
                .map(|deadline| deadline.strftime("%d.%m.%Y").to_string()),
            task_url: task
                .and_then(|task| task.redmine_url.as_ref())
                .map(ToString::to_string),
            repositories: student
                .repositories()
                .iter()
                .map(ToString::to_string)
                .collect(),
            last_visit: student
                .last_visit()
                .map(format_activity)
                .unwrap_or_else(|| "—".to_owned()),
            last_exit: student
                .last_exit()
                .map(format_activity)
                .unwrap_or_else(|| "—".to_owned()),
            user_id: student.user_id,
        })
    }

    fn draw_notes(&mut self, ui: &mut egui::Ui, recipient: UserId) {
        let palette = palette(ui.ctx());
        widgets::section_title(ui, tr("Заметки"));

        let authors = self.draw_note_author(ui, palette);
        self.draw_note_list(ui, recipient, palette);
        self.draw_note_composer(ui, recipient, &authors);
    }

    fn draw_note_author(&mut self, ui: &mut egui::Ui, palette: Palette) -> Vec<(UserId, String)> {
        let authors = note_author_options(self.session.data());

        let current = self.session.data().current_user();
        let selected_name = current
            .and_then(|id| authors.iter().find(|(author, _)| *author == id))
            .map(|(_, name)| name.as_str())
            .unwrap_or_else(|| tr("Автор не выбран"));

        let mut selected = current;

        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Автор")).size(12.0).color(palette.muted));
            egui::ComboBox::from_id_salt("note_author")
                .width(ui.available_width())
                .selected_text(selected_name)
                .show_ui(ui, |ui| {
                    for (id, name) in &authors {
                        ui.selectable_value(&mut selected, Some(*id), name);
                    }
                });
        });

        if selected != current
            && let Some(id) = selected
        {
            let result = self.session.change(|data| data.set_current_user(id));
            self.report(result, tr("Автор заметок выбран"));
        }

        if authors.is_empty() {
            ui.label(
                RichText::new(tr("Нужен ментор или администратор как автор заметок"))
                    .size(12.0)
                    .color(palette.muted),
            );
            if widgets::small_button(ui, tr("+ Пользователь"), ButtonKind::Secondary, true)
                .clicked()
            {
                self.forms.create_form = Some(CreateForm::User);
            }
        }

        authors
    }

    fn draw_note_list(&mut self, ui: &mut egui::Ui, recipient: UserId, palette: Palette) {
        let names: HashMap<UserId, &str> = self
            .session
            .data()
            .roster()
            .users()
            .iter()
            .map(|user| (user.id, user.full_name.as_str()))
            .collect();

        let notes = self
            .session
            .data()
            .recent_notes(recipient, self.filters.notes_limit + 1);
        let has_more = notes.len() > self.filters.notes_limit;
        let mut edit = None;

        for note in notes.iter().copied().take(self.filters.notes_limit) {
            let author = names.get(&note.sent_by).copied().unwrap_or("—");
            let edited = if note.edited_at.is_some() {
                format!(" · {}", tr("Изменено"))
            } else {
                String::new()
            };

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{author} · {}{edited}",
                        note.created_at.strftime("%d.%m.%Y %H:%M")
                    ))
                    .size(11.0)
                    .color(palette.muted),
                );

                if self.session.data().can_edit_note(note) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::small_button(ui, tr("Изменить"), ButtonKind::Quiet, true)
                            .clicked()
                        {
                            edit = Some((note.id, note.message.clone()));
                        }
                    });
                }
            });
            ui.label(
                RichText::new(&note.message)
                    .size(13.0)
                    .color(palette.secondary),
            );
        }

        if has_more
            && widgets::small_button(ui, tr("Показать старые"), ButtonKind::Quiet, true).clicked()
        {
            self.filters.notes_limit += 50;
        }

        if let Some((id, message)) = edit {
            self.start_note_edit(id, message);
        }
    }

    fn draw_note_composer(
        &mut self,
        ui: &mut egui::Ui,
        recipient: UserId,
        authors: &[(UserId, String)],
    ) {
        ui.add_space(10.0);
        widgets::field_multiline(ui, tr("Новая заметка"), &mut self.forms.note_text, 3);

        let can_add = can_add_note(
            self.session.data().current_user(),
            authors,
            &self.forms.note_text,
        );

        if widgets::small_button(ui, tr("Добавить заметку"), ButtonKind::Primary, can_add).clicked()
        {
            let result = self.add_note(recipient);
            self.report(result, tr("Заметка добавлена"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truly_empty_student_dataset_shows_empty_dataset_state() {
        let filters = Filters::default();

        assert_eq!(
            student_list_empty_state(false, false, true, &filters),
            Some(StudentListEmptyState::EmptyDataset)
        );
    }

    #[test]
    fn data_without_active_filters_has_no_empty_state() {
        let filters = Filters::default();

        assert!(!has_active_student_filters(&filters, false));
        assert_eq!(student_list_empty_state(true, false, false, &filters), None);
    }

    #[test]
    fn text_search_no_match_shows_no_matches() {
        let filters = Filters {
            student_search: "Иван".into(),
            ..Filters::default()
        };

        assert!(has_active_student_filters(&filters, false));
        assert_eq!(
            student_list_empty_state(true, false, true, &filters),
            Some(StudentListEmptyState::NoMatches)
        );
    }

    #[test]
    fn status_filter_no_match_shows_no_matches() {
        let filters = Filters {
            student_status: Some(StudentStatus::AtComputer),
            ..Filters::default()
        };

        assert!(has_active_student_filters(&filters, false));
        assert_eq!(
            student_list_empty_state(true, false, true, &filters),
            Some(StudentListEmptyState::NoMatches)
        );
    }

    #[test]
    fn archived_filter_no_match_shows_no_matches() {
        let filters = Filters::default();

        assert!(has_active_student_filters(&filters, true));
        assert_eq!(
            student_list_empty_state(true, true, true, &filters),
            Some(StudentListEmptyState::NoMatches)
        );
    }

    #[test]
    fn in_class_filter_no_match_shows_no_matches() {
        let filters = Filters {
            in_class_only: true,
            ..Filters::default()
        };

        assert!(has_active_student_filters(&filters, false));
        assert_eq!(
            student_list_empty_state(true, false, true, &filters),
            Some(StudentListEmptyState::NoMatches)
        );
    }

    #[test]
    fn note_author_options_include_only_active_admin_and_mentor() {
        let mut data = AppData::default();
        let admin = data.add_user("Админ".into(), Role::Admin).unwrap();
        let mentor = data.add_user("Ментор".into(), Role::Mentor).unwrap();
        let supervisor = data
            .add_user("Руководитель".into(), Role::Supervisor)
            .unwrap();
        data.add_student("Студент".into(), "ИС-21".into()).unwrap();

        let options = note_author_options(&data);
        let ids: Vec<UserId> = options.iter().map(|(id, _)| *id).collect();

        assert_eq!(ids, [admin, mentor]);
        assert!(!ids.contains(&supervisor));

        data.archive_user(mentor).unwrap();
        let ids: Vec<UserId> = note_author_options(&data)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, [admin]);
    }

    #[test]
    fn previously_selected_author_becoming_ineligible_cannot_continue() {
        let mut data = AppData::default();
        let author = data.add_user("Ментор".into(), Role::Mentor).unwrap();
        let recipient = data
            .add_user("Получатель".into(), Role::Supervisor)
            .unwrap();
        data.set_current_user(author).unwrap();

        let mut value = serde_json::to_value(&data).unwrap();
        value["users"][0]["role"] = serde_json::json!("Supervisor");
        let mut data: AppData = serde_json::from_value(value).unwrap();

        assert_eq!(data.current_user(), Some(author));
        let authors = note_author_options(&data);
        assert!(!authors.iter().any(|(id, _)| *id == author));
        assert!(!can_add_note(data.current_user(), &authors, "Текст"));

        let timestamp: Timestamp = "2026-11-24T12:00:00Z".parse().unwrap();
        assert_eq!(
            data.add_note(recipient, String::from("Текст"), timestamp)
                .unwrap_err(),
            tr("Нужен ментор или администратор как автор заметок")
        );
        assert!(data.validate().is_err());
    }
}
