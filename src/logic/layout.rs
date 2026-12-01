use crate::models::RoomLayout;

pub const GRID_SIZE: u64 = 5;

pub fn next_free_position(layout: &RoomLayout) -> (u64, u64) {
    let mut grid_y = 0;

    loop {
        for grix_x in 0..GRID_SIZE {
            let occupied = layout
                .positions
                .iter()
                .any(|position| position.grid_x == grix_x && position.grid_y == grid_y);

            if !occupied {
                return (grix_x, grid_y);
            }
        }
        grid_y += 1;
    }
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
}
