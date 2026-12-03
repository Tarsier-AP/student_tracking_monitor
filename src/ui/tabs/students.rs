use eframe::egui;

use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_students(&mut self, ui: &mut egui::Ui) {
        ui.heading("Студенты");

        if self.data.students.is_empty() {
            ui.label("Студентов пока нет");
            return;
        }

        let names = self.data.student_names();
        let selected = self.selected_student;
        let mut clicked = None;

        for student in &self.data.students {
            let name = names.get(&student.id).copied().unwrap_or_default();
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
        }

        if clicked.is_some() {
            self.selected_student = clicked;
        }
    }
}
