//! Where the rhombus lies in the work area, and which tile is under a point.

use egui::{Pos2, Rect};
use hex_core::Cell;

use crate::picture::Geometry;

/// The board on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Board {
    pub g: Geometry,
    pub n: u8,
}

/// The rhombus of `n` with its ring, as large as fits in `work` with room round it.
pub fn board(work: Rect, n: u8) -> Board {
    let room = work.shrink(28.0);
    Board { g: Geometry::fit(n, room.left(), room.top(), room.width(), room.height()), n }
}

/// The tile (row, column) nearest a fractional place, by rounding in cube coordinates; the
/// ring and outside are None.
pub fn round_cell(col: f32, row: f32, n: u8) -> Option<Cell> {
    let (x, z) = (col, row);
    let y = -x - z;
    let (mut rx, ry, mut rz) = (x.round(), y.round(), z.round());
    let (dx, dy, dz) = ((rx - x).abs(), (ry - y).abs(), (rz - z).abs());
    if dx > dy && dx > dz {
        rx = -ry - rz;
    } else if dz >= dy {
        rz = -rx - ry;
    }
    let n = f32::from(n);
    ((0.0..n).contains(&rx) && (0.0..n).contains(&rz)).then(|| Cell { col: rx as u8, row: rz as u8 })
}

impl Board {
    /// The tile under `p`: the hexagon containing it, not its bounding box.
    pub fn cell_at(&self, p: Pos2) -> Option<Cell> {
        let w = self.g.width();
        let row = (p.y - self.g.y0) / (1.5 * self.g.s);
        let col = (p.x - self.g.x0) / w - row / 2.0;
        round_cell(col, row, self.n)
    }

    pub fn centre(&self, c: Cell) -> Pos2 {
        let (x, y) = self.g.centre(i16::from(c.row), i16::from(c.col));
        Pos2::new(x, y)
    }
}
