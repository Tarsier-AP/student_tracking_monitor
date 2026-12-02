use eframe::egui;

use crate::models::{ComputerAvailability, ComputerId, PresenceStatus};
use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_computers(&mut self, ui: &mut egui::Ui) {
        ui.heading("Компьютеры");

        let selected_ready = self
            .selected_student
            .and_then(|id| self.data.students.iter().find(|student| student.id == id))
            .map(|student| {
                !student.is_archived && student.presence_status != PresenceStatus::AtComputer
            })
            .unwrap_or(false);

        let computers: Vec<(
            ComputerId,
            String,
            String,
            usize,
            usize,
            ComputerAvailability,
        )> = self
            .data
            .computers
            .iter()
            .map(|computer| {
                (
                    computer.id,
                    computer.name.clone(),
                    computer.room.clone(),
                    computer.current_students.len(),
                    computer.max_student,
                    computer.availability,
                )
            })
            .collect();

        if computers.is_empty() {
            ui.label("Компьютеров пока нет");
            return;
        }

        for (id, name, room, occupied, max, availability) in computers {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{name} ({room}) {occupied}/{max}{}",
                    availability.suffix()
                ));

                let can_assign = selected_ready
                    && availability == ComputerAvailability::Online
                    && occupied < max;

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
                    let result = self.toggle_by_id(id);
                    self.report(result, "Состояние компьютера изменено");
                }
            });
        }
    }
}
