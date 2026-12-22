use jiff::Timestamp;

use eframe::egui::{self, RichText};

use super::role_label;
use super::theme::palette;
use super::widgets::{self, ButtonKind};
use super::{ClassroomManager, ClosePromptAction, CreateForm, DeleteTarget};
use crate::i18n::{tr, trf};
use crate::models::student::TaskStatus;
use crate::models::{ComputerDetails, Role, StudentDetails};

impl ClassroomManager {
    pub(super) fn create_student_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn create_user_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn create_computer_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn student_edit_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn computer_edit_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn note_edit_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn delete_modal(&mut self, ctx: &egui::Context, target: DeleteTarget) {
        let (title, message, save_label, save_kind) = match target {
            DeleteTarget::Student(id) => {
                let name = self
                    .session
                    .data()
                    .student_names()
                    .get(&id)
                    .copied()
                    .unwrap_or_else(|| tr("Студента"))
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
                    .map(|computer| computer.name().to_owned())
                    .unwrap_or_else(|| tr("Компьютер").to_owned());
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

    pub(super) fn close_confirm_modal(&mut self, ctx: &egui::Context) {
        let palette = palette(ctx);
        let error = self
            .close_prompt
            .as_ref()
            .and_then(|prompt| prompt.error.clone());
        let mut action = None;

        let (_, should_close) = widgets::modal(ctx, "close_confirm", 460.0, |ui| {
            widgets::modal_title(ui, tr("Изменения не сохранены на диск"));
            ui.add_space(10.0);
            ui.label(
                RichText::new(tr("Закрыть приложение без сохранения?"))
                    .size(13.0)
                    .color(palette.secondary),
            );

            if let Some(error) = &error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(palette.red));
            }

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if widgets::button(ui, tr("Отмена"), ButtonKind::Quiet, true).clicked() {
                    action = Some(ClosePromptAction::Cancel);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button(ui, tr("Повторить сохранение"), ButtonKind::Primary, true)
                        .clicked()
                    {
                        action = Some(ClosePromptAction::Retry);
                    }
                    if widgets::button(ui, tr("Закрыть без сохранения"), ButtonKind::Danger, true)
                        .clicked()
                    {
                        action = Some(ClosePromptAction::Discard);
                    }
                });
            });
        });

        let action = if should_close {
            Some(ClosePromptAction::Cancel)
        } else {
            action
        };
        self.apply_close_prompt_action(ctx, action);
    }

    pub(super) fn draw_modals(&mut self, ctx: &egui::Context) {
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

        if self.forms.settings.is_some() {
            self.settings_modal(ctx);
        }

        if self.close_prompt.is_some() {
            self.close_confirm_modal(ctx);
        }
    }
}
