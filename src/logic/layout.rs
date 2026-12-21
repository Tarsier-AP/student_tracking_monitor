use std::collections::HashSet;

use crate::models::{MAX_GRID_DIMENSION, RoomLayout};

pub const GRID_SIZE: u64 = 5;
const MAX_AUTO_CELLS: u64 = GRID_SIZE * MAX_GRID_DIMENSION;

pub fn bounded_extent(base: u64, delta: u64) -> u64 {
    base.saturating_add(delta).min(MAX_GRID_DIMENSION)
}

pub struct FreeCellCursor {
    occupied: HashSet<(u64, u64)>,
    cell: u64,
}

impl FreeCellCursor {
    pub fn new(layout: &RoomLayout) -> Self {
        Self {
            occupied: layout
                .positions
                .iter()
                .map(|position| (position.grid_x, position.grid_y))
                .collect(),
            cell: 0,
        }
    }

    pub fn next_free(&mut self) -> Option<(u64, u64)> {
        loop {
            if self.cell >= MAX_AUTO_CELLS {
                return None;
            }

            let cell = (self.cell % GRID_SIZE, self.cell / GRID_SIZE);
            self.cell += 1;

            if !self.occupied.contains(&cell) {
                return Some(cell);
            }
        }
    }
}

pub fn next_free_position(layout: &RoomLayout) -> Option<(u64, u64)> {
    FreeCellCursor::new(layout).next_free()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ComputerId, ComputerPosition};

    fn layout_with(cells: &[(u64, u64)]) -> RoomLayout {
        let mut layout = RoomLayout::default();

        for (index, (grid_x, grid_y)) in cells.iter().enumerate() {
            let computer_id = ComputerId::new(index as u64 + 1);
            layout
                .add_position(ComputerPosition::new(computer_id, *grid_x, *grid_y))
                .unwrap();
        }

        layout
    }

    #[test]
    fn bounded_extent_caps_without_overflow() {
        assert_eq!(bounded_extent(0, 1), 1);
        assert_eq!(
            bounded_extent(MAX_GRID_DIMENSION - 1, 1),
            MAX_GRID_DIMENSION
        );
        assert_eq!(bounded_extent(MAX_GRID_DIMENSION, 1), MAX_GRID_DIMENSION);
        assert_eq!(bounded_extent(u64::MAX, 1), MAX_GRID_DIMENSION);
        assert_eq!(
            bounded_extent(MAX_GRID_DIMENSION, u64::MAX),
            MAX_GRID_DIMENSION
        );
    }

    #[test]
    fn empty_layout_starts_at_origin() {
        assert_eq!(next_free_position(&RoomLayout::default()), Some((0, 0)));
    }

    #[test]
    fn skips_occupied_cell() {
        let layout = layout_with(&[(0, 0)]);

        assert_eq!(next_free_position(&layout), Some((1, 0)));
    }

    #[test]
    fn fills_hole_in_row() {
        let layout = layout_with(&[(0, 0), (2, 0)]);

        assert_eq!(next_free_position(&layout), Some((1, 0)));
    }

    #[test]
    fn ignores_cells_after_the_hole() {
        let layout = layout_with(&[(4, 0)]);

        assert_eq!(next_free_position(&layout), Some((0, 0)));
    }

    #[test]
    fn starts_new_row_when_first_is_full() {
        let layout = layout_with(&[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]);

        assert_eq!(next_free_position(&layout), Some((0, 1)));
    }

    #[test]
    fn starts_after_two_full_rows() {
        let layout = layout_with(&[
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 0),
            (0, 1),
            (1, 1),
            (2, 1),
            (3, 1),
            (4, 1),
        ]);

        assert_eq!(next_free_position(&layout), Some((0, 2)));
    }

    #[test]
    fn ignores_legacy_cells_outside_columns() {
        let layout = layout_with(&[(7, 0)]);

        assert_eq!(next_free_position(&layout), Some((0, 0)));
    }

    #[test]
    fn ignores_u64_max_cell_without_overflow() {
        let mut layout = RoomLayout::default();
        layout.positions.push(ComputerPosition::new(
            ComputerId::new(1),
            u64::MAX,
            u64::MAX,
        ));

        assert_eq!(next_free_position(&layout), Some((0, 0)));
    }

    #[test]
    fn skips_occupied_cell_deep_in_grid() {
        let layout = layout_with(&[(1, 2)]);

        assert_eq!(next_free_position(&layout), Some((0, 0)));
    }

    #[test]
    fn cursor_never_repeats_a_cell() {
        let layout = layout_with(&[(1, 0), (2, 0)]);
        let mut cursor = FreeCellCursor::new(&layout);

        let cells: Vec<(u64, u64)> = (0..8).map(|_| cursor.next_free().unwrap()).collect();

        let unique: HashSet<(u64, u64)> = cells.iter().copied().collect();

        assert_eq!(unique.len(), cells.len());
        assert!(!cells.contains(&(1, 0)));
        assert!(!cells.contains(&(2, 0)));
    }

    #[test]
    fn auto_placement_is_unique_and_bounded() {
        let mut layout = RoomLayout::default();
        let mut cells = HashSet::new();

        for index in 1..=MAX_AUTO_CELLS {
            let (grid_x, grid_y) = next_free_position(&layout).unwrap();

            assert!(grid_x < GRID_SIZE);
            assert!(grid_y < MAX_GRID_DIMENSION);
            assert!(cells.insert((grid_x, grid_y)));

            layout
                .add_position(ComputerPosition::new(
                    ComputerId::new(index),
                    grid_x,
                    grid_y,
                ))
                .unwrap();
        }

        assert_eq!(next_free_position(&layout), None);
    }
}
