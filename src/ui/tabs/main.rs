use std::collections::HashMap;

use eframe::egui;
use eframe::egui::{
    Align, Align2, CursorIcon, FontId, Layout, RichText, Sense, Stroke, StrokeKind,
};
use jiff::Timestamp;

use crate::i18n::{tr, trf};
use crate::logic::layout;
use crate::models::{Computer, ComputerAvailability, ComputerId, Student, StudentId};
use crate::ui::ClassroomManager;
use crate::ui::theme::{Palette, palette};
use crate::ui::widgets::{self, ButtonKind};

#[derive(Clone, Copy)]
enum ComputerState {
    Free,
    Partial,
    Full,
    Offline,
    Maintenance,
}

impl ComputerState {
    fn of(computer: &Computer) -> Self {
        let occupied = computer.students().len();

        match computer.availability() {
            ComputerAvailability::Offline => Self::Offline,
            ComputerAvailability::Maintenance => Self::Maintenance,
            ComputerAvailability::Online if occupied == 0 => Self::Free,
            ComputerAvailability::Online if occupied < computer.max_student() => Self::Partial,
            ComputerAvailability::Online => Self::Full,
        }
    }

    fn color(self, palette: Palette) -> egui::Color32 {
        match self {
            Self::Free => palette.green,
            Self::Partial => palette.amber,
            Self::Full => palette.red,
            Self::Offline => palette.gray,
            Self::Maintenance => palette.yellow,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Free => tr("Свободен"),
            Self::Partial => tr("Есть места"),
            Self::Full => tr("Занят"),
            Self::Offline => ComputerAvailability::Offline.label(),
            Self::Maintenance => ComputerAvailability::Maintenance.label(),
        }
    }
}

struct MapView<'a> {
    cells: HashMap<(u64, u64), &'a Computer>,
    students: HashMap<StudentId, &'a Student>,
    names: HashMap<StudentId, &'a str>,
    columns: u64,
    rows: u64,
}

impl<'a> MapView<'a> {
    fn build(manager: &'a ClassroomManager) -> Self {
        let data = manager.session.data();
        let computers: HashMap<ComputerId, &Computer> = data
            .lab()
            .computers()
            .iter()
            .map(|computer| (computer.id, computer))
            .collect();

        let students: HashMap<StudentId, &Student> = data
            .roster()
            .students()
            .iter()
            .map(|student| (student.id, student))
            .collect();

        let names = data.student_names();
        let mut cells = HashMap::new();
        let mut columns = 1;
        let mut rows = 1;

        for position in &data.lab().room_layout().positions {
            let Some(computer) = computers.get(&position.computer_id).copied() else {
                continue;
            };

            if computer.is_archived() {
                continue;
            }

            columns = columns.max(layout::bounded_extent(position.grid_x, 1));
            rows = rows.max(layout::bounded_extent(position.grid_y, 1));

            cells.insert((position.grid_x, position.grid_y), computer);
        }

        Self {
            cells,
            students,
            names,
            columns,
            rows,
        }
    }

    fn get(&self, grid_x: u64, grid_y: u64) -> Option<&'a Computer> {
        self.cells.get(&(grid_x, grid_y)).copied()
    }

    fn draw_tooltip(&self, ui: &mut egui::Ui, computer: &Computer) {
        let state = ComputerState::of(computer);
        let mut text = format!(
            "{} · {} · {} · {}/{}",
            computer.name(),
            computer.room(),
            state.label(),
            computer.students().len(),
            computer.max_student()
        );

        if let Some(code) = &computer.inventory_code() {
            text.push('\n');
            text.push_str(&trf("Инв. {0}", &[code]));
        }

        if let Some(mac) = &computer.mac() {
            text.push_str(&format!("\nMAC {mac}"));
        }

        if let Some(ip) = &computer.ip() {
            text.push_str(&format!("\nIP {ip}"));
        }

        for student_id in computer.students() {
            let Some(student) = self.students.get(student_id) else {
                continue;
            };

            let name = self.names.get(student_id).copied().unwrap_or("");

            match student.task() {
                Some(task) => text.push_str(&format!(
                    "\n{name} — {} ({})",
                    task.title,
                    task.status.label()
                )),
                None => {
                    text.push('\n');
                    text.push_str(&trf("{0} — без задания", &[name]));
                }
            }
        }

        ui.label(text);
    }
}

