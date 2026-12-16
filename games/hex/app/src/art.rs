//! The tiles as sprites for the screen, drawn with the picture's own painting.

use tiny_skia::Pixmap;

use crate::picture::{TileKind, paint_tile};

/// A sprite's size for tiles `s` pixels from centre to corner: room for the tile and its shadow.
pub fn sprite_size(s: f32) -> (u32, u32) {
    ((s * 3f32.sqrt() + s * 0.3).ceil() as u32, (s * 2.0 + s * 0.3).ceil() as u32)
}

/// One tile of `kind`, its centre at the sprite's centre.
pub fn tile(kind: TileKind, s: f32) -> Pixmap {
    let (w, h) = sprite_size(s);
    let mut pixmap = Pixmap::new(w.max(4), h.max(4)).expect("a tile");
    paint_tile(&mut pixmap, w as f32 / 2.0, h as f32 / 2.0, s, kind, 1.0);
    pixmap
}
