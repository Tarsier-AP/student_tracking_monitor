use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::i18n::tr;
use crate::logic::layout;
use crate::models::error::DomainError;
use crate::models::{
    Computer, ComputerAvailability, ComputerDetails, ComputerId, ComputerPosition, RoomLayout,
    StudentId,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lab {
    pub(super) computers: Vec<Computer>,
    pub(super) room_layout: RoomLayout,
    pub(super) next_computer_id: u64,
}

impl Lab {
    // MARK: ID-counter

    fn next_computer_id_value(&self) -> Result<u64, DomainError> {
        let max = self
            .computers
            .iter()
            .map(|computer| computer.id.0)
            .max()
            .unwrap_or(0);

        self.next_computer_id
            .max(max)
            .checked_add(1)
            .ok_or(DomainError::IdExhausted)
    }

    #[cfg(test)]
    pub fn new_computer_id(&mut self) -> Result<ComputerId, DomainError> {
        let id = self.next_computer_id_value()?;
        self.next_computer_id = id;
        Ok(ComputerId(id))
    }

    // MARK: Validation

    pub fn validate(&self) -> Result<(), String> {
        let computer_ids: HashSet<ComputerId> =
            self.computers.iter().map(|computer| computer.id).collect();

        if computer_ids.len() != self.computers.len() {
            return Err(tr("Компьютеры с одинаковым id").to_owned());
        }

        for pair in self.computers.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(tr("Компьютеры с невозрастающим id").to_owned());
            }
        }

        for computer in &self.computers {
            computer.validate()?;
        }

        let mut placed = HashSet::new();
        let mut cells = HashSet::new();

        for position in &self.room_layout.positions {
            position.validate_bounds()?;

            if !computer_ids.contains(&position.computer_id) {
                return Err(tr("Раскладка ссылается на неизвестный компьютер").to_owned());
            }

            if !placed.insert(position.computer_id) {
                return Err(tr("Компьютер расставлен дважды").to_owned());
            }

            if !cells.insert((position.grid_x, position.grid_y)) {
                return Err(tr("Два компьютера стоят в одной клетке").to_owned());
            }
        }

        Ok(())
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

    pub fn computers(&self) -> &[Computer] {
        &self.computers
    }

    pub fn computer_mut(&mut self, id: ComputerId) -> Option<&mut Computer> {
        self.computer_index(id)
            .map(|index| &mut self.computers[index])
    }

    pub fn room_layout(&self) -> &RoomLayout {
        &self.room_layout
    }

    // MARK: Layout

    pub fn normalize_layout(&mut self) -> Result<bool, String> {
        for position in &self.room_layout.positions {
            position.validate_bounds()?;
        }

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

            let Some((grid_x, grid_y)) = cursor.next_free() else {
                return Err(tr("На карте нет свободных клеток").to_owned());
            };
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

        let (grid_x, grid_y) = layout::next_free_position(&self.room_layout)
            .ok_or_else(|| tr("На карте нет свободных клеток").to_owned())?;

        let id = ComputerId(
            self.next_computer_id_value()
                .map_err(DomainError::message)?,
        );
        computer.id = id;

        self.room_layout
            .add_position(ComputerPosition::new(id, grid_x, grid_y))?;
        self.computers.push(computer);
        self.next_computer_id = id.0;

        Ok(id)
    }

    // MARK: Changes

    pub fn toggle_computer(&mut self, id: ComputerId) -> Result<Vec<StudentId>, String> {
        let computer = self
            .computer_mut(id)
            .ok_or_else(|| tr("Компьютер не найден").to_string())?;
        computer.toggle()
    }

    pub fn set_computer_availability(
        &mut self,
        id: ComputerId,
        availability: ComputerAvailability,
    ) -> Result<Vec<StudentId>, String> {
        let computer = self
            .computer_mut(id)
            .ok_or_else(|| tr("Компьютер не найден").to_string())?;
        Ok(computer.set_availability(availability))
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
    use crate::models::MAX_GRID_DIMENSION;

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

    #[test]
    fn validate_accepts_coordinates_at_bound() {
        let mut lab = Lab::default();
        let id = lab.add_computer("PC-01".into(), "101".into(), 2).unwrap();
        let max = MAX_GRID_DIMENSION - 1;

        lab.move_position(id, max, max).unwrap();

        assert!(lab.validate().is_ok());
    }

    #[test]
    fn validate_rejects_coordinates_past_bound() {
        let mut lab = Lab::default();
        let id = lab.add_computer("PC-01".into(), "101".into(), 2).unwrap();
        lab.room_layout.positions[0] = ComputerPosition::new(id, MAX_GRID_DIMENSION, 0);

        let error = lab.validate().unwrap_err();

        assert!(error.contains(&MAX_GRID_DIMENSION.to_string()));
    }

    #[test]
    fn normalize_layout_rejects_out_of_bounds_position() {
        let mut lab = Lab::default();
        let id = lab.add_computer("PC-01".into(), "101".into(), 2).unwrap();
        let position = ComputerPosition::new(id, MAX_GRID_DIMENSION, 0);
        lab.room_layout.positions[0] = position;

        assert!(lab.normalize_layout().is_err());
        assert_eq!(lab.room_layout.positions, vec![position]);
    }

    #[test]
    fn add_computer_fails_when_auto_placement_is_full() {
        let mut lab = Lab::default();

        for grid_y in 0..MAX_GRID_DIMENSION {
            for grid_x in 0..layout::GRID_SIZE {
                let id = ComputerId(grid_y * layout::GRID_SIZE + grid_x + 1);
                lab.room_layout
                    .add_position(ComputerPosition::new(id, grid_x, grid_y))
                    .unwrap();
            }
        }

        let count = lab.room_layout.positions.len();
        let result = lab.add_computer("PC-full".into(), "101".into(), 2);

        assert!(result.is_err());
        assert!(lab.computers.is_empty());
        assert_eq!(lab.next_computer_id, 0);
        assert_eq!(lab.room_layout.positions.len(), count);
    }

    #[test]
    fn new_computer_id_uses_counter_when_it_is_ahead() {
        let mut lab = Lab {
            next_computer_id: 5,
            ..Lab::default()
        };

        assert_eq!(lab.new_computer_id().unwrap(), ComputerId(6));
        assert_eq!(lab.next_computer_id, 6);
    }

    #[test]
    fn new_computer_id_uses_existing_max_when_it_is_ahead() {
        let mut lab = Lab::default();
        lab.computers.push(
            Computer::new(
                ComputerId(10),
                String::from("PC-10"),
                String::from("101"),
                2,
            )
            .unwrap(),
        );

        assert_eq!(lab.new_computer_id().unwrap(), ComputerId(11));
        assert_eq!(lab.next_computer_id, 11);
    }

    #[test]
    fn new_computer_id_fails_at_u64_max_without_mutation() {
        let mut lab = Lab {
            next_computer_id: u64::MAX,
            ..Lab::default()
        };

        assert_eq!(lab.new_computer_id(), Err(DomainError::IdExhausted));
        assert_eq!(lab.next_computer_id, u64::MAX);
        assert!(lab.computers.is_empty());
    }

    #[test]
    fn new_computer_id_fails_when_existing_id_is_u64_max() {
        let mut lab = Lab::default();
        lab.computers.push(
            Computer::new(
                ComputerId(u64::MAX),
                String::from("PC-max"),
                String::from("101"),
                2,
            )
            .unwrap(),
        );

        assert_eq!(lab.new_computer_id(), Err(DomainError::IdExhausted));
        assert_eq!(lab.next_computer_id, 0);
        assert_eq!(lab.computers.len(), 1);
    }

    #[test]
    fn add_computer_fails_at_u64_max_without_mutation() {
        let mut lab = Lab {
            next_computer_id: u64::MAX,
            ..Lab::default()
        };

        assert!(
            lab.add_computer(String::from("PC-01"), String::from("101"), 2)
                .is_err()
        );
        assert_eq!(lab.next_computer_id, u64::MAX);
        assert!(lab.computers.is_empty());
        assert!(lab.room_layout.positions.is_empty());
    }
}
