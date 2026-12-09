use std::collections::HashMap;

use chrono::Utc;
use eframe::egui;

use crate::logic::layout;
use crate::models::{Computer, ComputerAvailability, ComputerId, Student, StudentId};
use crate::ui::ClassroomManager;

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

    fn color(self) -> egui::Color32 {
        match self {
            Self::Free => egui::Color32::from_rgb(40, 140, 70),
            Self::Partial => egui::Color32::from_rgb(200, 120, 20),
            Self::Full => egui::Color32::from_rgb(180, 50, 50),
            Self::Offline => egui::Color32::from_rgb(90, 90, 90),
            Self::Maintenance => egui::Color32::from_rgb(190, 170, 30),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Free => "свободен",
            Self::Partial => "есть места",
            Self::Full => "занят",
            Self::Offline => "выключен",
            Self::Maintenance => "обслуживание",
        }
    }
}

struct Cell<'a> {
    computer: &'a Computer,
    color: egui::Color32,
}

struct MapView<'a> {
    cells: HashMap<(u64, u64), Cell<'a>>,
    students: HashMap<StudentId, &'a Student>,
    names: HashMap<StudentId, &'a str>,
    columns: u64,
    rows: u64,
}

impl<'a> MapView<'a> {
    fn build(manager: &'a ClassroomManager) -> Self {
        let computers: HashMap<ComputerId, &Computer> = manager
            .data
            .computers
            .iter()
            .map(|computer| (computer.id, computer))
            .collect();

        let students: HashMap<StudentId, &Student> = manager
            .data
            .students
            .iter()
            .map(|student| (student.id, student))
            .collect();

        let names = manager.data.student_names();
        let mut cells = HashMap::new();
        let mut columns = layout::GRID_SIZE;
        let mut rows = 1;

        for position in &manager.data.room_layout.positions {
            let Some(computer) = computers.get(&position.computer_id).copied() else {
                continue;
            };

            if computer.is_archived() {
                continue;
            }

            columns = columns.max(position.grid_x + 1);
            rows = rows.max(position.grid_y + 1);

            cells.insert(
                (position.grid_x, position.grid_y),
                Cell {
                    computer,
                    color: ComputerState::of(computer).color(),
                },
            );
        }

        Self {
            cells,
            students,
            names,
            columns,
            rows,
        }
    }

    fn get(&self, grid_x: u64, grid_y: u64) -> Option<&Cell<'a>> {
        self.cells.get(&(grid_x, grid_y))
    }

    /// Вызывается только для наведённой клетки, поэтому `format!` не стоит ничего в покое.
    fn draw_tooltip(&self, ui: &mut egui::Ui, computer: &Computer) {
        let state = ComputerState::of(computer);
        let mut text = format!(
            "{} · {} · {} · {}/{}",
            computer.name,
            computer.room,
            state.label(),
            computer.students().len(),
            computer.max_student()
        );

        if let Some(code) = &computer.inventory_code {
            text.push_str(&format!("\nинв. {code}"));
        }

        if let Some(mac) = &computer.mac {
            text.push_str(&format!("\nMAC {mac}"));
        }

        if let Some(ip) = &computer.ip {
            text.push_str(&format!("\nIP {ip}"));
        }

        for student_id in computer.students() {
            let Some(student) = self.students.get(student_id) else {
                continue;
            };

            let name = self.names.get(student_id).copied().unwrap_or("");

            match &student.task {
                Some(task) => text.push_str(&format!(
                    "\n{name} — {} ({})",
                    task.title,
                    task.status.label()
                )),
                None => text.push_str(&format!("\n{name} — без задания")),
            }
        }

        ui.label(text);
    }
}