struct ComputerCard {
    name: String,
    room: String,
    description: Option<String>,
    inventory_code: Option<String>,
    mac: Option<String>,
    ip: Option<String>,
    occupied: usize,
    max: usize,
    availability: ComputerAvailability,
}

struct RailStats {
    total_seats: usize,
    occupied: usize,
    offline: usize,
    maintenance: usize,
    queue_len: usize,
    preview: String,
}

impl ClassroomManager {
    pub(crate) fn draw_main(&mut self, ui: &mut egui::Ui) {
        let rail_width = 300.0;
        let gap = 24.0;
        let height = ui.available_height();

        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(rail_width, height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(rail_width);
                    egui::ScrollArea::vertical()
                        .id_salt("main_rail")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.draw_summary_rail(ui));
                },
            );

            ui.add_space(gap);

            let map_width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(map_width, height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(map_width);
                    self.draw_map_column(ui);
                },
            );
        });
    }

    fn draw_map_column(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let active = self
            .session
            .data()
            .lab()
            .computers()
            .iter()
            .filter(|computer| !computer.is_archived())
            .count();

        ui.label(
            RichText::new(tr("Карта класса"))
                .size(18.0)
                .color(palette.text),
        );
        ui.label(
            RichText::new(tr("Перетащите плитку, чтобы переместить компьютер"))
                .size(12.0)
                .color(palette.muted),
        );
        ui.add_space(16.0);

        if active == 0 {
            widgets::empty_state(
                ui,
                tr("Карта пуста"),
                tr("Добавьте компьютер на вкладке «Компьютеры»"),
            );
            return;
        }

        let mut selected = self.selection.selected_computer;
        let mut moved = None;

        {
            let map = MapView::build(self);
            draw_cells(ui, &map, &mut selected, &mut moved);
        }

        self.selection.selected_computer = selected;

        if let Some((computer_id, grid_x, grid_y)) = moved {
            let result = self
                .session
                .change(|data| data.move_computer(computer_id, grid_x, grid_y));
            self.report(result, tr("Компьютер перемещён"));
        }

        ui.add_space(18.0);
        draw_legend(ui);
    }

    fn draw_summary_rail(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        let stats = self.rail_stats();

        ui.label(RichText::new(tr("Сводка")).size(13.0).color(palette.muted));
        let free_seats = stats.total_seats.saturating_sub(stats.occupied).to_string();
        ui.add_space(8.0);

        widgets::stat_card(
            ui,
            ui.available_width(),
            tr("Занятые места"),
            &format!("{}/{}", stats.occupied, stats.total_seats),
            &trf("Свободно {0}", &[&free_seats]),
            Some(if stats.total_seats == 0 {
                0.0
            } else {
                stats.occupied as f32 / stats.total_seats as f32
            }),
        );
        ui.add_space(10.0);

        widgets::stat_card(
            ui,
            ui.available_width(),
            tr("Очередь"),
            &stats.queue_len.to_string(),
            &stats.preview,
            None,
        );
        let off = stats.offline.to_string();
        let maint = stats.maintenance.to_string();
        ui.add_space(10.0);

        widgets::stat_card(
            ui,
            ui.available_width(),
            tr("Недоступно"),
            &(stats.offline + stats.maintenance).to_string(),
            &trf("{0} выключено · {1} на обслуживании", &[&off, &maint]),
            None,
        );

        ui.add_space(22.0);
        self.draw_selected_card(ui);
    }

    fn rail_stats(&self) -> RailStats {
        let mut total_seats = 0;
        let mut occupied = 0;
        let mut offline = 0;
        let mut maintenance = 0;

        let data = self.session.data();

        for computer in data
            .lab()
            .computers()
            .iter()
            .filter(|computer| !computer.is_archived())
        {
            total_seats += computer.max_student();
            occupied += computer.students().len();

            match computer.availability() {
                ComputerAvailability::Offline => offline += 1,
                ComputerAvailability::Maintenance => maintenance += 1,
                ComputerAvailability::Online => {}
            }
        }

        let queue_len = data.queue().len();
        let names = data.student_names();
        let names: Vec<&str> = data
            .queue()
            .iter()
            .take(3)
            .map(|id| names.get(id).copied().unwrap_or("—"))
            .collect();

        let preview = if names.is_empty() {
            tr("Никого").to_owned()
        } else {
            names.join(", ")
        };

        RailStats {
            total_seats,
            occupied,
            offline,
            maintenance,
            queue_len,
            preview,
        }
    }

    fn draw_selected_card(&mut self, ui: &mut egui::Ui) {
        let palette = palette(ui.ctx());
        ui.label(
            RichText::new(tr("Выбранный компьютер"))
                .size(13.0)
                .color(palette.muted),
        );
        ui.add_space(8.0);

        let Some(computer_id) = self.selection.selected_computer else {
            card_frame(palette).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(tr("Компьютер не выбран"))
                        .size(13.0)
                        .color(palette.secondary),
                );
                ui.label(
                    RichText::new(tr("Нажмите на плитку на карте"))
                        .size(12.0)
                        .color(palette.muted),
                );
            });
            return;
        };

        let exists = self
            .session
            .data()
            .computer(computer_id)
            .is_some_and(|computer| !computer.is_archived());

        if !exists {
            self.selection.selected_computer = None;
            return;
        }

        let view = {
            let Some(computer) = self.session.data().computer(computer_id) else {
                return;
            };

            ComputerCard {
                name: computer.name().to_owned(),
                room: computer.room().to_owned(),
                description: computer.description().map(str::to_owned),
                inventory_code: computer.inventory_code().map(str::to_owned),
                mac: computer.mac().map(str::to_owned),
                ip: computer.ip().map(str::to_owned),
                occupied: computer.students().len(),
                max: computer.max_student(),
                availability: computer.availability(),
            }
        };

        card_frame(palette).show(ui, |ui| {
            self.draw_selected_card_contents(ui, computer_id, &view, palette);
        });
    }

    fn draw_selected_card_contents(
        &mut self,
        ui: &mut egui::Ui,
        computer_id: ComputerId,
        view: &ComputerCard,
        palette: Palette,
    ) {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;

        draw_card_header(ui, view, palette);
        draw_card_details(ui, view, palette);

        ui.add_space(4.0);
        self.draw_card_actions(ui, computer_id, view);
        self.draw_computer_seating(ui, computer_id);
    }

    fn draw_card_actions(
        &mut self,
        ui: &mut egui::Ui,
        computer_id: ComputerId,
        view: &ComputerCard,
    ) {
        ui.horizontal(|ui| {
            let toggle = if view.availability == ComputerAvailability::Online {
                tr("Выключить")
            } else {
                tr("Включить")
            };

            if widgets::small_button(ui, toggle, ButtonKind::Secondary, true).clicked() {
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

            if widgets::small_button(ui, tr("Изменить"), ButtonKind::Quiet, true).clicked()
            {
                self.start_computer_edit(computer_id);
            }
        });
    }
}

