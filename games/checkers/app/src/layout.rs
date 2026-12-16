//! Where the squares lie, in square widths: the same measures for the flat board, the
//! picture a model gets, and the 3D set. The board is seen from one side (`below`), whose
//! first row is at the bottom.

use checkers_core::{Side, Square};

/// The wooden frame around the squares, in square widths.
pub const FRAME: f32 = 0.42;
/// The board with its frame.
pub const OUTER: f32 = 8.0 + FRAME * 2.0;

/// The middle of a square in the field (x from the left, y from the top, 0 to 8).
pub fn centre(sq: Square, below: Side) -> (f32, f32) {
    let (col, row) = match below {
        Side::White => (sq.file(), 7 - sq.rank()),
        Side::Black => (7 - sq.file(), sq.rank()),
    };
    (f32::from(col) + 0.5, f32::from(row) + 0.5)
}

/// The square under a point of the field, if it is on the board.
pub fn square_at(x: f32, y: f32, below: Side) -> Option<Square> {
    if !(0.0..8.0).contains(&x) || !(0.0..8.0).contains(&y) {
        return None;
    }
    let (col, row) = (x as u8, y as u8);
    Some(match below {
        Side::White => Square::new(col, 7 - row),
        Side::Black => Square::new(7 - col, row),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_and_points_agree_from_both_sides() {
        for below in [Side::White, Side::Black] {
            for sq in (0..64).map(Square) {
                let (x, y) = centre(sq, below);
                assert_eq!(square_at(x, y, below), Some(sq));
            }
        }
        // White below: a1 at the bottom left.
        assert_eq!(centre(Square::new(0, 0), Side::White), (0.5, 7.5));
        assert_eq!(centre(Square::new(0, 0), Side::Black), (7.5, 0.5));
    }
}
