use super::matches_search;

use eframe::egui::RichText;
use jiff::Timestamp;

use crate::i18n::{tr, trf};
use crate::models::{ComputerAvailability, ComputerId, StudentId};
use crate::ui::theme::{Palette, palette};
use crate::ui::widgets::{self, ButtonKind};
use crate::ui::{ClassroomManager, CreateForm};

struct ComputerView {
    name: String,
    room: String,
    description: Option<String>,
    inventory_code: Option<String>,
    mac: Option<String>,
    ip: Option<String>,
    occupied: usize,
    max: usize,
    availability: ComputerAvailability,
    archived: bool,
}

type StudentEntry = (StudentId, String);

impl ClassroomManager {
    pub(crate) fn draw_computers(&mut self, ui: &mut eframe::egui::Ui) {
        let palette = palette(ui.ctx());
        let active = self
            .session
            .data()
            .lab()
            .computers()
            .iter()
            .filter(|computer| !computer.is_archived())
            .count();
        let archived = self.session.data().lab().computers().len() - active;

        self.draw_computers_header(ui, palette, active, archived);

        ui.add_space(8.0);
        widgets::divider(ui);
        ui.add_space(4.0);
        ui.add(
            eframe::egui::TextEdit::singleline(&mut self.filters.computer_search)
                .hint_text(tr("Поиск по имени или аудитории"))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);

        let items = self.computer_list_items(palette);
        self.draw_computer_list(ui, palette, items);
    }