fn draw_card_header(ui: &mut egui::Ui, view: &ComputerCard, palette: Palette) {
    ui.horizontal(|ui| {
        led(
            ui,
            widgets::computer_led(palette, view.availability, view.occupied, view.max),
        );
        ui.label(
            RichText::new(&view.name)
                .size(15.0)
                .strong()
                .color(palette.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{}/{}", view.occupied, view.max))
                    .monospace()
                    .size(13.0)
                    .color(palette.secondary),
            );
        });
    });
    ui.label(
        RichText::new(format!("{} · {}", view.room, view.availability.label()))
            .size(12.0)
            .color(palette.muted),
    );
}

fn draw_card_details(ui: &mut egui::Ui, view: &ComputerCard, palette: Palette) {
    let mut rows = Vec::new();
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
    if !rows.is_empty() {
        ui.add_space(4.0);
        widgets::label_value_grid(ui, "rail_computer_details", &rows, 108.0);
    }

    if let Some(description) = view
        .description
        .as_deref()
        .filter(|description| !description.trim().is_empty())
    {
        ui.add_space(2.0);
        ui.label(
            RichText::new(description)
                .size(12.0)
                .color(palette.secondary),
        );
    }
}

fn card_frame(palette: Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.hairline))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
}

fn led(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

fn draw_cells(
    ui: &mut egui::Ui,
    map: &MapView,
    selected: &mut Option<ComputerId>,
    moved: &mut Option<(ComputerId, u64, u64)>,
) {
    let palette = palette(ui.ctx());
    let dragging = egui::DragAndDrop::has_payload_of_type::<ComputerId>(ui.ctx());
    let rows = layout::bounded_extent(map.rows, u64::from(dragging));
    let columns = layout::bounded_extent(map.columns, u64::from(dragging));

    egui::Grid::new("classroom_map")
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for grid_y in 0..rows {
                for grid_x in 0..columns {
                    match map.get(grid_x, grid_y) {
                        Some(computer) => {
                            let id = computer.id;
                            let is_selected = *selected == Some(id);

                            let drag = ui.dnd_drag_source(
                                egui::Id::unique(("computer", id.0)),
                                id,
                                |ui| draw_tile(ui, computer, is_selected, palette),
                            );

                            if drag.inner.clicked() {
                                *selected = Some(id);
                            }

                            drag.inner.on_hover_ui(|ui| map.draw_tooltip(ui, computer));
                        }
                        None => {
                            let (inner, dropped) = ui.dnd_drop_zone::<ComputerId, _>(
                                egui::Frame::NONE.fill(palette.bg),
                                |ui| draw_empty_cell(ui, dragging, palette),
                            );

                            if inner.inner.clicked() {
                                *selected = None;
                            }

                            if let Some(id) = dropped {
                                *moved = Some((*id, grid_x, grid_y));
                            }
                        }
                    }
                }

                ui.end_row();
            }
        });
}

