use eframe::egui;

use crate::models::StudentId;
use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_queue(&mut self, ui: &mut egui::Ui) {
        ui.heading("Очередь");

        let queued: Vec<(StudentId, String)> = self
            .data
            .queue
            .iter()
            .map(|id| {
                let name = self
                    .data
                    .students
                    .iter()
                    .find(|student| student.id == *id)
                    .map(|student| self.user_name(student))
                    .unwrap_or_default();

                (*id, name)
            })
            .collect();

        if queued.is_empty() {
            ui.label("Очередь пуста");
            return;
        }

        let mut clicked = None;

        for (index, (id, name)) in queued.into_iter().enumerate() {
            let label = format!("{}. {name}", index + 1);

            if ui
                .selectable_label(self.selected == Some(id), label)
                .clicked()
            {
                clicked = Some(id);
            }
        }

        if clicked.is_some() {
            self.selected = clicked;
        }
    }
}

