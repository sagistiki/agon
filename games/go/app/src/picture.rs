//! The kaya board drawn in code (look A): a golden board with fine grain, dark brown lines
//! (the edge heavier), star points, coordinates in the margin; matte slate black and shell
//! white stones with a soft shadow; the last move a small red ring. The model's picture and
//! the home tile are painted here whole; the screen uses the same board and stones as sprites.

use go_core::{LETTERS, Point, Stone, star_points};
use tiny_skia::{Color, FillRule, GradientStop, Paint, PathBuilder, Pixmap, Point as At, RadialGradient, Rect, SpreadMode, Stroke, Transform};

use crate::session::State;

/// Look A's colours: the kaya, its grain, the lines, the coordinates, the stones (lit and
/// shaded), and the red of the last move.
pub const KAYA: [u8; 3] = [0xdc, 0xb3, 0x6a];
pub const GRAIN: [u8; 3] = [0xb8, 0x8a, 0x45];
pub const LINE: [u8; 3] = [0x3b, 0x2a, 0x17];
pub const COORD: [u8; 3] = [0x5a, 0x41, 0x22];
pub const BLACK: [u8; 3] = [0x1b, 0x1d, 0x20];
pub const BLACK_HI: [u8; 3] = [0x5a, 0x5e, 0x63];
pub const WHITE: [u8; 3] = [0xf4, 0xef, 0xe4];
pub const WHITE_LO: [u8; 3] = [0xc9, 0xc2, 0xb4];
pub const MARK: [u8; 3] = [0xe0, 0x5a, 0x4f];

/// How faded a dead stone is drawn during the count.
pub const FADED: f32 = 0.38;

fn rgba(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn solid(c: [u8; 3], a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(c, a));
    p.anti_alias = true;
    p
}

/// Where the board lies: a square of `size` at (x0, y0), its lines one cell in from the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub x0: f32,
    pub y0: f32,
    pub size: f32,
    pub n: u8,
}

impl Geometry {
    /// The board as large as fits in the box, centred.
    pub fn fit(n: u8, x: f32, y: f32, w: f32, h: f32) -> Geometry {
        let size = w.min(h).max(1.0);
        Geometry { x0: x + (w - size) / 2.0, y0: y + (h - size) / 2.0, size, n }
    }

    /// From one line to the next.
    pub fn cell(&self) -> f32 {
        self.size / (f32::from(self.n) + 1.0)
    }

    /// Where a point lies, row 1 at the bottom.
    pub fn at(&self, p: Point) -> (f32, f32) {
        let cell = self.cell();
        (self.x0 + cell * (f32::from(p.col) + 1.0), self.y0 + cell * (f32::from(self.n) - f32::from(p.row)))
    }

    /// The point nearest (x, y), when it lies within half a cell of it.
    pub fn point_at(&self, x: f32, y: f32) -> Option<Point> {
        let cell = self.cell();
        let col = ((x - self.x0) / cell - 1.0).round();
        let row = f32::from(self.n) - ((y - self.y0) / cell).round();
        let n = f32::from(self.n);
        ((0.0..n).contains(&col) && (0.0..n).contains(&row)).then(|| Point { col: col as u8, row: row as u8 })
    }

    /// A line's width: the edge heavier, both a little thicker on large boards.
    pub fn line_width(&self, edge: bool) -> f32 {
        let unit = (self.cell() / 27.5).clamp(0.8, 1.8);
        if edge { 1.6 * unit } else { 0.9 * unit }
    }
}

