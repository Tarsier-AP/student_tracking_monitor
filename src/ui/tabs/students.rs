use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_students(&mut self, ui: &mut egui::Ui) {
        ui.heading("Студенты");
        ui.checkbox(&mut self.show_archived, "Показать архив");

        if self.data.students.is_empty() {
            ui.label("Студентов пока нет");
            return;
        }

        let names = self.data.student_names();
        let selected = self.selected_student;
        let mut clicked = None;
        let mut edit = None;
        let mut archive = None;

        for student in &self.data.students {
            if student.is_archived() && !self.show_archived {
                continue;
            }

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

                let archived = student.is_archived();

                if ui.small_button("Изменить").clicked() {
                    edit = Some((student.id, name.to_owned(), student.group.clone()));
                }

                if ui
                    .small_button(if archived {
                        "Вернуть"
                    } else {
                        "В архив"
                    })
                    .clicked()
                {
                    archive = Some((student.id, archived));
                }
            });
        }

        if clicked.is_some() {
            self.selected_student = clicked;
        }

        if let Some((id, name, group)) = edit {
            self.start_student_edit(id, name, group);
        }

        if let Some((id, archived)) = archive {
            let result = if archived {
                self.data.restore_student(id)
            } else {
                self.data.archive_student(id)
            };
            let message = if archived {
                "Студент восстановлен"
            } else {
                "Студент в архиве"
            };

            self.report(result, message);
        }

        if self.student_edit.is_some() {
            egui::Window::new("Редактирование студента")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| self.draw_student_edit(ui));
        }
    }
}
