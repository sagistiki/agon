//! The pegboard drawn in code (look B): a walnut slab, brass pegs at the dots, painted sticks
//! laid between them, wooden tiles in the boxes. The model's picture adds letters and numbers;
//! the screen draws the same pieces as sprites.

use dots_core::{BoxAt, Dot, Line};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, RadialGradient, Rect, SpreadMode,
    Stroke, Transform,
};

use crate::session::State;

pub const WALNUT_LIGHT: [u8; 3] = [0x6c, 0x43, 0x2a];
pub const WALNUT_DARK: [u8; 3] = [0x4a, 0x2c, 0x1b];
pub const WALNUT_EDGE: [u8; 3] = [0x3e, 0x24, 0x14];
pub const BRASS_LIGHT: [u8; 3] = [0xf2, 0xd5, 0x9a];
pub const BRASS: [u8; 3] = [0xc9, 0x9a, 0x45];
pub const BRASS_DARK: [u8; 3] = [0x7d, 0x5a, 0x22];
pub const BLUE: [u8; 3] = [0x3d, 0x7b, 0xe0];
pub const BLUE_RIM: [u8; 3] = [0x24, 0x50, 0x8f];
pub const RED: [u8; 3] = [0xe0, 0x50, 0x3d];
pub const RED_RIM: [u8; 3] = [0x97, 0x26, 0x1b];
pub const GOLD: [u8; 3] = [0xff, 0xe7, 0xa8];

