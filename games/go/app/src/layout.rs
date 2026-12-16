//! Where the board lies in the work area, and which point is under the pointer.

use egui::{Pos2, Rect, pos2, vec2};
use go_core::Point;

use crate::picture::Geometry;

/// The board on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Board {
    pub g: Geometry,
}

/// The board of `n` lines, as large as fits in `work` with room round it.
pub fn board(work: Rect, n: u8) -> Board {
    let room = work.shrink(24.0);
    Board { g: Geometry::fit(n, room.left(), room.top(), room.width().max(1.0), room.height().max(1.0)) }
}

impl Board {
    /// The kaya square.
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.g.x0, self.g.y0), vec2(self.g.size, self.g.size))
    }

    /// From one line to the next.
    pub fn cell(&self) -> f32 {
        self.g.cell()
    }

    pub fn centre(&self, p: Point) -> Pos2 {
        let (x, y) = self.g.at(p);
        pos2(x, y)
    }

    /// The point nearest `at`, within half a cell of it; the margin is no point.
    pub fn point_at(&self, at: Pos2) -> Option<Point> {
        self.g.point_at(at.x, at.y)
    }
}
