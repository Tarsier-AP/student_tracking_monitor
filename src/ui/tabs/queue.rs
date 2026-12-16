use eframe::egui;
use eframe::egui::RichText;

use super::Tab;
use crate::i18n::tr;
use crate::ui::ClassroomManager;
use crate::ui::theme::palette;
use crate::ui::widgets::{self, ButtonKind};

impl ClassroomManager {
    pub(crate) fn draw_queue(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let names = self.session.data().student_names();

        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Очередь")).size(18.0).color(palette.text));
            ui.label(
                RichText::new(self.session.data().queue().len().to_string())
                    .monospace()
                    .size(13.0)
                    .color(palette.muted),
            );
        });
        ui.label(
            RichText::new(tr("Студенты ждут освободившийся компьютер"))
                .size(12.0)
                .color(palette.muted),
        );
        ui.add_space(8.0);
        widgets::divider(ui);
        ui.add_space(4.0);

        if self.session.data().queue().is_empty() {
            widgets::empty_state(
                ui,
                tr("Очередь пуста"),
                tr("Поставьте студента в очередь из его профиля"),
            );
            return;
        }

        let items: Vec<(usize, crate::models::StudentId, String, String)> = self
            .session
            .data()
            .queue()
            .iter()
            .enumerate()
            .map(|(index, id)| {
                let name = names.get(id).copied().unwrap_or(tr("Без имени")).to_owned();
                let meta = self
                    .session
                    .data()
                    .student(*id)
                    .map(|student| {
                        format!("{} · {}", student.group, student.presence_status().label())
                    })
                    .unwrap_or_else(|| tr("нет данных").to_owned());

                (index, *id, name, meta)
            })
            .collect();

        egui::ScrollArea::vertical()
            .id_salt("queue_list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;

                for (index, id, name, meta) in items {
                    let position = format!("{:02}", index + 1);
                    let row = widgets::Row {
                        title: &name,
                        meta: &meta,
                        led: palette.amber,
                        leading: Some(&position),
                        right: None,
                    };

                    if widgets::list_row(ui, self.selection.selected_student == Some(id), row)
                        .clicked()
                    {
                        self.selection.selected_student = Some(id);
                    }
                }
            });
    }

    pub(crate) fn draw_queue_details(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());

        let Some(student_id) = self.selection.selected_student else {
            widgets::empty_state(
                ui,
                tr("Студент не выбран"),
                tr("Выберите строку в очереди, чтобы увидеть профиль"),
            );
            return;
        };

        let Some(position) = self
            .session
            .data()
            .queue()
            .iter()
            .position(|id| *id == student_id)
        else {
            widgets::empty_state(
                ui,
                tr("Студент не в очереди"),
                tr("Выберите другую строку или вернитесь к списку студентов"),
            );
            return;
        };

        if self.session.data().student(student_id).is_none() {
            self.selection.selected_student = None;
            return;
        }

        let student = self
            .session
            .data()
            .student(student_id)
            .expect("student checked above");

        let name = self
            .session
            .data()
            .student_names()
            .get(&student_id)
            .copied()
            .unwrap_or(tr("Без имени"))
            .to_owned();
        let group = student.group.clone();
        let presence = student.presence_status();
        let task_title = student.task.as_ref().map(|task| task.title.clone());
        let task_status = student.task.as_ref().map(|task| task.status);

        ui.label(RichText::new(&name).size(19.0).strong().color(palette.text));
        ui.label(RichText::new(&group).size(13.0).color(palette.secondary));
        ui.add_space(4.0);
        widgets::status_line(ui, palette.amber, presence.label());

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("#{}", position + 1))
                    .monospace()
                    .size(24.0)
                    .color(palette.text),
            );
            ui.label(
                RichText::new(tr("в очереди"))
                    .size(12.0)
                    .color(palette.muted),
            );
        });

        widgets::section_title(ui, tr("Задание"));
        match task_title {
            Some(title) => {
                ui.label(RichText::new(title).size(14.0).color(palette.text));
                if let Some(status) = task_status {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(status.label())
                            .size(12.0)
                            .color(palette.secondary),
                    );
                }
            }
            None => {
                ui.label(
                    RichText::new(tr("Задание не назначено"))
                        .size(12.0)
                        .color(palette.muted),
                );
            }
        }

        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            if widgets::small_button(ui, tr("Открыть профиль"), ButtonKind::Secondary, true)
                .clicked()
            {
                self.tab = Tab::Students;
            }

            if widgets::small_button(ui, tr("Убрать из очереди"), ButtonKind::Quiet, true).clicked()
            {
                let result = self.dequeue_selected();
                self.report(result, tr("Студент убран из очереди"));
            }
        });
    }
}
