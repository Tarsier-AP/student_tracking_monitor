use std::collections::HashMap;

use eframe::egui;

use crate::logic::layout;
use crate::models::{
    Computer, ComputerAvailability, ComputerId, PresenceStatus, Student, StudentId,
};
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
        let occupied = computer.current_students.len();

        match computer.availability {
            ComputerAvailability::Offline => Self::Offline,
            ComputerAvailability::Maintenance => Self::Maintenance,
            ComputerAvailability::Online if occupied == 0 => Self::Free,
            ComputerAvailability::Online if occupied < computer.max_student => Self::Partial,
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

struct Cell {
    computer_id: ComputerId,
    name: String,
    color: egui::Color32,
    tooltip: String,
}

impl Cell {
    fn new(
        computer: &Computer,
        students: &HashMap<StudentId, &Student>,
        names: &HashMap<StudentId, String>,
    ) -> Self {
        let state = ComputerState::of(computer);
        let mut tooltip = format!(
            "{} · {} · {} · {}/{}",
            computer.name,
            computer.room,
            state.label(),
            computer.current_students.len(),
            computer.max_student
        );

        if let Some(code) = &computer.inventory_code {
            tooltip.push_str(&format!("\nинв. {code}"));
        }

        if let Some(ip) = &computer.ip {
            tooltip.push_str(&format!("\nIP {ip}"));
        }

        for student_id in &computer.current_students {
            let Some(student) = students.get(student_id) else {
                continue;
            };

            let name = names.get(student_id).map(String::as_str).unwrap_or("");

            match &student.task {
                Some(task) => tooltip.push_str(&format!(
                    "\n{name} — {} ({})",
                    task.title,
                    task.status.label()
                )),
                None => tooltip.push_str(&format!("\n{name} — без задания")),
            }
        }

        Self {
            computer_id: computer.id,
            name: computer.name.clone(),
            color: state.color(),
            tooltip,
        }
    }
}

struct MapView {
    cells: HashMap<(u64, u64), Cell>,
}

impl MapView {
    fn build(manager: &ClassroomManager) -> Self {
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

        let names = manager.student_names();
        let mut cells = HashMap::new();

        for position in &manager.data.room_layout.positions {
            let Some(computer) = computers.get(&position.computer_id) else {
                continue;
            };

            if computer.is_archived {
                continue;
            }

            cells.insert(
                (position.grid_x, position.grid_y),
                Cell::new(computer, &students, &names),
            );
        }

        Self { cells }
    }

    fn columns(&self) -> u64 {
        let max_x = self
            .cells
            .keys()
            .map(|(grid_x, _)| *grid_x)
            .max()
            .unwrap_or(0);

        layout::GRID_SIZE.max(max_x + 1)
    }

    fn rows(&self) -> u64 {
        self.cells
            .keys()
            .map(|(_, grid_y)| *grid_y)
            .max()
            .unwrap_or(0)
            + 1
    }

    fn get(&self, grid_x: u64, grid_y: u64) -> Option<&Cell> {
        self.cells.get(&(grid_x, grid_y))
    }
}

impl ClassroomManager {
    pub(crate) fn draw_main(&mut self, ui: &mut egui::Ui) {
        ui.heading("Карта класса");

        let map = MapView::build(self);
        let columns = map.columns();
        let rows = map.rows();

        egui::Grid::new("classroom_map")
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for grid_y in 0..rows {
                    for grid_x in 0..columns {
                        match map.get(grid_x, grid_y) {
                            Some(cell) => self.draw_computer_cell(ui, cell),
                            None => {
                                let response =
                                    ui.add_sized([110.0, 70.0], egui::Button::new("").frame(false));

                                if response.clicked() {
                                    self.selected_computer = None;
                                }
                            }
                        }
                    }

                    ui.end_row();
                }
            });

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
                .computers
                .iter()
                .any(|computer| computer.id == computer_id && !computer.is_archived);

            if exists {
                self.draw_computer_panel(ui, computer_id);
            } else {
                self.selected_computer = None;
            }
        } else {
            ui.label("Выберите компьютер на карте");
        }
    }

    fn draw_computer_cell(&mut self, ui: &mut egui::Ui, cell: &Cell) {
        let label = if self.selected_computer == Some(cell.computer_id) {
            format!("▶ {}", cell.name)
        } else {
            cell.name.clone()
        };

        let response = ui.add_sized([110.0, 70.0], egui::Button::new(label).fill(cell.color));

        if response.clicked() {
            self.selected_computer = Some(cell.computer_id);
        }

        response.on_hover_text(cell.tooltip.as_str());
    }

    fn draw_computer_panel(&mut self, ui: &mut egui::Ui, computer_id: ComputerId) {
        let Some(computer) = self
            .data
            .computers
            .iter()
            .find(|computer| computer.id == computer_id)
        else {
            return;
        };

        let name = computer.name.clone();
        let room = computer.room.clone();
        let description = computer.description.clone();
        let occupied = computer.current_students.len();
        let max = computer.max_student;
        let availability = computer.availability;
        let seated_ids = computer.current_students.clone();

        let names = self.student_names();

        let seated: Vec<(StudentId, String)> = seated_ids
            .iter()
            .map(|id| (*id, names.get(id).cloned().unwrap_or_default()))
            .collect();

        ui.horizontal(|ui| {
            ui.strong(format!("{name} · {room} · {occupied}/{max}"));

            let toggle_label = if availability == ComputerAvailability::Online {
                "Выключить"
            } else {
                "Включить"
            };

            if ui.button(toggle_label).clicked() {
                let result = self.toggle_by_id(computer_id);
                self.report(result, "Состояние компьютера изменено");
            }
        });

        if let Some(description) = description.filter(|description| !description.trim().is_empty())
        {
            ui.label(description);
        }

        for (student_id, student_name) in seated {
            ui.horizontal(|ui| {
                ui.label(student_name);

                if ui.button("Освободить").clicked() {
                    let result = self.unassign(student_id);
                    self.report(result, "Студент освобождён и поставлен в очередь");
                }
            });
        }

        let eligible: Vec<StudentId> = self
            .data
            .students
            .iter()
            .filter(|student| {
                !student.is_archived
                    && student.presence_status != PresenceStatus::AtComputer
                    && !seated_ids.contains(&student.id)
            })
            .map(|student| student.id)
            .collect();

        ui.horizontal(|ui| {
            let selected_name = self
                .selected_student
                .filter(|id| eligible.contains(id))
                .and_then(|id| names.get(&id).cloned())
                .unwrap_or_else(|| String::from("Выберите студента"));

            egui::ComboBox::from_id_salt("seat_student")
                .selected_text(selected_name)
                .show_ui(ui, |ui| {
                    for id in &eligible {
                        let name = names.get(id).cloned().unwrap_or_default();
                        ui.selectable_value(&mut self.selected_student, Some(*id), name);
                    }
                });

            let can_seat = self
                .selected_student
                .is_some_and(|id| eligible.contains(&id))
                && availability == ComputerAvailability::Online
                && occupied < max;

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
