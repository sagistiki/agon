//! Where things lie on a backgammon board, in checker widths: the same measures for the
//! flat board, the picture a model gets, and the 3D set.
//!
//! The board is seen from one side (`below`): that side's home is at the bottom right, its
//! points run 1 to 6 from the right edge, 7 to 12 on the bottom left, 13 to 18 on the top
//! left and 19 to 24 on the top right.

use backgammon_core::{Board, Side};

/// One checker's width is the unit. The field is two halves of six points with the bar between.
pub const HALF: f32 = 6.0;
pub const BAR: f32 = 1.0;
/// The field from side to side and from top to bottom.
pub const WIDTH: f32 = HALF * 2.0 + BAR;
pub const HEIGHT: f32 = 11.0;
/// A point's triangle reaches this far from its edge.
pub const POINT_LENGTH: f32 = 4.7;
/// The frame around the field, and the tray at the right where checkers come off.
pub const FRAME: f32 = 0.55;
pub const TRAY: f32 = 1.25;
/// The whole board with its frame and tray.
pub const OUTER_WIDTH: f32 = WIDTH + TRAY + FRAME * 3.0;
pub const OUTER_HEIGHT: f32 = HEIGHT + FRAME * 2.0;

/// The middle of a point's base, and whether it is in the top row. `x` from the field's
/// left edge, in checker widths. `point` is as the side below counts (24 to 1).
pub fn point_place(point: u8) -> (f32, bool) {
    let p = f32::from(point);
    match point {
        1..=6 => (HALF + BAR + (6.0 - p) + 0.5, false),
        7..=12 => ((12.0 - p) + 0.5, false),
        13..=18 => ((p - 13.0) + 0.5, true),
        _ => (HALF + BAR + (p - 19.0) + 0.5, true),
    }
}

/// A checker lying on the board: its middle in the field (x from the left, y from the top,
/// in checker widths), how many layers up it is, and whose it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub x: f32,
    pub y: f32,
    pub layer: u8,
    pub side: Side,
    /// The point it lies on as the side below counts (0 for the bar, 25 for the tray).
    pub point: u8,
}

/// Every checker's place, seen from `below`'s side. Five lie along a point; more go on top.
pub fn checkers(board: &Board, below: Side) -> Vec<Lying> {
    let mut out = Vec::new();
    for point in 1..=24u8 {
        let Some((side, count)) = board.at(below, point) else {
            continue;
        };
        let (x, top) = point_place(point);
        for i in 0..count {
            let (along, layer) = (f32::from(i % 5), i / 5);
            // An upper layer lies half a checker further in, as real ones settle.
            let from_edge = 0.5 + along * 0.92 + f32::from(layer) * 0.46;
            out.push(Lying {
                x,
                y: if top { from_edge } else { HEIGHT - from_edge },
                layer,
                side,
                point,
            });
        }
    }
    // The bar: each side's checkers on the half nearer its opponent's home, from the middle out.
    for side in [Side::White, Side::Black] {
        for i in 0..board.bar(side) {
            let out_from_middle = 0.75 + f32::from(i % 4) * 0.92;
            let y = if side == below {
                HEIGHT / 2.0 - out_from_middle
            } else {
                HEIGHT / 2.0 + out_from_middle
            };
            out.push(Lying {
                x: HALF + BAR / 2.0,
                y,
                layer: i / 4,
                side,
                point: 0,
            });
        }
    }
    out
}

/// How much room a checker standing on edge takes in the tray.
pub const TRAY_STEP: f32 = 0.3;

/// The middle of the place in the tray of the checker a side bore off as its `k`th (from 0),
/// standing on edge: the side below fills the lower half from the bottom up, the other side
/// the upper half from the top down.
pub fn tray_slot(below: Side, side: Side, k: u8) -> (f32, f32) {
    let x = WIDTH + FRAME + TRAY / 2.0;
    let along = 0.15 + (f32::from(k) + 0.5) * TRAY_STEP;
    (x, if side == below { HEIGHT - along } else { along })
}

/// Where die `i` of `n` lies: on the right half when the side below threw, else the left.
pub fn die_rest(n: usize, i: usize, on_right: bool) -> (f32, f32) {
    let middle = if on_right { HALF + BAR + HALF / 2.0 } else { HALF / 2.0 };
    (
        middle + (i as f32 - (n as f32 - 1.0) / 2.0) * 1.1,
        HEIGHT / 2.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_has_thirty_checkers_inside_the_field() {
        let lying = checkers(&Board::start(), Side::White);
        assert_eq!(lying.len(), 30);
        for c in &lying {
            assert!(c.x > 0.4 && c.x < WIDTH - 0.4, "{c:?}");
            assert!(c.y > 0.4 && c.y < HEIGHT - 0.4, "{c:?}");
        }
        // The side below has its six-point on the bottom right, by the bar.
        assert_eq!(point_place(6), (HALF + BAR + 0.5, false));
        assert_eq!(point_place(1), (WIDTH - 0.5, false));
        assert_eq!(point_place(13), (0.5, true));
        assert_eq!(point_place(24), (WIDTH - 0.5, true));
    }
}
