use std::collections::HashSet;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::i18n::tr;
use crate::logic::layout;
use crate::models::{
    Computer, ComputerAvailability, ComputerDetails, ComputerId, ComputerPosition, RoomLayout,
    Student, WaitingQueue,
};

/// Компьютеры и их раскладка вместе со счётчиком id.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lab {
    pub computers: Vec<Computer>,
    pub room_layout: RoomLayout,
    pub(crate) next_computer_id: u64,
}

impl Lab {
    // MARK: ID-counter

    pub fn new_computer_id(&mut self) -> ComputerId {
        self.next_computer_id = self.next_computer_id.max(
            self.computers
                .iter()
                .map(|computer| computer.id.0)
                .max()
                .unwrap_or(0),
        ) + 1;
        ComputerId(self.next_computer_id)
    }

    // MARK: Lookup

    pub(crate) fn computer_index(&self, id: ComputerId) -> Option<usize> {
        self.computers
            .binary_search_by_key(&id.0, |computer| computer.id.0)
            .ok()
    }

    pub fn computer(&self, id: ComputerId) -> Option<&Computer> {
        self.computer_index(id).map(|index| &self.computers[index])
    }

    pub fn computer_mut(&mut self, id: ComputerId) -> Option<&mut Computer> {
        self.computer_index(id)
            .map(|index| &mut self.computers[index])
    }

    // MARK: Layout

    pub fn normalize_layout(&mut self) -> Result<bool, String> {
        let placed: HashSet<ComputerId> = self
            .room_layout
            .positions
            .iter()
            .map(|position| position.computer_id)
            .collect();

        let mut cursor = layout::FreeCellCursor::new(&self.room_layout);
        let mut missing = Vec::new();

        for computer in &self.computers {
            if placed.contains(&computer.id) {
                continue;
            }

            let (grid_x, grid_y) = cursor.next_free();
            missing.push(ComputerPosition::new(computer.id, grid_x, grid_y));
        }

        let changed = !missing.is_empty();
        self.room_layout.add_positions(missing)?;

        Ok(changed)
    }

    pub fn move_position(
        &mut self,
        computer_id: ComputerId,
        grid_x: u64,
        grid_y: u64,
    ) -> Result<(), String> {
        self.room_layout.move_position(computer_id, grid_x, grid_y)
    }

    // MARK: Creation

    pub fn add_computer(
        &mut self,
        name: String,
        room: String,
        seats: usize,
    ) -> Result<ComputerId, String> {
        let mut computer = Computer::new(
            ComputerId(0),
            name.trim().to_owned(),
            room.trim().to_owned(),
            seats,
        )?;

        let id = self.new_computer_id();
        computer.id = id;

        let (grid_x, grid_y) = layout::next_free_position(&self.room_layout);
        self.room_layout
            .add_position(ComputerPosition::new(id, grid_x, grid_y))?;
        self.computers.push(computer);

        Ok(id)
    }

    // MARK: Changes

    /// `Computer::toggle` по-прежнему принимает студентов и очередь:
    /// посадка и возврат в очередь — общее дело агрегатов.
    pub fn toggle_computer(
        &mut self,
        id: ComputerId,
        students: &mut [Student],
        queue: &mut WaitingQueue,
        now: Timestamp,
    ) -> Result<(), String> {
        let index = self
            .computer_index(id)
            .ok_or_else(|| tr("Компьютер не найден").to_string())?;
        let was_online = self.computers[index].availability() == ComputerAvailability::Online;
        let seated = if was_online {
            self.computers[index].students().to_vec()
        } else {
            Vec::new()
        };

        self.computers[index].toggle(students, queue)?;

        for student_id in seated {
            if let Some(student) = students.iter_mut().find(|student| student.id == student_id) {
                student.set_last_exit(now);
            }
        }

        Ok(())
    }

    pub fn update_computer(
        &mut self,
        id: ComputerId,
        name: String,
        room: String,
        seats: usize,
        details: ComputerDetails,
    ) -> Result<(), String> {
        let index = self.computer_index(id).ok_or(tr("Компьютер не найден"))?;

        let mut candidate = self.computers[index].clone();
        candidate.update(name, room, seats)?;
        candidate.update_details(details)?;

        self.computers[index] = candidate;
        Ok(())
    }

    // MARK: Archive

    pub fn archive_computer(&mut self, id: ComputerId) -> Result<(), String> {
        let computer = self.computer_mut(id).ok_or(tr("Компьютер не найден"))?;
        if !computer.students().is_empty() {
            return Err(tr("Сначала освободите компьютер").into());
        }

        computer.archive();
        Ok(())
    }

    pub fn restore_computer(&mut self, id: ComputerId) -> Result<(), String> {
        self.computer_mut(id)
            .ok_or(tr("Компьютер не найден"))?
            .restore();
        Ok(())
    }

    // MARK: Deletion

    pub fn delete_computer(&mut self, id: ComputerId) -> Result<(), String> {
        let computer = self.computer(id).ok_or(tr("Компьютер не найден"))?;

        if !computer.students().is_empty() {
            return Err(tr("Сначала освободите компьютер").into());
        }

        self.computers.retain(|computer| computer.id != id);
        self.room_layout.remove_position(id);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_computer_numbers_ids_and_places_each_one() {
        let mut lab = Lab::default();

        let first = lab.add_computer("PC-01".into(), "101".into(), 2).unwrap();
        let second = lab.add_computer("PC-02".into(), "101".into(), 2).unwrap();

        assert_eq!(first, ComputerId(1));
        assert_eq!(second, ComputerId(2));
        assert_eq!(lab.computers[0].id, ComputerId(1));
        assert_eq!(
            lab.room_layout.positions[0],
            ComputerPosition::new(first, 0, 0)
        );
        assert_eq!(
            lab.room_layout.positions[1],
            ComputerPosition::new(second, 1, 0)
        );
    }

    #[test]
    fn lookup_finds_first_last_and_missing() {
        let mut lab = Lab::default();

        lab.add_computer("PC-01".into(), "101".into(), 2).unwrap();
        lab.add_computer("PC-02".into(), "101".into(), 2).unwrap();

        assert_eq!(lab.computer_index(ComputerId(1)), Some(0));
        assert_eq!(lab.computer_index(ComputerId(2)), Some(1));
        assert_eq!(lab.computer_index(ComputerId(99)), None);
    }

    #[test]
    fn normalize_layout_places_computers_without_position() {
        let mut lab = Lab::default();

        lab.computers
            .push(Computer::new(ComputerId(7), "PC-07".into(), "101".into(), 2).unwrap());

        assert!(lab.normalize_layout().unwrap());
        assert_eq!(
            lab.room_layout.positions,
            vec![ComputerPosition::new(ComputerId(7), 0, 0)]
        );
        assert!(!lab.normalize_layout().unwrap());
    }

    #[test]
    fn move_position_moves_computer() {
        let mut lab = Lab::default();
        let id = lab.add_computer("PC-01".into(), "101".into(), 2).unwrap();

        lab.move_position(id, 4, 3).unwrap();

        assert_eq!(
            lab.room_layout.positions[0],
            ComputerPosition::new(id, 4, 3)
        );
    }

    #[test]
    fn delete_computer_removes_its_position() {
        let mut lab = Lab::default();
        let id = lab.add_computer("PC-01".into(), "101".into(), 2).unwrap();

        lab.delete_computer(id).unwrap();

        assert!(lab.computers.is_empty());
        assert!(lab.room_layout.positions.is_empty());
    }
}
