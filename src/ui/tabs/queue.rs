use eframe::egui;

use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_queue(&mut self, ui: &mut egui::Ui) {
        ui.heading("Очередь");

        if self.data.queue.is_empty() {
            ui.label("Очередь пуста");
            return;
        }

        let names = self.data.student_names();
        let selected = self.selected_student;
        let mut clicked = None;

        for (index, id) in self.data.queue.iter().enumerate() {
            let name = names.get(id).copied().unwrap_or_default();
            let label = format!("{}. {name}", index + 1);

            if ui.selectable_label(selected == Some(*id), label).clicked() {
                clicked = Some(*id);
            }
        }

        if clicked.is_some() {
            self.selected_student = clicked;
        }
    }
}
