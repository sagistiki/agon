//! Where the pegboard lies in the work area, and which line is nearest the pointer.

use dots_core::{Dot, Line};
use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// How far the slab reaches past the outer dots, in steps.
pub const MARGIN: f32 = 0.42;
/// Within this many steps of a peg nothing is offered: two lines meet there.
pub const PEG_ZONE: f32 = 0.2;

/// The board on the screen: the slab, the first dot, the distance between dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub rect: Rect,
    pub origin: Pos2,
    pub step: f32,
    pub n: u8,
}

/// The board of `n` by `n` boxes, as large as fits in `work` with room round it.
pub fn board(work: Rect, n: u8) -> Board {
    let room = work.shrink(28.0);
    let span = f32::from(n) + 2.0 * MARGIN;
    let step = (room.width().min(room.height()) / span).floor().max(12.0);
    let rect = Rect::from_center_size(room.center().round(), Vec2::splat(span * step));
    Board { rect, origin: rect.min + Vec2::splat(MARGIN * step), step, n }
}

impl Board {
    pub fn dot(&self, d: Dot) -> Pos2 {
        self.origin + vec2(f32::from(d.col) * self.step, f32::from(d.row) * self.step)
    }

    /// Where a point lies, in steps from the first dot.
    pub fn units(&self, p: Pos2) -> (f32, f32) {
        ((p.x - self.origin.x) / self.step, (p.y - self.origin.y) / self.step)
    }

    /// The line nearest `p` on the slab, whether drawn or not; None near a peg or off the slab.
    pub fn nearest_line(&self, p: Pos2) -> Option<Line> {
        let (u, v) = self.units(p);
        line_near(u, v, self.n)
    }

    /// Where a line's stick lies, stopping short of both pegs.
    pub fn stick(&self, line: Line) -> Rect {
        let (a, b) = (self.dot(line.from), self.dot(line.to()));
        let (x, y, w, h) = crate::picture::stick_rect((a.x, a.y), (b.x, b.y), self.step);
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    /// A box's square, between its four dots.
    pub fn cell(&self, col: u8, row: u8) -> Rect {
        Rect::from_min_size(self.dot(Dot { col, row }), Vec2::splat(self.step))
    }
}

/// The line nearest a point `(u, v)` steps from dot a1 on a board of `n` boxes; None near a
/// peg or off the slab.
pub fn line_near(u: f32, v: f32, n: u8) -> Option<Line> {
    let n = f32::from(n);
    if u < -MARGIN || v < -MARGIN || u > n + MARGIN || v > n + MARGIN {
        return None;
    }
    if (u - u.round()).hypot(v - v.round()) < PEG_ZONE {
        return None;
    }
    let dot = |col: f32, row: f32| Dot { col: col as u8, row: row as u8 };
    // Across: the row of dots nearest, between the two columns either side.
    let across = {
        let (row, col) = (v.round(), u.floor());
        ((0.0..=n).contains(&row) && (0.0..n).contains(&col)).then(|| ((v - row).abs(), Line { from: dot(col, row), down: false }))
    };
    // Down: the column of dots nearest, between the two rows either side.
    let down = {
        let (col, row) = (u.round(), v.floor());
        ((0.0..=n).contains(&col) && (0.0..n).contains(&row)).then(|| ((u - col).abs(), Line { from: dot(col, row), down: true }))
    };
    match (across, down) {
        (Some(a), Some(d)) => Some(if a.0 <= d.0 { a.1 } else { d.1 }),
        (Some(a), None) => Some(a.1),
        (None, Some(d)) => Some(d.1),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_line_and_none_at_a_peg() {
        let b = board(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 600.0)), 5);
        let at = |u: f32, v: f32| b.origin + vec2(u * b.step, v * b.step);
        assert_eq!(b.nearest_line(at(1.4, 1.1)).unwrap().to_string(), "b2-c2");
        assert_eq!(b.nearest_line(at(1.1, 1.6)).unwrap().to_string(), "b2-b3");
        assert_eq!(b.nearest_line(at(-0.2, 2.5)).unwrap().to_string(), "a3-a4", "on the rim");
        assert_eq!(b.nearest_line(at(2.02, 3.03)), None, "at a peg");
        assert_eq!(b.nearest_line(at(9.0, 9.0)), None, "off the slab");
    }
}