    fn draw_computers_header(
        &mut self,
        ui: &mut eframe::egui::Ui,
        palette: Palette,
        active: usize,
        archived: usize,
    ) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr("Компьютеры"))
                    .size(18.0)
                    .color(palette.text),
            );
            ui.label(
                RichText::new(active.to_string())
                    .monospace()
                    .size(13.0)
                    .color(palette.muted),
            );

            ui.with_layout(
                eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                |ui| {
                    if widgets::button(ui, tr("+ Компьютер"), ButtonKind::Primary, true).clicked()
                    {
                        self.forms.create_form = Some(CreateForm::Computer);
                    }
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.filters.show_archived, tr("Архив"));
                },
            );
        });

        if archived > 0 {
            ui.label(
                RichText::new(trf("В архиве: {0}", &[&archived.to_string()]))
                    .size(12.0)
                    .color(palette.muted),
            );
        }
    }

    fn computer_list_items(
        &self,
        palette: Palette,
    ) -> Vec<(ComputerId, String, String, eframe::egui::Color32, String)> {
        self.session
            .data()
            .lab()
            .computers()
            .iter()
            .filter(|computer| {
                if !self.filters.show_archived && computer.is_archived() {
                    return false;
                }

                matches_search(
                    computer.name(),
                    computer.room(),
                    &self.filters.computer_search,
                )
            })
            .map(|computer| {
                let occupied = computer.students().len();
                let max = computer.max_student();
                let meta = if computer.is_archived() {
                    trf(
                        "Архив · {0} · {1}/{2} · {3}",
                        &[
                            computer.room(),
                            &occupied.to_string(),
                            &max.to_string(),
                            computer.availability().label(),
                        ],
                    )
                } else {
                    trf(
                        "{0} · {1}/{2} · {3}",
                        &[
                            computer.room(),
                            &occupied.to_string(),
                            &max.to_string(),
                            computer.availability().label(),
                        ],
                    )
                };

                (
                    computer.id,
                    computer.name().to_owned(),
                    meta,
                    widgets::computer_led(palette, computer.availability(), occupied, max),
                    format!("{occupied}/{max}"),
                )
            })
            .collect()
    }

    fn draw_computer_list(
        &mut self,
        ui: &mut eframe::egui::Ui,
        palette: Palette,
        items: Vec<(ComputerId, String, String, eframe::egui::Color32, String)>,
    ) {
        if items.is_empty() {
            if self.filters.computer_search.trim().is_empty() {
                widgets::empty_state(
                    ui,
                    tr("Компьютеров пока нет"),
                    tr("Добавьте первый компьютер кнопкой «+ Компьютер»"),
                );
            } else {
                widgets::empty_state(ui, tr("Ничего не найдено"), tr("Измените поисковый запрос"));
            }
            return;
        }

        eframe::egui::ScrollArea::vertical()
            .id_salt("computers_list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;

                for (id, name, meta, led, right) in items {
                    let row = widgets::Row {
                        title: &name,
                        meta: &meta,
                        led,
                        leading: None,
                        right: Some((&right, palette.secondary)),
                    };

                    let selected = self.selection.selected_computer == Some(id);
                    if widgets::list_row(ui, selected, row).clicked() {
                        self.selection.selected_computer = Some(id);
                    }
                }
            });
    }

    pub(crate) fn draw_computers_details(&mut self, ui: &mut eframe::egui::Ui) {
        eframe::egui::ScrollArea::vertical()
            .id_salt("computer_details_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_computer_details_contents(ui));
    }

    fn draw_computer_details_contents(&mut self, ui: &mut eframe::egui::Ui) {
        let palette = palette(ui.ctx());
        let Some(computer_id) = self.selection.selected_computer else {
            widgets::empty_state(
                ui,
                tr("Компьютер не выбран"),
                tr("Выберите строку в списке, чтобы увидеть карточку"),
            );
            return;
        };

        let Some(view) = self.computer_view(computer_id) else {
            self.selection.selected_computer = None;
            return;
        };

        Self::draw_computer_header(ui, &view, palette);
        self.draw_computer_actions(ui, &view, computer_id);
        Self::draw_computer_hardware(ui, &view, palette);

        self.draw_computer_seating(ui, computer_id);
    }

    fn draw_computer_header(ui: &mut eframe::egui::Ui, view: &ComputerView, palette: Palette) {
        ui.label(
            RichText::new(&view.name)
                .size(19.0)
                .strong()
                .color(palette.text),
        );
        ui.label(
            RichText::new(&view.room)
                .size(13.0)
                .color(palette.secondary),
        );
        ui.add_space(4.0);
        widgets::status_line(
            ui,
            widgets::computer_led(palette, view.availability, view.occupied, view.max),
            view.availability.label(),
        );
        ui.label(
            RichText::new(trf(
                "Занято {0} из {1}",
                &[&view.occupied.to_string(), &view.max.to_string()],
            ))
            .monospace()
            .size(12.0)
            .color(palette.muted),
        );
        if view.archived {
            ui.label(
                RichText::new(tr("В архиве"))
                    .size(12.0)
                    .color(palette.muted),
            );
        }
    }

    fn draw_computer_actions(
        &mut self,
        ui: &mut eframe::egui::Ui,
        view: &ComputerView,
        computer_id: ComputerId,
    ) {
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            let toggle_label = if view.availability == ComputerAvailability::Online {
                tr("Выключить")
            } else {
                tr("Включить")
            };
            if widgets::small_button(ui, toggle_label, ButtonKind::Secondary, true).clicked() {
                if view.availability == ComputerAvailability::Online && view.occupied > 0 {
                    self.forms.delete_target =
                        Some(crate::ui::DeleteTarget::OfflineComputer(computer_id));
                } else {
                    let result = self
                        .session
                        .change(|data| data.toggle_computer(computer_id, Timestamp::now()));
                    self.report(result, tr("Состояние компьютера изменено"));
                }
            }

            let can_set_maintenance = view.availability != ComputerAvailability::Maintenance
                && (view.availability == ComputerAvailability::Offline || view.occupied == 0);

            if can_set_maintenance
                && widgets::small_button(ui, tr("В обслуживание"), ButtonKind::Quiet, true)
                    .clicked()
            {
                let result = self.session.change(|data| {
                    data.set_computer_availability(
                        computer_id,
                        ComputerAvailability::Maintenance,
                        Timestamp::now(),
                    )
                });
                self.report(result, tr("Состояние компьютера изменено"));
            }

            if widgets::small_button(ui, tr("Изменить"), ButtonKind::Secondary, true).clicked()
            {
                self.start_computer_edit(computer_id);
            }

            let archive_label = if view.archived {
                tr("Вернуть")
            } else {
                tr("В архив")
            };
            if widgets::small_button(ui, archive_label, ButtonKind::Quiet, true).clicked() {
                let result = self.session.change(|data| {
                    if view.archived {
                        data.restore_computer(computer_id)
                    } else {
                        data.archive_computer(computer_id)
                    }
                });
                let message = if view.archived {
                    tr("Компьютер восстановлен")
                } else {
                    tr("Компьютер в архиве")
                };
                self.report(result, message);
            }

            if widgets::small_button(ui, tr("Удалить"), ButtonKind::Danger, view.occupied == 0)
                .clicked()
            {
                self.forms.delete_target = Some(crate::ui::DeleteTarget::Computer(computer_id));
            }
        });
    }
    fn draw_computer_hardware(ui: &mut eframe::egui::Ui, view: &ComputerView, palette: Palette) {
        widgets::section_title(ui, tr("Оборудование"));
        let mut rows = Vec::new();
        if let Some(description) = view
            .description
            .as_deref()
            .filter(|description| !description.trim().is_empty())
        {
            rows.push((tr("Описание"), description.to_owned()));
        }
        if let Some(code) = view
            .inventory_code
            .as_deref()
            .filter(|code| !code.trim().is_empty())
        {
            rows.push((tr("Инвентарный код"), code.to_owned()));
        }
        if let Some(mac) = view.mac.as_deref().filter(|mac| !mac.trim().is_empty()) {
            rows.push(("MAC", mac.to_owned()));
        }
        if let Some(ip) = view.ip.as_deref().filter(|ip| !ip.trim().is_empty()) {
            rows.push(("IP", ip.to_owned()));
        }

        if rows.is_empty() {
            ui.label(
                RichText::new(tr("Данные об оборудовании не заполнены"))
                    .size(12.0)
                    .color(palette.muted),
            );
        } else {
            widgets::label_value_grid(ui, "computer_hardware", &rows, 112.0);
        }
    }

    fn computer_view(&self, computer_id: ComputerId) -> Option<ComputerView> {
        let computer = self.session.data().computer(computer_id)?;

        Some(ComputerView {
            name: computer.name().to_owned(),
            room: computer.room().to_owned(),
            description: computer.description().map(str::to_owned),
            inventory_code: computer.inventory_code().map(str::to_owned),
            mac: computer.mac().map(str::to_owned),
            ip: computer.ip().map(str::to_owned),
            occupied: computer.students().len(),
            max: computer.max_student(),
            availability: computer.availability(),
            archived: computer.is_archived(),
        })
    }

    pub(crate) fn draw_computer_seating(
        &mut self,
        ui: &mut eframe::egui::Ui,
        computer_id: ComputerId,
    ) {
        let palette = palette(ui.ctx());
        let Some((seated, eligible)) = self.seating_lists(computer_id) else {
            return;
        };

        self.draw_seated_list(ui, palette, computer_id, &seated);
        self.draw_seat_picker(ui, palette, computer_id, &eligible);
    }

    fn seating_lists(
        &self,
        computer_id: ComputerId,
    ) -> Option<(Vec<StudentEntry>, Vec<StudentEntry>)> {
        let data = self.session.data();
        let computer = data.computer(computer_id)?;

        let names = data.student_names();
        let seated: Vec<(StudentId, String)> = computer
            .students()
            .iter()
            .map(|id| {
                (
                    *id,
                    names
                        .get(id)
                        .copied()
                        .unwrap_or_else(|| tr("Без имени"))
                        .to_owned(),
                )
            })
            .collect();
        let eligible: Vec<(StudentId, String)> = data
            .roster()
            .students()
            .iter()
            .filter(|student| computer.can_seat(student).is_ok())
            .map(|student| {
                (
                    student.id,
                    names
                        .get(&student.id)
                        .copied()
                        .unwrap_or_else(|| tr("Без имени"))
                        .to_owned(),
                )
            })
            .collect();

        Some((seated, eligible))
    }

    fn draw_seated_list(
        &mut self,
        ui: &mut eframe::egui::Ui,
        palette: Palette,
        computer_id: ComputerId,
        seated: &[StudentEntry],
    ) {
        widgets::section_title(ui, tr("За компьютером"));
        if seated.is_empty() {
            ui.label(
                RichText::new(tr("Никого нет"))
                    .size(12.0)
                    .color(palette.muted),
            );
        } else {
            for (student_id, name) in seated {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).size(13.0).color(palette.text));
                    ui.with_layout(
                        eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                        |ui| {
                            if widgets::small_button(ui, tr("Освободить"), ButtonKind::Quiet, true)
                                .clicked()
                            {
                                let result = self.unassign_from(computer_id, *student_id);
                                self.report(result, tr("Студент освобождён и поставлен в очередь"));
                            }
                        },
                    );
                });
            }
        }
    }

    fn draw_seat_picker(
        &mut self,
        ui: &mut eframe::egui::Ui,
        palette: Palette,
        computer_id: ComputerId,
        eligible: &[StudentEntry],
    ) {
        widgets::section_title(ui, tr("Посадить студента"));
        if eligible.is_empty() {
            ui.label(
                RichText::new(tr("Нет свободных студентов"))
                    .size(12.0)
                    .color(palette.muted),
            );
            return;
        }

        let selected_name = eligible
            .iter()
            .find(|(id, _)| Some(*id) == self.selection.selected_student)
            .map(|(_, name)| name.as_str())
            .unwrap_or_else(|| tr("Выберите студента"));

        eframe::egui::ComboBox::from_id_salt("seat_student")
            .width(ui.available_width())
            .selected_text(selected_name)
            .show_ui(ui, |ui| {
                for (id, name) in eligible {
                    ui.selectable_value(&mut self.selection.selected_student, Some(*id), name);
                }
            });

        ui.add_space(6.0);
        let can_seat = eligible
            .iter()
            .any(|(id, _)| Some(*id) == self.selection.selected_student);

        if widgets::button(ui, tr("Посадить"), ButtonKind::Primary, can_seat).clicked() {
            let result = self.assign_to(computer_id);
            self.report(result, tr("Студент назначен"));
        }
    }
}
