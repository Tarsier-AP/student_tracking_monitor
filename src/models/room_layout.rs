use std::collections::HashSet;

use super::ComputerId;
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, trf};

pub const MAX_GRID_DIMENSION: u64 = 64;

fn validate_grid_coordinates(grid_x: u64, grid_y: u64) -> Result<(), String> {
    if grid_x < MAX_GRID_DIMENSION && grid_y < MAX_GRID_DIMENSION {
        return Ok(());
    }

    Err(trf(
        "Координаты клетки раскладки вне карты {0}×{0}",
        &[&MAX_GRID_DIMENSION.to_string()],
    ))
}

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

    pub fn validate_bounds(&self) -> Result<(), String> {
        validate_grid_coordinates(self.grid_x, self.grid_y)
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
            position.validate_bounds()?;

            if !ids.insert(position.computer_id) {
                return Err(tr("Расположение этого компьютера уже существует").to_owned());
            }

            if !cells.insert((position.grid_x, position.grid_y)) {
                return Err(tr("Эта клетка уже занята другим компьютером").to_owned());
            }

            added.push(position);
        }

        self.positions.extend(added);
        Ok(())
    }

    pub fn move_position(
        &mut self,
        computer_id: ComputerId,
        grid_x: u64,
        grid_y: u64,
    ) -> Result<(), String> {
        let index = self
            .positions
            .iter()
            .position(|position| position.computer_id == computer_id)
            .ok_or(tr("Расположение этого компьютера не найдено"))?;

        validate_grid_coordinates(grid_x, grid_y)?;

        if self.positions[index].grid_x == grid_x && self.positions[index].grid_y == grid_y {
            return Ok(());
        }

        if self
            .positions
            .iter()
            .any(|position| position.grid_x == grid_x && position.grid_y == grid_y)
        {
            return Err(tr("Эта клетка уже занята другим компьютером").to_owned());
        }

        self.positions[index].grid_x = grid_x;
        self.positions[index].grid_y = grid_y;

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

    #[test]
    fn room_layout_move_position_moves_only_that_computer() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 0, 0)).unwrap();
        layout.add_position(create_position(2, 1, 0)).unwrap();

        assert!(layout.move_position(ComputerId(1), 5, 10).is_ok());
        assert_eq!(layout.positions.len(), 2);
        assert_eq!(layout.positions[0], create_position(1, 5, 10));
        assert_eq!(layout.positions[1], create_position(2, 1, 0));
    }

    #[test]
    fn room_layout_move_position_rejects_occupied_cell() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 0, 0)).unwrap();
        layout.add_position(create_position(2, 1, 0)).unwrap();

        assert!(layout.move_position(ComputerId(1), 1, 0).is_err());
        assert_eq!(layout.positions[0], create_position(1, 0, 0));
    }

    #[test]
    fn room_layout_move_position_rejects_unknown_computer() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 0, 0)).unwrap();

        assert!(layout.move_position(ComputerId(9), 1, 1).is_err());
        assert_eq!(layout.positions, vec![create_position(1, 0, 0)]);
    }

    #[test]
    fn room_layout_move_position_to_same_cell_is_noop() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 2, 3)).unwrap();

        assert!(layout.move_position(ComputerId(1), 2, 3).is_ok());
        assert_eq!(layout.positions, vec![create_position(1, 2, 3)]);
    }

    #[test]
    fn room_layout_move_position_frees_old_cell() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 0, 0)).unwrap();
        layout.move_position(ComputerId(1), 4, 4).unwrap();

        assert!(layout.add_position(create_position(2, 0, 0)).is_ok());
    }

    #[test]
    fn room_layout_move_position_allows_cell_past_current_max() {
        let mut layout = RoomLayout::default();

        layout.add_position(create_position(1, 0, 0)).unwrap();

        assert!(layout.move_position(ComputerId(1), 50, 20).is_ok());
        assert_eq!(layout.positions[0], create_position(1, 50, 20));
    }

    #[test]
    fn room_layout_accepts_coordinates_at_bound() {
        let mut layout = RoomLayout::default();
        let max = MAX_GRID_DIMENSION - 1;

        assert!(layout.add_position(create_position(1, max, max)).is_ok());
        assert!(layout.move_position(ComputerId(1), max, 0).is_ok());
        assert_eq!(layout.positions, vec![create_position(1, max, 0)]);
    }

    #[test]
    fn room_layout_rejects_coordinates_past_bound() {
        let mut layout = RoomLayout::default();
        layout.add_position(create_position(1, 0, 0)).unwrap();

        assert!(
            layout
                .add_position(create_position(2, MAX_GRID_DIMENSION, 0))
                .is_err()
        );
        assert!(
            layout
                .move_position(ComputerId(1), 0, MAX_GRID_DIMENSION)
                .is_err()
        );
        assert_eq!(layout.positions, vec![create_position(1, 0, 0)]);
    }

    #[test]
    fn room_layout_rejects_u64_max_without_overflow() {
        let mut layout = RoomLayout::default();
        layout.add_position(create_position(1, 0, 0)).unwrap();

        assert!(
            layout
                .add_position(create_position(2, u64::MAX, u64::MAX))
                .is_err()
        );
        assert!(layout.move_position(ComputerId(1), u64::MAX, 0).is_err());
        assert!(layout.move_position(ComputerId(1), 0, u64::MAX).is_err());
        assert_eq!(layout.positions, vec![create_position(1, 0, 0)]);
    }
}