/// The kaya board with its grain, lines and star points (the coordinates are the caller's).
pub fn paint_board(pixmap: &mut Pixmap, g: &Geometry) {
    let s = g.size;
    let k = s / 550.0;
    let mut pb = PathBuilder::new();
    let r = 6.0 * k;
    let (x, y) = (g.x0, g.y0);
    pb.move_to(x + r, y);
    pb.line_to(x + s - r, y);
    pb.quad_to(x + s, y, x + s, y + r);
    pb.line_to(x + s, y + s - r);
    pb.quad_to(x + s, y + s, x + s - r, y + s);
    pb.line_to(x + r, y + s);
    pb.quad_to(x, y + s, x, y + s - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    if let Some(board) = pb.finish() {
        pixmap.fill_path(&board, &solid(KAYA, 1.0), FillRule::Winding, Transform::identity(), None);
    }
    // The grain: forty long gentle waves across the board.
    for i in 0..40 {
        let yy = y + (i as f32 + 0.5) * s / 40.0;
        let mut pb = PathBuilder::new();
        pb.move_to(x, yy);
        pb.quad_to(x + s / 3.0, yy + ((i % 3) as f32 - 1.0) * 3.0 * k, x + s, yy + ((i % 5) as f32 - 2.0) * 2.0 * k);
        if let Some(wave) = pb.finish() {
            let stroke = Stroke { width: (1.0 + (i % 3) as f32 * 0.6) * k, ..Stroke::default() };
            pixmap.stroke_path(&wave, &solid(GRAIN, 0.35), &stroke, Transform::identity(), None);
        }
    }
    let n = g.n;
    for i in 0..n {
        let edge = i == 0 || i == n - 1;
        let stroke = Stroke { width: g.line_width(edge), ..Stroke::default() };
        let (ax, ay) = g.at(Point { col: i, row: 0 });
        let (bx, by) = g.at(Point { col: i, row: n - 1 });
        let (cx, cy) = g.at(Point { col: 0, row: i });
        let (dx, dy) = g.at(Point { col: n - 1, row: i });
        for (from, to) in [((ax, ay), (bx, by)), ((cx, cy), (dx, dy))] {
            let mut pb = PathBuilder::new();
            pb.move_to(from.0, from.1);
            pb.line_to(to.0, to.1);
            if let Some(line) = pb.finish() {
                pixmap.stroke_path(&line, &solid(LINE, 1.0), &stroke, Transform::identity(), None);
            }
        }
    }
    for p in star_points(n) {
        let (sx, sy) = g.at(p);
        if let Some(dot) = PathBuilder::from_circle(sx, sy, g.cell() * 0.11) {
            pixmap.fill_path(&dot, &solid(LINE, 1.0), FillRule::Winding, Transform::identity(), None);
        }
    }
}

/// A stone of radius `r` (a point's half cell times 0.94) round (cx, cy): its soft shadow down
/// and to the right, then the stone, lit from the upper left.
pub fn paint_stone(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, colour: Stone, alpha: f32) {
    if let Some(shadow) = PathBuilder::from_circle(cx + r * 0.12, cy + r * 0.2, r * 0.98) {
        pixmap.fill_path(&shadow, &solid([0, 0, 0], 0.35 * alpha), FillRule::Winding, Transform::identity(), None);
    }
    let (light, dark) = match colour {
        Stone::Black => (BLACK_HI, BLACK),
        Stone::White => (WHITE, WHITE_LO),
    };
    let body = r * 0.97;
    // As the board's SVG: the gradient's centre at 35 % and 30 % of the stone's box, its
    // radius 75 % of the box.
    let centre = At::from_xy(cx - body + 0.70 * body, cy - body + 0.60 * body);
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = RadialGradient::new(
        centre,
        0.0,
        centre,
        1.5 * body,
        vec![GradientStop::new(0.0, rgba(light, alpha)), GradientStop::new(1.0, rgba(dark, alpha))],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or_else(|| tiny_skia::Shader::SolidColor(rgba(dark, alpha)));
    if let Some(stone) = PathBuilder::from_circle(cx, cy, body) {
        pixmap.fill_path(&stone, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// The last move's ring's width: as the board's on 19 lines, never heavy on large boards.
pub fn ring_width(cell: f32) -> f32 {
    (cell * 0.073).clamp(1.5, 3.0)
}

/// The last move: a small red ring on its stone.
pub fn paint_last(pixmap: &mut Pixmap, cx: f32, cy: f32, cell: f32) {
    if let Some(ring) = PathBuilder::from_circle(cx, cy, cell * 0.24) {
        let stroke = Stroke { width: ring_width(cell), ..Stroke::default() };
        pixmap.stroke_path(&ring, &solid(MARK, 1.0), &stroke, Transform::identity(), None);
    }
}

/// A point's owner at the count: a small square, black, or white with a thin dark edge.
pub fn paint_owner(pixmap: &mut Pixmap, cx: f32, cy: f32, cell: f32, owner: Stone, alpha: f32) {
    let side = cell * 0.28;
    let Some(r) = Rect::from_xywh(cx - side / 2.0, cy - side / 2.0, side, side) else {
        return;
    };
    match owner {
        Stone::Black => pixmap.fill_rect(r, &solid(BLACK, alpha), Transform::identity(), None),
        Stone::White => {
            pixmap.fill_rect(r, &solid(WHITE, alpha), Transform::identity(), None);
            let path = PathBuilder::from_rect(r);
            let stroke = Stroke { width: (cell * 0.036).max(0.8), ..Stroke::default() };
            pixmap.stroke_path(&path, &solid(LINE, alpha), &stroke, Transform::identity(), None);
        }
    }
}

/// Capitals (A to T without I) and digits in five by seven dots.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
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

/// Words in dots of `s`, centred on (cx, cy).
fn text(pixmap: &mut Pixmap, words: &str, cx: f32, cy: f32, s: f32) {
    let width = words.chars().count() as f32 * 6.0 * s - s;
    let x0 = cx - width / 2.0;
    for (i, c) in words.chars().enumerate() {
        for (row, bits) in glyph(c).iter().enumerate() {
            for col in 0..5 {
                if bits & (0b10000 >> col) != 0
                    && let Some(r) = Rect::from_xywh(x0 + (i * 6 + col) as f32 * s, cy - 3.5 * s + row as f32 * s, s * 0.92, s * 0.92)
                {
                    pixmap.fill_rect(r, &solid(COORD, 1.0), Transform::identity(), None);
                }
            }
        }
    }
}

/// The coordinates in the board's margin: letters along the top, numbers down the left.
pub fn paint_coords(pixmap: &mut Pixmap, g: &Geometry) {
    let cell = g.cell();
    for i in 0..g.n {
        let (x, _) = g.at(Point { col: i, row: 0 });
        text(pixmap, &(LETTERS[usize::from(i)] as char).to_string(), x, g.y0 + cell * 0.45, cell * 0.045);
        let (_, y) = g.at(Point { col: 0, row: i });
        text(pixmap, &(i + 1).to_string(), g.x0 + cell * 0.42, y, cell * 0.042);
    }
}

/// What a board shows: its stones, which are faded (dead at the count), each point's owner at
/// the count, the last move.
pub struct Scene<'a> {
    pub stone: &'a dyn Fn(Point) -> Option<Stone>,
    pub faded: &'a dyn Fn(Point) -> bool,
    pub owner: &'a dyn Fn(Point) -> Option<Stone>,
    pub last: Option<Point>,
}

/// The stones, the count's squares and the last move, on a board already painted.
pub fn paint_scene(pixmap: &mut Pixmap, g: &Geometry, scene: &Scene) {
    let cell = g.cell();
    let n = g.n;
    for row in 0..n {
        for col in 0..n {
            let p = Point { col, row };
            let (x, y) = g.at(p);
            if let Some(s) = (scene.stone)(p) {
                paint_stone(pixmap, x, y, cell * 0.47, s, if (scene.faded)(p) { FADED } else { 1.0 });
            }
        }
    }
    for row in 0..n {
        for col in 0..n {
            let p = Point { col, row };
            let (x, y) = g.at(p);
            let bare = (scene.stone)(p).is_none() || (scene.faded)(p);
            if bare && let Some(owner) = (scene.owner)(p) {
                paint_owner(pixmap, x, y, cell, owner, 1.0);
            }
        }
    }
    if let Some(p) = scene.last {
        let (x, y) = g.at(p);
        paint_last(pixmap, x, y, cell);
    }
}

/// The model's picture: the board with its coordinates, the stones, the last move, and during
/// the count the faded dead stones and each point's owner.
pub fn png(state: &State, size: u32) -> Vec<u8> {
    let size = size.clamp(128, 2048);
    let mut pixmap = Pixmap::new(size, size).expect("a picture");
    pixmap.fill(Color::from_rgba8(0x0f, 0x13, 0x16, 255));
    let game = &state.game;
    let g = Geometry::fit(game.n(), 0.0, 0.0, size as f32, size as f32);
    paint_board(&mut pixmap, &g);
    paint_coords(&mut pixmap, &g);
    let dead = game.count().map(|c| c.dead.clone()).unwrap_or_default();
    let score = game.count().map(|_| game.score());
    let stone = |p: Point| game.stone(p);
    let faded = |p: Point| dead.contains(&p);
    let owner = |p: Point| score.as_ref().and_then(|s| s.owner(p));
    paint_scene(&mut pixmap, &g, &Scene { stone: &stone, faded: &faded, owner: &owner, last: game.last() });
    pixmap.encode_png().expect("a png")
}

/// The home tile: the lower part of a 19 by 19 board in the middle of a game.
pub fn tile() -> Pixmap {
    let (w, h) = (1200u32, 500u32);
    let mut pixmap = Pixmap::new(w, h).expect("a tile");
    pixmap.fill(rgba(KAYA, 1.0));
    // The board as wide as the tile, its bottom edge a little above the tile's.
    let size = w as f32 * 1.02;
    let g = Geometry { x0: -size * 0.01, y0: h as f32 - size + 6.0, size, n: 19 };
    paint_board(&mut pixmap, &g);
    let black = ["D4", "Q4", "R6", "P3", "P5", "K4", "C6", "F4", "D7"];
    let white = ["O3", "O4", "M3", "F3", "G4", "G5", "Q7", "E6"];
    let at = |t: &str| Point::parse(t, 19).expect("a point");
    let stones: Vec<(Point, Stone)> = black.iter().map(|t| (at(t), Stone::Black)).chain(white.iter().map(|t| (at(t), Stone::White))).collect();
    let stone = |p: Point| stones.iter().find(|(q, _)| *q == p).map(|(_, s)| *s);
    let none = |_: Point| false;
    let nobody = |_: Point| None;
    paint_scene(&mut pixmap, &g, &Scene { stone: &stone, faded: &none, owner: &nobody, last: Some(at("G5")) });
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
            state.new_game(crate::session::Opponent::Model, Stone::Black, 9, 0);
            for t in ["E5", "D5", "D4", "E4", "F4", "C4", "J9"] {
                let m = go_core::Move::parse(t, 9).unwrap();
                let colour = state.game.turn().unwrap();
                state.game.play(colour, m).unwrap();
            }
        }
        let png = png(&session.lock(), 800);
        assert_eq!(&png[1..4], b"PNG");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/go-pictures");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("picture.png"), png).unwrap();
        tile().save_png(dir.join("tile.png")).unwrap();
    }

    #[test]
    fn points_round_trip_through_the_geometry() {
        let g = Geometry::fit(19, 10.0, 20.0, 600.0, 640.0);
        for (c, r) in [(0u8, 0u8), (18, 18), (3, 15), (9, 9)] {
            let p = Point { col: c, row: r };
            let (x, y) = g.at(p);
            assert_eq!(g.point_at(x + g.cell() * 0.4, y - g.cell() * 0.4), Some(p));
        }
        assert_eq!(g.point_at(g.x0 + 2.0, g.y0 + 2.0), None, "the margin is no point");
    }
}
