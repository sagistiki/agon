//! The board and the stones as sprites for the screen, drawn with the picture's own painting.

use go_core::Stone;
use tiny_skia::Pixmap;

use crate::picture::{Geometry, paint_board, paint_stone};

/// The kaya board of `n` lines, `px` pixels a side, without its coordinates.
pub fn board(n: u8, px: u32) -> Pixmap {
    let px = px.max(16);
    let mut pixmap = Pixmap::new(px, px).expect("a board");
    paint_board(&mut pixmap, &Geometry { x0: 0.0, y0: 0.0, size: px as f32, n });
    pixmap
}

/// A sprite's side for stones of radius `r`: room for the stone and its shadow.
pub fn stone_size(r: f32) -> u32 {
    (r * 2.5).ceil() as u32 + 2
}

/// One stone of radius `r` with its shadow, its centre at the sprite's centre.
pub fn stone(colour: Stone, r: f32) -> Pixmap {
    let side = stone_size(r).max(4);
    let mut pixmap = Pixmap::new(side, side).expect("a stone");
    paint_stone(&mut pixmap, side as f32 / 2.0, side as f32 / 2.0, r, colour, 1.0);
    pixmap
}
