use std::collections::HashSet;

use super::ComputerId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct ComputerPosition {
    pub computer_id: ComputerId,
    pub grid_x: u64,
    pub grid_y: u64,
}

impl ComputerPosition {
    pub fn new(computer_id: ComputerId, grid_x: u64, grid_y: u64) -> Self {
        Self {
            computer_id,
            grid_x,
            grid_y,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RoomLayout {
    pub positions: Vec<ComputerPosition>,
}

impl RoomLayout {
    pub fn add_position(&mut self, position: ComputerPosition) -> Result<(), String> {
        self.add_positions([position])
    }

    pub fn add_positions(
        &mut self,
        positions: impl IntoIterator<Item = ComputerPosition>,
    ) -> Result<(), String> {
        let mut ids: HashSet<ComputerId> = self.positions.iter().map(|p| p.computer_id).collect();
        let mut cells: HashSet<(u64, u64)> = self
            .positions
            .iter()
            .map(|p| (p.grid_x, p.grid_y))
            .collect();
        let mut added = Vec::new();

        for position in positions {
            if !ids.insert(position.computer_id) {
                return Err(String::from(
                    "Расположение этого компьютера уже существует!",
                ));
            }

            if !cells.insert((position.grid_x, position.grid_y)) {
                return Err(String::from("Эта клетка уже занята другим компьютером!"));
            }

            added.push(position);
        }

        self.positions.extend(added);
        Ok(())
    }

    pub fn remove_position(&mut self, computer_id: ComputerId) {
        self.positions
            .retain(|position| position.computer_id != computer_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_position(id: u64, x: u64, y: u64) -> ComputerPosition {
        ComputerPosition::new(ComputerId(id), x, y)
    }

    #[test]
    fn computer_position_new_creates_position() {
        let position = create_position(1, 5, 10);

        assert_eq!(position.computer_id, ComputerId(1));
        assert_eq!(position.grid_x, 5);
        assert_eq!(position.grid_y, 10);
    }

    #[test]
    fn room_layout_new_creates_empty_layout() {
        let layout = RoomLayout::default();

        assert!(layout.positions.is_empty());
    }

    #[test]
    fn room_layout_add_position_adds_position() {
        let mut layout = RoomLayout::default();

        let result = layout.add_position(create_position(1, 5, 10));

        assert!(result.is_ok());
        assert_eq!(layout.positions.len(), 1);
    }

    #[test]
    fn room_layout_add_pos_rejects_duplicate_computer_id() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 5, 10)).unwrap();

        let result = layout.add_position(create_position(1, 15, 20));

        assert!(result.is_err());
        assert_eq!(layout.positions.len(), 1);
    }

    #[test]
    fn room_layout_add_pos_does_not_modify_existing_pos_on_err() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 5, 10)).unwrap();

        let _ = layout.add_position(create_position(1, 15, 20));

        let position = layout
            .positions
            .iter()
            .find(|position| position.computer_id == ComputerId(1))
            .unwrap();

        assert_eq!(position.grid_x, 5);
        assert_eq!(position.grid_y, 10);
    }

    #[test]
    fn room_layout_add_position_rejects_occupied_cell() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 5, 10)).unwrap();

        let result = layout.add_position(create_position(2, 5, 10));

        assert!(result.is_err());
        assert_eq!(layout.positions.len(), 1);
    }
}
