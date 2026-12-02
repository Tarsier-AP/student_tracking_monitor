use eframe::egui;

use crate::models::{PresenceStatus, StudentId};
use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_students(&mut self, ui: &mut egui::Ui) {
        ui.heading("Студенты");

        let names = self.student_names();

        let students: Vec<(StudentId, String, String, PresenceStatus)> = self
            .data
            .students
            .iter()
            .map(|student| {
                (
                    student.id,
                    names.get(&student.id).cloned().unwrap_or_default(),
                    student.group.clone(),
                    student.presence_status,
                )
            })
            .collect();

        if students.is_empty() {
            ui.label("Студентов пока нет");
            return;
        }

        let mut clicked = None;

        for (id, name, group, status) in students {
            let label = format!("{name} — {group} — {}", status.label());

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