fn rgba(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn solid(c: [u8; 3], a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(c, a));
    p.anti_alias = true;
    p
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

/// The walnut slab: a gradient from the top left, faint grain, a dark edge.
pub fn paint_slab(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32) {
    let Some(path) = rounded(x, y, w, h, w.min(h) * 0.035) else { return };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = LinearGradient::new(
        Point::from_xy(x, y),
        Point::from_xy(x + w, y + h),
        vec![GradientStop::new(0.0, rgba(WALNUT_LIGHT, 1.0)), GradientStop::new(1.0, rgba(WALNUT_DARK, 1.0))],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("a gradient");
    pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    // The grain: long faint waves across the slab, clipped to it.
    let mut mask = tiny_skia::Mask::new(pixmap.width(), pixmap.height()).expect("a mask");
    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    let lines = (h / (w.max(h) / 14.0)).ceil() as usize + 1;
    for i in 0..lines {
        let gy = y + i as f32 * h / lines as f32 + h * 0.02;
        let mut pb = PathBuilder::new();
        pb.move_to(x, gy);
        pb.cubic_to(x + w * 0.35, gy - h * 0.012, x + w * 0.62, gy + h * 0.02, x + w, gy - h * 0.004);
        if let Some(wave) = pb.finish() {
            let stroke = Stroke { width: (w / 600.0).max(0.8), ..Stroke::default() };
            pixmap.stroke_path(&wave, &solid(WALNUT_EDGE, 0.18), &stroke, Transform::identity(), Some(&mask));
        }
    }
    let stroke = Stroke { width: (w / 260.0).max(1.5), ..Stroke::default() };
    pixmap.stroke_path(&path, &solid(WALNUT_EDGE, 1.0), &stroke, Transform::identity(), None);
}

/// A brass peg: its shadow down and right, a highlight from the upper left.
pub fn paint_peg(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32) {
    if let Some(shadow) = PathBuilder::from_circle(cx + r * 0.17, cy + r * 0.28, r) {
        pixmap.fill_path(&shadow, &solid([0, 0, 0], 0.3), FillRule::Winding, Transform::identity(), None);
    }
    let Some(head) = PathBuilder::from_circle(cx, cy, r) else { return };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = RadialGradient::new(
        Point::from_xy(cx - r * 0.3, cy - r * 0.4),
        0.0,
        Point::from_xy(cx - r * 0.3, cy - r * 0.4),
        r * 1.4,
        vec![
            GradientStop::new(0.0, rgba(BRASS_LIGHT, 1.0)),
            GradientStop::new(0.6, rgba(BRASS, 1.0)),
            GradientStop::new(1.0, rgba(BRASS_DARK, 1.0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("a gradient");
    pixmap.fill_path(&head, &paint, FillRule::Winding, Transform::identity(), None);
    let stroke = Stroke { width: (r * 0.12).max(0.8), ..Stroke::default() };
    pixmap.stroke_path(&head, &solid([0x6b, 0x4a, 0x1a], 1.0), &stroke, Transform::identity(), None);
}

/// Where a stick lies between two pegs `step` apart: it stops short of each.
pub fn stick_rect(a: (f32, f32), b: (f32, f32), step: f32) -> (f32, f32, f32, f32) {
    // As the mockup: the stick starts under each peg's rim; the peg is drawn over its end.
    let gap = step * 0.08;
    let thick = step * 0.12;
    if (a.1 - b.1).abs() < 0.5 {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        (x0 + gap, a.1 - thick / 2.0, x1 - x0 - 2.0 * gap, thick)
    } else {
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        (a.0 - thick / 2.0, y0 + gap, thick, y1 - y0 - 2.0 * gap)
    }
}

/// A painted stick in `rect` (x, y, w, h): its shadow, its paint, a darker rim.
pub fn paint_stick(pixmap: &mut Pixmap, rect: (f32, f32, f32, f32), blue: bool, alpha: f32) {
    let (x, y, w, h) = rect;
    let r = w.min(h) / 2.0;
    let (fill, rim) = if blue { (BLUE, BLUE_RIM) } else { (RED, RED_RIM) };
    if let Some(shadow) = rounded(x + r * 0.35, y + r * 0.5, w, h, r) {
        pixmap.fill_path(&shadow, &solid([0, 0, 0], 0.25 * alpha), FillRule::Winding, Transform::identity(), None);
    }
    if let Some(body) = rounded(x, y, w, h, r) {
        pixmap.fill_path(&body, &solid(fill, alpha), FillRule::Winding, Transform::identity(), None);
        let stroke = Stroke { width: (r * 0.25).max(0.8), ..Stroke::default() };
        pixmap.stroke_path(&body, &solid(rim, alpha), &stroke, Transform::identity(), None);
    }
}

/// The last line's gold outline round its stick.
pub fn paint_last(pixmap: &mut Pixmap, rect: (f32, f32, f32, f32)) {
    let (x, y, w, h) = rect;
    let pad = w.min(h) * 0.35;
    if let Some(ring) = rounded(x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad, w.min(h) / 2.0 + pad) {
        let stroke = Stroke { width: (w.min(h) * 0.2).max(1.5), ..Stroke::default() };
        pixmap.stroke_path(&ring, &solid(GOLD, 1.0), &stroke, Transform::identity(), None);
    }
}

/// A wooden tile of the owner's colour inside a box of `step` with its top left at (x, y).
pub fn paint_tile(pixmap: &mut Pixmap, x: f32, y: f32, step: f32, blue: bool, alpha: f32) {
    let inset = step * 0.12;
    let side = step - 2.0 * inset;
    let (fill, rim) = if blue { (BLUE, BLUE_RIM) } else { (RED, RED_RIM) };
    if let Some(tile) = rounded(x + inset, y + inset, side, side, step * 0.08) {
        pixmap.fill_path(&tile, &solid(fill, 0.85 * alpha), FillRule::Winding, Transform::identity(), None);
        let stroke = Stroke { width: (step * 0.02).max(1.0), ..Stroke::default() };
        pixmap.stroke_path(&tile, &solid(rim, alpha), &stroke, Transform::identity(), None);
    }
    if let Some(sheen) = rounded(x + inset + step * 0.04, y + inset + step * 0.04, side - step * 0.08, step * 0.08, step * 0.04) {
        pixmap.fill_path(&sheen, &solid([255, 255, 255], 0.22 * alpha), FillRule::Winding, Transform::identity(), None);
    }
}

/// What a board shows: its sticks (and whose), its tiles, the last line.
#[derive(Clone, Debug, Default)]
pub struct Pieces {
    pub sticks: Vec<(Line, bool)>,
    pub tiles: Vec<(BoxAt, bool)>,
    pub last: Option<Line>,
}

impl Pieces {
    /// The pieces of the game in `state`, blue as `state.blue()` says.
    pub fn of(state: &State) -> Pieces {
        let blue = state.blue();
        let moves = state.game.moves();
        Pieces {
            sticks: moves.iter().map(|d| (d.line, d.side == blue)).collect(),
            tiles: moves.iter().flat_map(|d| d.boxes.iter().map(move |b| (*b, d.side == blue))).collect(),
            last: moves.last().map(|d| d.line),
        }
    }
}

/// A board of `cols` by `rows` boxes, its top-left dot at (x, y), dots `step` apart.
pub fn paint_board(pixmap: &mut Pixmap, cols: u8, rows: u8, x: f32, y: f32, step: f32, pieces: &Pieces) {
    let margin = step * 0.42;
    paint_slab(pixmap, x - margin, y - margin, f32::from(cols) * step + 2.0 * margin, f32::from(rows) * step + 2.0 * margin);
    let at = |d: Dot| (x + f32::from(d.col) * step, y + f32::from(d.row) * step);
    for (b, blue) in &pieces.tiles {
        paint_tile(pixmap, x + f32::from(b.col) * step, y + f32::from(b.row) * step, step, *blue, 1.0);
    }
    for (line, blue) in &pieces.sticks {
        paint_stick(pixmap, stick_rect(at(line.from), at(line.to()), step), *blue, 1.0);
    }
    if let Some(line) = pieces.last {
        paint_last(pixmap, stick_rect(at(line.from), at(line.to()), step));
    }
    for row in 0..=rows {
        for col in 0..=cols {
            let (cx, cy) = at(Dot { col, row });
            paint_peg(pixmap, cx, cy, step * 0.09);
        }
    }
}

/// Letters and digits in five by seven dots, each row's bits from the left.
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

/// Text in dots, centred on (cx, cy), each dot `s` wide.
fn text(pixmap: &mut Pixmap, words: &str, cx: f32, cy: f32, s: f32, colour: [u8; 3]) {
    let width = words.chars().count() as f32 * 6.0 * s - s;
    let x0 = cx - width / 2.0;
    for (i, c) in words.chars().enumerate() {
        for (row, bits) in glyph(c).iter().enumerate() {
            for col in 0..5 {
                if bits & (0b10000 >> col) != 0
                    && let Some(r) = Rect::from_xywh(x0 + (i * 6 + col) as f32 * s, cy - 3.5 * s + row as f32 * s, s * 0.92, s * 0.92)
                {
                    pixmap.fill_rect(r, &solid(colour, 1.0), Transform::identity(), None);
                }
            }
        }
    }
}

/// The model's picture: the board on a light ground, letters along the top, numbers down the left.
pub fn png(state: &State, size: u32) -> Vec<u8> {
    let size = size.clamp(128, 2048);
    let mut pixmap = Pixmap::new(size, size).expect("a picture");
    pixmap.fill(Color::from_rgba8(0xe8, 0xeb, 0xee, 255));
    let n = state.game.n();
    let (label, pad) = (size as f32 * 0.07, size as f32 * 0.03);
    // The slab reaches 0.42 of a step past the outer dots on every side.
    let step = (size as f32 - label - 2.0 * pad) / (f32::from(n) + 0.84);
    let (x, y) = (label + pad + 0.42 * step, label + pad + 0.42 * step);
    paint_board(&mut pixmap, n, n, x, y, step, &Pieces::of(state));
    let s = (label / 11.0).max(1.0);
    for i in 0..=n {
        text(&mut pixmap, &((b'a' + i) as char).to_string(), x + f32::from(i) * step, label * 0.45, s, [0x3a, 0x40, 0x48]);
        text(&mut pixmap, &(i + 1).to_string(), label * 0.45, y + f32::from(i) * step, s, [0x3a, 0x40, 0x48]);
    }
    pixmap.encode_png().expect("a png")
}

/// What the home tile shows: a strip of the pegboard in the middle of a game.
fn tile_pieces() -> Pieces {
    let line = |t: &str| Line::parse(t, 8).expect("a line");
    let blue = ["a1-b1", "b1-c1", "a1-a2", "c2-d2", "d1-d2", "e3-f3", "g2-g3", "c3-c4", "e1-f1", "h3-h4"];
    let red = ["a2-b2", "b1-b2", "c1-c2", "b2-c2", "d2-e2", "f1-f2", "a3-b3", "b3-b4", "f3-f4", "g1-h1", "e2-e3"];
    let mut pieces = Pieces::default();
    pieces.sticks.extend(blue.iter().map(|t| (line(t), true)));
    pieces.sticks.extend(red.iter().map(|t| (line(t), false)));
    pieces.tiles = vec![(BoxAt { col: 0, row: 0 }, true), (BoxAt { col: 1, row: 0 }, false)];
    pieces.last = Some(line("h3-h4"));
    pieces
}

/// The home tile: a wide strip of the pegboard in the middle of a game.
pub fn tile() -> Pixmap {
    let (w, h) = (1200u32, 500u32);
    let mut pixmap = Pixmap::new(w, h).expect("a tile");
    pixmap.fill(Color::from_rgba8(0x2a, 0x1c, 0x12, 255));
    let step = 128.0;
    paint_board(&mut pixmap, 8, 3, (w as f32 - 8.0 * step) / 2.0, (h as f32 - 3.0 * step) / 2.0, step, &tile_pieces());
    pixmap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticks_reach_their_pegs() {
        // As the mockup: a stick starts 0.08 of a box from each peg's centre, under the peg.
        let (_, _, w, _) = stick_rect((0.0, 0.0), (100.0, 0.0), 100.0);
        assert!((w - 84.0).abs() < 0.01, "{w}");
    }

    #[test]
    fn the_tile_shows_a_possible_board() {
        // Every tile on the home tile sits inside four sticks.
        let pieces = tile_pieces();
        for (b, _) in &pieces.tiles {
            let d = |c, r| Dot { col: c, row: r };
            for side in [
                Line { from: d(b.col, b.row), down: false },
                Line { from: d(b.col, b.row + 1), down: false },
                Line { from: d(b.col, b.row), down: true },
                Line { from: d(b.col + 1, b.row), down: true },
            ] {
                assert!(pieces.sticks.iter().any(|(l, _)| *l == side), "box {b} has no {side}");
            }
        }
    }

    #[test]
    fn the_picture_is_a_png() {
        let session = crate::session::Session::new();
        {
            let mut state = session.lock();
            for t in ["a1-b1", "a1-a2", "b1-b2", "e5-f5", "a2-b2", "c3-c4", "d4-e4"] {
                let line = Line::parse(t, 5).unwrap();
                let side = state.game.turn().unwrap();
                state.game.draw(side, line).unwrap();
            }
        }
        let png = png(&session.lock(), 640);
        assert_eq!(&png[1..4], b"PNG");
        let tile = tile();
        assert_eq!(tile.width(), 1200);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("dots-picture.png"), png).unwrap();
        tile.save_png(dir.join("dots-tile.png")).unwrap();
    }
}
