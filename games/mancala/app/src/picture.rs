//! The board drawn into pixels: what a model that reads images gets from `game_picture`, and
//! the picture on the home screen's tile. The carved board, every stone in its pit or store,
//! and each pit's count beside it.

use mancala_core::{Board, PITS, Side, Spot};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

use crate::art;
use crate::layout::{self, HEIGHT, STONE, WIDTH};
use crate::session::State;

/// Five dots wide, seven high: the digits.
fn glyph(c: char) -> [&'static str; 7] {
    match c {
        '0' => [" ### ", "#   #", "#  ##", "# # #", "##  #", "#   #", " ### "],
        '1' => ["  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        '2' => [" ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####"],
        '3' => ["#### ", "    #", "    #", " ### ", "    #", "    #", "#### "],
        '4' => ["   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # "],
        '5' => ["#####", "#    ", "#### ", "    #", "    #", "#   #", " ### "],
        '6' => [" ### ", "#    ", "#    ", "#### ", "#   #", "#   #", " ### "],
        '7' => ["#####", "    #", "   # ", "  #  ", "  #  ", " #   ", " #   "],
        '8' => [" ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### "],
        '9' => [" ### ", "#   #", "#   #", " ####", "    #", "    #", " ### "],
        _ => ["     "; 7],
    }
}

fn count(pixmap: &mut Pixmap, value: u32, x: f32, y: f32, unit: f32) {
    let text = value.to_string();
    let dot = (unit * 0.05).max(1.0);
    let w = text.len() as f32 * 6.0 * dot + dot * 4.0;
    let h = dot * 11.0;
    let (cx, cy) = (x * unit, y * unit);
    if let Some(r) = Rect::from_xywh(cx - w / 2.0, cy - h / 2.0, w, h) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(36, 20, 8, 200));
        pixmap.fill_path(&PathBuilder::from_rect(r), &paint, FillRule::Winding, Transform::identity(), None);
    }
    let width = text.len() as f32 * 6.0 * dot - dot;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(252, 238, 214, 255));
    for (i, c) in text.chars().enumerate() {
        let x0 = cx - width / 2.0 + i as f32 * 6.0 * dot;
        for (row, line) in glyph(c).iter().enumerate() {
            for (col, mark) in line.chars().enumerate() {
                if mark == '#'
                    && let Some(r) = Rect::from_xywh(x0 + col as f32 * dot, cy - 3.5 * dot + row as f32 * dot, dot, dot)
                {
                    pixmap.fill_rect(r, &paint, Transform::identity(), None);
                }
            }
        }
    }
}

fn put(pixmap: &mut Pixmap, picture: &Pixmap, cx: f32, cy: f32, w: f32, h: f32) {
    let t = Transform::from_row(w / picture.width() as f32, 0.0, 0.0, h / picture.height() as f32, cx - w / 2.0, cy - h / 2.0);
    pixmap.draw_pixmap(0, 0, picture.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t, None);
}

/// Every spot, in a fixed order.
pub fn spots() -> Vec<Spot> {
    let mut out = Vec::new();
    for side in [Side::First, Side::Second] {
        for i in 0..PITS as u8 {
            out.push(Spot::Pit(side, i));
        }
        out.push(Spot::Store(side));
    }
    out
}

/// A stone with its shadow, its middle at (x, y) in board units.
pub fn stone(pixmap: &mut Pixmap, colour: usize, x: f32, y: f32, unit: f32, lift: f32) {
    let r = STONE * unit * (1.0 + lift * 0.25);
    if let Some(path) = PathBuilder::from_circle(x * unit + r * 0.25 * (1.0 + lift * 3.0), y * unit + r * 0.35 * (1.0 + lift * 3.0), r) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(0, 0, 0, 80));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    let sprite = art::stone(colour);
    let size = 2.0 * r * sprite.width() as f32 / (sprite.width() as f32 - 8.0);
    put(pixmap, sprite, x * unit, y * unit, size, size);
}

/// The board with its stones as they lie, seen by `viewer`, `width` pixels wide.
pub fn board(board: &Board, viewer: Side, width: u32, counts: bool) -> Pixmap {
    let unit = width as f32 / WIDTH;
    let mut pixmap = Pixmap::new(width, (HEIGHT * unit).round() as u32).expect("a picture");
    put(&mut pixmap, art::board(), WIDTH * unit / 2.0, HEIGHT * unit / 2.0, WIDTH * unit, HEIGHT * unit);
    for (k, spot) in spots().into_iter().enumerate() {
        let n = board.at(spot) as usize;
        let mut placed: Vec<(f32, f32, usize)> = (0..n).map(|i| {
            let id = k * 97 + i;
            let (x, y) = layout::slot(spot, viewer, i, n, id);
            (x, y, (k * 7 + i * 5) % art::COLOURS)
        }).collect();
        placed.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (x, y, c) in placed {
            stone(&mut pixmap, c, x, y, unit, 0.0);
        }
        if counts {
            let (x, y) = layout::count_at(spot, viewer);
            count(&mut pixmap, n as u32, x, y, unit);
        }
    }
    pixmap
}

/// The board as the model sees it, as a PNG about `width` pixels wide (384 to 1024).
pub fn png(state: &State, width: u32) -> Vec<u8> {
    png_from(state, state.model_side().unwrap_or(Side::First), width)
}

/// The board as a PNG from `viewer`'s side.
pub fn png_from(state: &State, viewer: Side, width: u32) -> Vec<u8> {
    board(state.game.board(), viewer, width.clamp(384, 1024), true).encode_png().unwrap_or_default()
}

/// The picture on the home screen's tile, 1200 by 500: the board in the middle of a game.
pub fn tile() -> Pixmap {
    let mut b = mancala_core::Board::new(4);
    b.pits = [[5, 0, 6, 5, 1, 7], [4, 4, 0, 5, 6, 2]];
    b.stores = [3, 0];
    let picture = board(&b, Side::First, 1120, false);
    let mut out = Pixmap::new(1200, 500).expect("a tile");
    out.fill(Color::from_rgba8(46, 34, 26, 255));
    put(&mut out, &picture, 600.0, 250.0, 1120.0, 1120.0 * HEIGHT / WIDTH);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    #[test]
    fn the_picture_is_a_png() {
        let session = Session::new();
        {
            let mut state = session.lock();
            for pit in [2, 5, 0] {
                let _ = state.board_sow(pit);
                if let Some(p) = state.game.legal().first().copied()
                    && state.game.turn() != state.person
                {
                    state.model_move(&(p + 1).to_string(), None).unwrap();
                }
            }
        }
        let png = png(&session.lock(), 900);
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        std::fs::write(dir.join("mancala-picture.png"), &png).unwrap();
        tile().save_png(dir.join("mancala-tile.png")).unwrap();
    }
}
