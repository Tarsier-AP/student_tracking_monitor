use std::collections::HashSet;

use crate::models::RoomLayout;

pub const GRID_SIZE: u64 = 5;

/// Идёт по плотной сетке `(n % GRID_SIZE, n / GRID_SIZE)` только вперёд.
/// Каждая клетка проверяется один раз, поэтому `k` вызовов стоят O(n + k).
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

    pub fn next_free(&mut self) -> (u64, u64) {
        loop {
            let cell = (self.cell % GRID_SIZE, self.cell / GRID_SIZE);
            self.cell += 1;

            if !self.occupied.contains(&cell) {
                return cell;
            }
        }
    }
}

/// O(n): занятые клетки собираются один раз. O(1) — только если раскладка плотная.
pub fn next_free_position(layout: &RoomLayout) -> (u64, u64) {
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
    fn empty_layout_starts_at_origin() {
        assert_eq!(next_free_position(&RoomLayout::default()), (0, 0));
    }

    #[test]
    fn skips_occupied_cell() {
        let layout = layout_with(&[(0, 0)]);

        assert_eq!(next_free_position(&layout), (1, 0));
    }

    #[test]
    fn fills_hole_in_row() {
        let layout = layout_with(&[(0, 0), (2, 0)]);

        assert_eq!(next_free_position(&layout), (1, 0));
    }

    #[test]
    fn ignores_cells_after_the_hole() {
        let layout = layout_with(&[(4, 0)]);

        assert_eq!(next_free_position(&layout), (0, 0));
    }

    #[test]
    fn starts_new_row_when_first_is_full() {
        let layout = layout_with(&[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]);

        assert_eq!(next_free_position(&layout), (0, 1));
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

        assert_eq!(next_free_position(&layout), (0, 2));
    }

    #[test]
    fn ignores_legacy_cells_outside_columns() {
        let layout = layout_with(&[(7, 0)]);

        assert_eq!(next_free_position(&layout), (0, 0));
    }

    #[test]
    fn skips_occupied_cell_deep_in_grid() {
        let layout = layout_with(&[(1, 2)]);

        assert_eq!(next_free_position(&layout), (0, 0));
    }

    #[test]
    fn cursor_never_repeats_a_cell() {
        let layout = layout_with(&[(1, 0), (2, 0)]);
        let mut cursor = FreeCellCursor::new(&layout);

        let cells: Vec<(u64, u64)> = (0..8).map(|_| cursor.next_free()).collect();

        let unique: HashSet<(u64, u64)> = cells.iter().copied().collect();

        assert_eq!(unique.len(), cells.len());
        assert!(!cells.contains(&(1, 0)));
        assert!(!cells.contains(&(2, 0)));
    }
}
