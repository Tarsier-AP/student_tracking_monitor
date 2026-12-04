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
        let mut edit = None;

        for student in &self.data.students {
            let name = names.get(&student.id).copied().unwrap_or_default();

            ui.horizontal(|ui| {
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

                if ui.small_button("Изменить").clicked() {
                    edit = Some((student.id, name.to_owned(), student.group.clone()));
                }
            });
        }

        if clicked.is_some() {
            self.selected_student = clicked;
        }

        if let Some((id, name, group)) = edit {
            self.start_student_edit(id, name, group);
        }

        if self.student_edit.is_some() {
            egui::Window::new("Редактирование студента")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| self.draw_student_edit(ui));
        }
    }
}
