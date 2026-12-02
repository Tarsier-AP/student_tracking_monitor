use eframe::egui;

use crate::models::StudentId;
use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_queue(&mut self, ui: &mut egui::Ui) {
        ui.heading("Очередь");

        let names = self.student_names();

        let queued: Vec<(StudentId, String)> = self
            .data
            .queue
            .iter()
            .map(|id| (*id, names.get(id).cloned().unwrap_or_default()))
            .collect();

        if queued.is_empty() {
            ui.label("Очередь пуста");
            return;
        }

        let mut clicked = None;

        for (index, (id, name)) in queued.into_iter().enumerate() {
            let label = format!("{}. {name}", index + 1);

            if ui
                .selectable_label(self.selected_student == Some(id), label)
                .clicked()
            {
                clicked = Some(id);
            }
        }

        if clicked.is_some() {
            self.selected_student = clicked;
        }
    }
}
