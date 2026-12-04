use eframe::egui;

use crate::models::{ComputerAvailability, ComputerId};
use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_computers(&mut self, ui: &mut egui::Ui) {
        ui.heading("Компьютеры");

        let selected = self.selected_student.and_then(|id| self.data.student(id));

        let computers: Vec<(
            ComputerId,
            String,
            String,
            usize,
            usize,
            ComputerAvailability,
            bool,
        )> = self
            .data
            .computers
            .iter()
            .map(|computer| {
                (
                    computer.id,
                    computer.name.clone(),
                    computer.room.clone(),
                    computer.students().len(),
                    computer.max_student(),
                    computer.availability(),
                    selected.is_some_and(|student| computer.can_seat(student).is_ok()),
                )
            })
            .collect();

        if computers.is_empty() {
            ui.label("Компьютеров пока нет");
            return;
        }

        for (id, name, room, occupied, max, availability, can_assign) in computers {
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
            });
        }

        if self.computer_edit.is_some() {
            egui::Window::new("Редактирование компьютера")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| self.draw_computer_edit(ui));
        }
    }
}
