use eframe::egui;

use crate::models::{ComputerAvailability, ComputerId};
use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_computers(&mut self, ui: &mut egui::Ui) {
        ui.heading("Компьютеры");
        ui.checkbox(&mut self.show_archived, "Показать архив");

        let selected = self.selected_student.and_then(|id| self.data.student(id));
        let mut delete = None;

        let computers: Vec<(
            ComputerId,
            String,
            String,
            usize,
            usize,
            ComputerAvailability,
            bool,
            bool,
        )> = self
            .data
            .computers
            .iter()
            .filter(|computer| self.show_archived || !computer.is_archived())
            .map(|computer| {
                (
                    computer.id,
                    computer.name.clone(),
                    computer.room.clone(),
                    computer.students().len(),
                    computer.max_student(),
                    computer.availability(),
                    selected.is_some_and(|student| computer.can_seat(student).is_ok()),
                    computer.is_archived(),
                )
            })
            .collect();

        if computers.is_empty() {
            ui.label("Компьютеров пока нет");
            return;
        }

        for (id, name, room, occupied, max, availability, can_assign, archived) in computers {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{name} ({room}) {occupied}/{max}{}",
                    availability.suffix()
                ));

                if ui
                    .add_enabled(can_assign, egui::Button::new("Назначить"))
                    .clicked()
                {
                    let result = self.assign_to(id);
                    self.report(result, "Студент назначен");
                }

                let toggle_label = if availability == ComputerAvailability::Online {
                    "Выключить"
                } else {
                    "Включить"
                };

                if ui.button(toggle_label).clicked() {
                    let result = self.data.toggle_computer(id);
                    self.report(result, "Состояние компьютера изменено");
                }

                if ui.button("Изменить").clicked() {
                    self.start_computer_edit(id, name.clone(), room.clone(), max);
                }

                if ui
                    .button(if archived {
                        "Вернуть"
                    } else {
                        "В архив"
                    })
                    .clicked()
                {
                    let result = if archived {
                        self.data.restore_computer(id)
                    } else {
                        self.data.archive_computer(id)
                    };
                    let message = if archived {
                        "Компьютер восстановлен"
                    } else {
                        "Компьютер в архиве"
                    };

                    self.report(result, message);
                }

                if ui
                    .add_enabled(occupied == 0, egui::Button::new("Удалить"))
                    .clicked()
                {
                    delete = Some(id);
                }
            });
        }

        if self.computer_edit.is_some() {
            egui::Window::new("Редактирование компьютера")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| self.draw_computer_edit(ui));
        }

        if let Some(id) = delete {
            self.delete_target = Some(crate::ui::DeleteTarget::Computer(id));
        }
    }
}
