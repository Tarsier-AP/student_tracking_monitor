use eframe::egui;

use crate::models::{ComputerAvailability, PresenceStatus};
use crate::ui::{ClassroomManager, availability_suffix};

impl ClassroomManager {
    pub(crate) fn draw_computers(&mut self, ui: &mut egui::Ui) {
        ui.heading("Компьютеры");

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
                    let result = self.assign_selected(index);
                    self.report(result, "Студент назначен");
                }

                let toggle_label = if availability == ComputerAvailability::Online {
                    "Выключить"
                } else {
                    "Включить"
                };

                if ui.button(toggle_label).clicked() {
                    let result = self.toggle_computer(index);
                    self.report(result, "Состояние компьютера изменено");
                }
            });
        }
    }
}

