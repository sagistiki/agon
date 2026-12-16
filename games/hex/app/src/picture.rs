//! The ceramic tiles drawn in code (look B): light raised hexagons, a glaze of red or blue for a
//! move, a ring of tinted tiles round the board for each colour's sides. The model's picture
//! adds letters and numbers; the screen uses the same tiles as sprites.

use hex_core::{Cell, Colour};
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, Rect, SpreadMode, Stroke, Transform};

use crate::session::State;

/// What a tile shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TileKind {
    Plain,
    Red,
    Blue,
    /// The ring along the top and bottom (red's sides) and the left and right (blue's).
    EdgeRed,
    EdgeBlue,
}

fn rgba(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn solid(c: [u8; 3], a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(c, a));
    p.anti_alias = true;
    p
}

/// A pointy-top hexagon round (cx, cy), `k` of the full size `s` (centre to corner).
pub fn hexagon(cx: f32, cy: f32, s: f32, k: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for i in 0..6 {
        let a = (60.0 * i as f32 - 90.0).to_radians();
        let (x, y) = (cx + s * k * a.cos(), cy + s * k * a.sin());
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

fn gradient(top: [u8; 3], bottom: [u8; 3], cx: f32, cy: f32, s: f32, alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = LinearGradient::new(
        Point::from_xy(cx - s * 0.4, cy - s),
        Point::from_xy(cx + s * 0.4, cy + s),
        vec![GradientStop::new(0.0, rgba(top, alpha)), GradientStop::new(1.0, rgba(bottom, alpha))],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("a gradient");
    paint
}

/// One tile round (cx, cy), `s` from its centre to a corner.
pub fn paint_tile(pixmap: &mut Pixmap, cx: f32, cy: f32, s: f32, kind: TileKind, alpha: f32) {
    let k = 0.9;
    match kind {
        TileKind::EdgeRed | TileKind::EdgeBlue => {
            // The mockup's 85 % tint over its light ground, made opaque, so night does not show through.
            let fill = if kind == TileKind::EdgeRed { [0xe9, 0xae, 0xa8] } else { [0xb3, 0xc9, 0xef] };
            if let Some(hex) = hexagon(cx, cy, s, k) {
                pixmap.fill_path(&hex, &solid(fill, alpha), FillRule::Winding, Transform::identity(), None);
                let stroke = Stroke { width: (s * 0.06).max(1.0), ..Stroke::default() };
                pixmap.stroke_path(&hex, &solid([255, 255, 255], alpha), &stroke, Transform::identity(), None);
            }
        }
        _ => {
            if let Some(shadow) = hexagon(cx + s * 0.07, cy + s * 0.14, s, k) {
                pixmap.fill_path(&shadow, &solid([0, 0, 0], 0.12 * alpha), FillRule::Winding, Transform::identity(), None);
            }
            let (top, bottom, rim) = match kind {
                TileKind::Red => ([0xef, 0x6a, 0x5a], [0xb4, 0x2c, 0x22], [0x8e, 0x1f, 0x17]),
                TileKind::Blue => ([0x5b, 0x93, 0xf0], [0x22, 0x53, 0xb4], [0x18, 0x3f, 0x8c]),
                _ => ([0xfb, 0xf8, 0xf1], [0xe4, 0xde, 0xd0], [0xd6, 0xcf, 0xbf]),
            };
            if let Some(hex) = hexagon(cx, cy, s, k) {
                pixmap.fill_path(&hex, &gradient(top, bottom, cx, cy, s, alpha), FillRule::Winding, Transform::identity(), None);
                let stroke = Stroke { width: (s * 0.05).max(1.0), ..Stroke::default() };
                pixmap.stroke_path(&hex, &solid(rim, alpha), &stroke, Transform::identity(), None);
            }
            if matches!(kind, TileKind::Red | TileKind::Blue)
                && let Some(shine) = hexagon(cx - s * 0.08, cy - s * 0.12, s, 0.42)
            {
                pixmap.fill_path(&shine, &solid([255, 255, 255], 0.22 * alpha), FillRule::Winding, Transform::identity(), None);
            }
        }
    }
}

/// The last move's mark: a small white dot.
pub fn paint_last(pixmap: &mut Pixmap, cx: f32, cy: f32, s: f32) {
    if let Some(dot) = PathBuilder::from_circle(cx, cy, s * 0.22) {
        pixmap.fill_path(&dot, &solid([255, 255, 255], 0.85), FillRule::Winding, Transform::identity(), None);
    }
}

/// Where tiles lie: row `r` (0 at the top) is shifted half a tile right per row.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    /// From a tile's centre to a corner.
    pub s: f32,
    /// The centre of tile a1.
    pub x0: f32,
    pub y0: f32,
}

impl Geometry {
    pub fn width(&self) -> f32 {
        self.s * 3f32.sqrt()
    }

    /// The centre of the tile at (row, column), the ring's tiles at −1 and n included.
    pub fn centre(&self, row: i16, col: i16) -> (f32, f32) {
        let w = self.width();
        (self.x0 + (f32::from(col) + f32::from(row) / 2.0) * w, self.y0 + f32::from(row) * 1.5 * self.s)
    }

    /// The board with its ring, fitted and centred in a box of `w` by `h` at (x, y).
    pub fn fit(n: u8, x: f32, y: f32, w: f32, h: f32) -> Geometry {
        let n = f32::from(n);
        // Spans in units of s: across, (1.5 n + 1.5) tile widths plus one; down, 1.5 (n + 1) plus 2.
        let across = (1.5 * n + 2.5) * 3f32.sqrt();
        let down = 1.5 * (n + 1.0) + 2.0;
        let s = (w / across).min(h / down);
        let (used_w, used_h) = (across * s, down * s);
        let left = x + (w - used_w) / 2.0;
        let top = y + (h - used_h) / 2.0;
        // Tile (−1, −1)'s left edge and top corner lie at the box's corner.
        let wt = s * 3f32.sqrt();
        Geometry { s, x0: left + wt / 2.0 + 1.5 * wt, y0: top + s + 1.5 * s }
    }
}

/// The ring's tiles: their places and which side's they are.
pub fn ring(n: u8) -> Vec<(i16, i16, TileKind)> {
    let n = i16::from(n);
    let mut out = Vec::new();
    for c in 0..=n {
        out.push((-1, c, TileKind::EdgeRed));
    }
    for c in -1..n {
        out.push((n, c, TileKind::EdgeRed));
    }
    for r in 0..n {
        out.push((r, -1, TileKind::EdgeBlue));
        out.push((r, n, TileKind::EdgeBlue));
    }
    out
}

/// The whole board: the ring, every tile as it stands, the last move.
pub fn paint_board(pixmap: &mut Pixmap, g: &Geometry, n: u8, stone: impl Fn(Cell) -> Option<Colour>, last: Option<Cell>) {
    for (r, c, kind) in ring(n) {
        let (x, y) = g.centre(r, c);
        paint_tile(pixmap, x, y, g.s, kind, 1.0);
    }
    for row in 0..n {
        for col in 0..n {
            let (x, y) = g.centre(i16::from(row), i16::from(col));
            let kind = match stone(Cell { col, row }) {
                Some(Colour::Red) => TileKind::Red,
                Some(Colour::Blue) => TileKind::Blue,
                None => TileKind::Plain,
            };
            paint_tile(pixmap, x, y, g.s, kind, 1.0);
        }
    }
    if let Some(c) = last {
        let (x, y) = g.centre(i16::from(c.row), i16::from(c.col));
        paint_last(pixmap, x, y, g.s);
    }
}

/// Letters and digits in five by seven dots.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'a' => [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111],
        'b' => [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b11110],
        'c' => [0b00000, 0b00000, 0b01110, 0b10000, 0b10000, 0b10001, 0b01110],
        'd' => [0b00001, 0b00001, 0b01101, 0b10011, 0b10001, 0b10001, 0b01111],
        'e' => [0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110],
        'f' => [0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000],
        'g' => [0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110],
        'h' => [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001],
        'i' => [0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110],
        'j' => [0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100],
        'k' => [0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010],
        'l' => [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'm' => [0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10001, 0b10001],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        _ => [0; 7],
    }
}

fn text(pixmap: &mut Pixmap, words: &str, cx: f32, cy: f32, s: f32) {
    let width = words.chars().count() as f32 * 6.0 * s - s;
    let x0 = cx - width / 2.0;
    for (i, c) in words.chars().enumerate() {
        for (row, bits) in glyph(c).iter().enumerate() {
            for col in 0..5 {
                if bits & (0b10000 >> col) != 0
                    && let Some(r) = Rect::from_xywh(x0 + (i * 6 + col) as f32 * s, cy - 3.5 * s + row as f32 * s, s * 0.92, s * 0.92)
                {
                    pixmap.fill_rect(r, &solid([0x3a, 0x40, 0x48], 1.0), Transform::identity(), None);
                }
            }
        }
    }
}

/// The model's picture: the board, letters along the top, numbers down the left.
pub fn png(state: &State, size: u32) -> Vec<u8> {
    let size = size.clamp(128, 2048);
    let (w, h) = (size, (size as f32 * 0.7) as u32);
    let mut pixmap = Pixmap::new(w, h).expect("a picture");
    pixmap.fill(Color::from_rgba8(0xec, 0xee, 0xf0, 255));
    let n = state.game.n();
    let label = w as f32 * 0.05;
    let g = Geometry::fit(n, label, label, w as f32 - label * 1.5, h as f32 - label * 1.5);
    paint_board(&mut pixmap, &g, n, |c| state.game.stone(c), state.game.last());
    let dot = (g.s / 9.0).max(1.0);
    for i in 0..n {
        let (x, y) = g.centre(-1, i16::from(i));
        text(&mut pixmap, &((b'a' + i) as char).to_string(), x, y - g.s * 1.3, dot);
        let (x, y) = g.centre(i16::from(i), -1);
        text(&mut pixmap, &(i + 1).to_string(), x - g.width() * 0.95, y, dot);
    }
    pixmap.encode_png().expect("a png")
}

/// The home tile: a 9 by 9 board in the middle of a game.
pub fn tile() -> Pixmap {
    let (w, h) = (1200u32, 500u32);
    let mut pixmap = Pixmap::new(w, h).expect("a tile");
    pixmap.fill(Color::from_rgba8(0xec, 0xee, 0xf0, 255));
    let g = Geometry::fit(9, 20.0, 12.0, w as f32 - 40.0, h as f32 - 24.0);
    let red = ["e1", "e2", "d3", "d4", "c6", "d5", "c7", "b8"];
    let blue = ["c3", "c4", "e4", "f4", "g3", "h3", "b5", "f5"];
    let cells: Vec<(Cell, Colour)> = red
        .iter()
        .map(|t| (Cell::parse(t, 9).expect("a tile"), Colour::Red))
        .chain(blue.iter().map(|t| (Cell::parse(t, 9).expect("a tile"), Colour::Blue)))
        .collect();
    paint_board(&mut pixmap, &g, 9, |c| cells.iter().find(|(at, _)| *at == c).map(|(_, colour)| *colour), Cell::parse("f5", 9).ok());
    pixmap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_and_the_tile() {
        let session = crate::session::Session::new();
        {
            let mut state = session.lock();
            for t in ["f6", "e7", "f5", "g4", "c3"] {
                let m = hex_core::Move::parse(t, 11).unwrap();
                let colour = state.game.turn().unwrap();
                state.game.play(colour, m).unwrap();
            }
        }
        let png = png(&session.lock(), 800);
        assert_eq!(&png[1..4], b"PNG");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hex-picture.png"), png).unwrap();
        tile().save_png(dir.join("hex-tile.png")).unwrap();
    }
}
