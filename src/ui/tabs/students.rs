use std::collections::HashMap;

use chrono::Local;

use crate::models::{PresenceStatus, Role, StudentId, UserId};
use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_students(&mut self, ui: &mut egui::Ui) {
        ui.heading("Студенты");
        ui.checkbox(&mut self.show_archived, "Показать архив");

        if self.data.students.is_empty() {
            ui.label("Студентов пока нет");
            return;
        }

        let names = self.data.student_names();
        let selected = self.selected_student;
        let mut clicked = None;
        let mut edit = None;
        let mut archive = None;
        let mut delete = None;

        for student in &self.data.students {
            if student.is_archived() && !self.show_archived {
                continue;
            }

            let name = names.get(&student.id).copied().unwrap_or_default();

            ui.horizontal(|ui| {
                let label = format!(
                    "{name} — {} — {}",
                    student.group,
                    student.presence_status().label()
                );

                if ui
                    .selectable_label(selected == Some(student.id), label)
                    .clicked()
                {
                    clicked = Some(student.id);
                }

                let archived = student.is_archived();

                if ui.small_button("Изменить").clicked() {
                    edit = Some(student.id);
                }

                if ui
                    .small_button(if archived {
                        "Вернуть"
                    } else {
                        "В архив"
                    })
                    .clicked()
                {
                    archive = Some((student.id, archived));
                }

                if ui
                    .add_enabled(
                        student.presence_status() == PresenceStatus::Absent,
                        egui::Button::new("Удалить"),
                    )
                    .clicked()
                {
                    delete = Some(student.id);
                }
            });
        }

        if clicked.is_some() {
            self.selected_student = clicked;
        }

        if let Some(id) = edit {
            self.start_student_edit(id);
        }

        if let Some((id, archived)) = archive {
            let result = if archived {
                self.data.restore_student(id)
            } else {
                self.data.archive_student(id)
            };
            let message = if archived {
                "Студент восстановлен"
            } else {
                "Студент в архиве"
            };

            self.report(result, message);
        }

        if let Some(id) = delete {
            self.delete_target = Some(crate::ui::DeleteTarget::Student(id));
        }

        if let Some(student_id) = self.selected_student {
            self.draw_student_details(ui, student_id);

            if let Some(user_id) = self.data.student(student_id).map(|student| student.user_id) {
                self.draw_notes(ui, user_id);
            }
        }

        if self.student_edit.is_some() {
            egui::Window::new("Редактирование студента")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| self.draw_student_edit(ui));
        }
    }

    fn draw_student_details(&self, ui: &mut egui::Ui, student_id: StudentId) {
        let Some(student) = self.data.student(student_id) else {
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

        ui.separator();
        ui.heading("Данные студента");

        ui.label(format!("Email: {}", user.email.as_deref().unwrap_or("—")));
        ui.label(format!("Телефон: {}", user.phone.as_deref().unwrap_or("—")));

        match &student.task {
            Some(task) => {
                ui.label(format!("Задание: {} ({})", task.title, task.status.label()));
                ui.label(format!(
                    "Дедлайн: {}",
                    task.deadline
                        .map(|deadline| deadline.format("%d.%m.%Y").to_string())
                        .unwrap_or_else(|| "—".to_owned())
                ));
                ui.label(format!(
                    "Ссылка: {}",
                    task.redmine_url
                        .as_ref()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| "—".to_owned())
                ));
            }
            None => {
                ui.label("Задание: —");
            }
        }

        if student.repositories.is_empty() {
            ui.label("Репозитории: —");
        } else {
            ui.label("Репозитории:");
            for repository in &student.repositories {
                ui.label(repository.as_str());
            }
        }

        let last_visit = student
            .last_visit
            .map(|time| {
                time.with_timezone(&Local)
                    .format("%d.%m.%Y %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| "—".to_owned());
        let last_exit = student
            .last_exit
            .map(|time| {
                time.with_timezone(&Local)
                    .format("%d.%m.%Y %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| "—".to_owned());

        ui.label(format!("Последний вход: {last_visit}"));
        ui.label(format!("Последний выход: {last_exit}"));
    }

    fn draw_notes(&mut self, ui: &mut egui::Ui, recipient: UserId) {
        ui.separator();
        ui.heading("Заметки");

        let authors: Vec<(UserId, String)> = self
            .data
            .users
            .iter()
            .filter(|user| !user.is_archived && user.role != Role::Student)
            .map(|user| (user.id, user.full_name.clone()))
            .collect();

        let current = self.data.current_user;
        let selected_name = current
            .and_then(|id| authors.iter().find(|(author, _)| *author == id))
            .map(|(_, name)| name.as_str())
            .unwrap_or("Автор не выбран");

        let mut selected = current;

        ui.horizontal(|ui| {
            ui.label("Автор:");
            egui::ComboBox::from_id_salt("note_author")
                .selected_text(selected_name)
                .show_ui(ui, |ui| {
                    for (id, name) in &authors {
                        ui.selectable_value(&mut selected, Some(*id), name);
                    }
                });
        });

        if selected != current {
            if let Some(id) = selected {
                let result = self.data.set_current_user(id);
                self.report(result, "Автор заметок выбран");
            }
        }

        if authors.is_empty() {
            ui.label("Создайте ментора или администратора в форме справа");
        }

        let names: HashMap<UserId, &str> = self
            .data
            .users
            .iter()
            .map(|user| (user.id, user.full_name.as_str()))
            .collect();

        let notes = self.data.recent_notes(recipient, self.notes_limit + 1);
        let has_more = notes.len() > self.notes_limit;
        let mut edit = None;

        for note in notes.iter().copied().take(self.notes_limit) {
            let author = names.get(&note.sent_by).copied().unwrap_or("—");
            let edited = if note.edited_at.is_some() {
                " · изменено"
            } else {
                ""
            };

            ui.horizontal(|ui| {
                ui.label(format!(
                    "{author} · {}{edited}",
                    note.created_at.format("%d.%m.%Y %H:%M")
                ));

                if self.data.can_edit_note(note) && ui.small_button("Изменить").clicked() {
                    edit = Some((note.id, note.message.clone()));
                }
            });

            ui.label(note.message.as_str());
        }

        if has_more && ui.button("Показать старые").clicked() {
            self.notes_limit += 50;
        }

        if let Some((id, message)) = edit {
            self.start_note_edit(id, message);
        }

        ui.label("Новая заметка");
        ui.add(egui::TextEdit::multiline(&mut self.note_text));

        let can_add = authors
            .iter()
            .any(|(id, _)| Some(*id) == self.data.current_user)
            && !self.note_text.trim().is_empty();

        if ui
            .add_enabled(can_add, egui::Button::new("Добавить заметку"))
            .clicked()
        {
            let result = self.add_note(recipient);
            self.report(result, "Заметка добавлена");
        }

        if self.note_edit.is_some() {
            egui::Window::new("Редактирование заметки")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| self.draw_note_edit(ui));
        }
    }
}