fn draw_tile(
    ui: &mut egui::Ui,
    computer: &Computer,
    selected: bool,
    palette: Palette,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(96.0, 64.0), Sense::click());
    let hovered = response.hovered();

    let fill = if selected {
        widgets::blend(palette.card, palette.accent, 0.10)
    } else if hovered {
        palette.raised
    } else {
        palette.card
    };
    let stroke = if selected {
        Stroke::new(1.5, palette.accent)
    } else if hovered {
        Stroke::new(1.0, palette.hairline_strong)
    } else {
        Stroke::new(1.0, palette.hairline)
    };

    let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
    painter.rect(rect, 10.0, fill, stroke, StrokeKind::Inside);
    painter.circle_filled(
        egui::pos2(rect.right() - 13.0, rect.top() + 13.0),
        3.5,
        ComputerState::of(computer).color(palette),
    );
    painter.text(
        egui::pos2(rect.left() + 12.0, rect.top() + 10.0),
        Align2::LEFT_TOP,
        computer.name(),
        FontId::proportional(13.0),
        palette.text,
    );
    painter.text(
        egui::pos2(rect.left() + 12.0, rect.bottom() - 10.0),
        Align2::LEFT_BOTTOM,
        format!("{}/{}", computer.students().len(), computer.max_student()),
        FontId::monospace(12.0),
        palette.secondary,
    );

    response.on_hover_cursor(CursorIcon::Grab)
}

fn draw_empty_cell(ui: &mut egui::Ui, dragging: bool, palette: Palette) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(96.0, 64.0), Sense::click());

    if dragging {
        ui.painter().rect_stroke(
            rect,
            10.0,
            Stroke::new(1.0, palette.hairline),
            StrokeKind::Inside,
        );
    }

    response
}

fn draw_legend(ui: &mut egui::Ui) {
    let palette = palette(ui.ctx());

    ui.horizontal_wrapped(|ui| {
        for state in [
            ComputerState::Free,
            ComputerState::Partial,
            ComputerState::Full,
            ComputerState::Offline,
            ComputerState::Maintenance,
        ] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                led(ui, state.color(palette));
                ui.label(
                    RichText::new(state.label())
                        .size(12.0)
                        .color(palette.secondary),
                );
            });
            ui.add_space(10.0);
        }
    });
}