fn draw_cells(
    ui: &mut egui::Ui,
    map: &MapView,
    selected: &mut Option<ComputerId>,
    moved: &mut Option<(ComputerId, u64, u64)>,
) {
    let dragging = egui::DragAndDrop::has_payload_of_type::<ComputerId>(ui.ctx());
    let rows = map.rows + u64::from(dragging);
    let columns = map.columns + u64::from(dragging);

    egui::Grid::new("classroom_map")
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for grid_y in 0..rows {
                for grid_x in 0..columns {
                    match map.get(grid_x, grid_y) {
                        Some(cell) => {
                            let label = if *selected == Some(cell.computer.id) {
                                format!("▶ {}", cell.computer.name)
                            } else {
                                cell.computer.name.clone()
                            };

                            let id = cell.computer.id;

                            let drag = ui.dnd_drag_source(
                                egui::Id::unique(("computer", id.0)),
                                id,
                                |ui| {
                                    ui.add_sized(
                                        [110.0, 70.0],
                                        egui::Button::new(label).fill(cell.color),
                                    )
                                },
                            );

                            if drag.inner.clicked() {
                                *selected = Some(id);
                            }

                            drag.inner
                                .on_hover_ui(|ui| map.draw_tooltip(ui, cell.computer));
                        }
                        None => {
                            let (inner, dropped) =
                                ui.dnd_drop_zone::<ComputerId, _>(egui::Frame::NONE, |ui| {
                                    ui.add_sized([110.0, 70.0], egui::Button::new("").frame(false))
                                });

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

impl ClassroomManager {
    pub(crate) fn draw_main(&mut self, ui: &mut egui::Ui) {
        ui.heading("Карта класса");

        let mut selected = self.selected_computer;
        let mut moved = None;

        {
            let map = MapView::build(self);
            draw_cells(ui, &map, &mut selected, &mut moved);
        }

        self.selected_computer = selected;

        if let Some((computer_id, grid_x, grid_y)) = moved {
            let result = self
                .data
                .room_layout
                .move_position(computer_id, grid_x, grid_y);
            self.report(result, "Компьютер перемещён");
        }

        ui.separator();

        ui.horizontal_wrapped(|ui| {
            for state in [
                ComputerState::Free,
                ComputerState::Partial,
                ComputerState::Full,
                ComputerState::Offline,
                ComputerState::Maintenance,
            ] {
                ui.colored_label(state.color(), format!("■ {}", state.label()));
            }
        });

        ui.separator();

        if let Some(computer_id) = self.selected_computer {
            let exists = self
                .data
                .computer(computer_id)
                .is_some_and(|computer| !computer.is_archived());

            if exists {
                self.draw_computer_panel(ui, computer_id);
            } else {
                self.selected_computer = None;
            }
        } else {
            ui.label("Выберите компьютер на карте");
        }
    }

    fn draw_computer_panel(&mut self, ui: &mut egui::Ui, computer_id: ComputerId) {
        let Some(computer) = self.data.computer(computer_id) else {
            return;
        };

        let name = computer.name.clone();
        let room = computer.room.clone();
        let description = computer.description.clone();
        let inventory_code = computer.inventory_code.clone();
        let mac = computer.mac.clone();
        let ip = computer.ip.clone();
        let occupied = computer.students().len();
        let max = computer.max_student();
        let availability = computer.availability();
        let seated_ids = computer.students().to_vec();

        let names = self.data.student_names();

        let seated: Vec<(StudentId, String)> = seated_ids
            .iter()
            .map(|id| (*id, names.get(id).copied().unwrap_or("").to_owned()))
            .collect();

        let eligible: Vec<(StudentId, String)> = self
            .data
            .students
            .iter()
            .filter(|student| computer.can_seat(student).is_ok())
            .map(|student| {
                (
                    student.id,
                    names.get(&student.id).copied().unwrap_or("").to_owned(),
                )
            })
            .collect();

        ui.horizontal(|ui| {
            ui.strong(format!("{name} · {room} · {occupied}/{max}"));

            let toggle_label = if availability == ComputerAvailability::Online {
                "Выключить"
            } else {
                "Включить"
            };

            if ui.button(toggle_label).clicked() {
                let result = self.data.toggle_computer(computer_id, Utc::now());
                self.report(result, "Состояние компьютера изменено");
            }
        });

        if let Some(description) = description.filter(|description| !description.trim().is_empty())
        {
            ui.label(description);
        }

        if let Some(code) = inventory_code.filter(|code| !code.trim().is_empty()) {
            ui.label(format!("инв. {code}"));
        }

        if let Some(mac) = mac.filter(|mac| !mac.trim().is_empty()) {
            ui.label(format!("MAC {mac}"));
        }

        if let Some(ip) = ip.filter(|ip| !ip.trim().is_empty()) {
            ui.label(format!("IP {ip}"));
        }

        for (student_id, student_name) in &seated {
            ui.horizontal(|ui| {
                ui.label(student_name.as_str());

                if ui.button("Освободить").clicked() {
                    let result = self.unassign_from(computer_id, *student_id);
                    self.report(result, "Студент освобождён и поставлен в очередь");
                }
            });
        }

        ui.horizontal(|ui| {
            let selected_name = eligible
                .iter()
                .find(|(id, _)| Some(*id) == self.selected_student)
                .map(|(_, name)| name.as_str())
                .unwrap_or("Выберите студента");

            egui::ComboBox::from_id_salt("seat_student")
                .selected_text(selected_name)
                .show_ui(ui, |ui| {
                    for (id, name) in &eligible {
                        ui.selectable_value(&mut self.selected_student, Some(*id), name.as_str());
                    }
                });

            let can_seat = eligible
                .iter()
                .any(|(id, _)| Some(*id) == self.selected_student);

            if ui
                .add_enabled(can_seat, egui::Button::new("Посадить"))
                .clicked()
            {
                let result = self.assign_to(computer_id);
                self.report(result, "Студент назначен");
            }
        });
    }
}
