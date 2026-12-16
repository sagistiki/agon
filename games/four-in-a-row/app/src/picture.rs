//! The frame drawn straight into pixels, as the classic blue frame seen from the front: a
//! glossy blue face with a hole for every cell, the shadowed back seen through the holes,
//! and red and yellow discs with ridged rings. Three layers, so a falling disc passes
//! behind the face: the back, the discs, the face. What a model gets from `game_picture`,
//! and the flat frame on the screen.

use four_in_a_row_core::{COLS, Cell, Outcome, ROWS, Side};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, RadialGradient, Rect,
    Shader, SpreadMode, Stroke, Transform,
};

use crate::session::State;

/// The frame around the cells, in cell widths: its sides, top, and bottom (thicker), and the
/// feet below it.
pub const SIDE: f32 = 0.38;
pub const TOP: f32 = 0.38;
pub const BOTTOM: f32 = 0.55;
pub const FEET: f32 = 0.55;
/// The frame's size with its feet, in cell widths.
pub const WIDTH: f32 = COLS as f32 + SIDE * 2.0;
pub const HEIGHT: f32 = ROWS as f32 + TOP + BOTTOM + FEET;
/// A hole's radius and a disc's, in cell widths.
pub const HOLE: f32 = 0.39;
pub const DISC: f32 = 0.41;

pub const BLUE: [u8; 3] = [0x1f, 0x56, 0xc4];
pub const RED: [u8; 3] = [0xdc, 0x2c, 0x2c];
pub const YELLOW: [u8; 3] = [0xf8, 0xc8, 0x22];
const BACK: [u8; 3] = [0x0e, 0x1a, 0x36];
const GOLD: [u8; 3] = [0xff, 0xe0, 0x7a];
const PAGE: [u8; 3] = [0xf6, 0xf7, 0xf9];

/// How the sides' discs are named in words.
pub fn side_words() -> (&'static str, &'static str) {
    ("red", "yellow")
}

pub fn disc_colour(side: Side) -> [u8; 3] {
    match side {
        Side::First => RED,
        Side::Second => YELLOW,
    }
}

fn rgba(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn rgb(c: [u8; 3]) -> Color {
    rgba(c, 1.0)
}

fn solid(c: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(c);
    paint.anti_alias = true;
    paint
}

fn shade(c: [u8; 3], by: f32) -> [u8; 3] {
    c.map(|v| (f32::from(v) * by).clamp(0.0, 255.0) as u8)
}

fn circle(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r.max(0.1))
}

fn rounded(pb: &mut PathBuilder, r: Rect, radius: f32) {
    let (x0, y0, x1, y1) = (r.left(), r.top(), r.right(), r.bottom());
    pb.move_to(x0 + radius, y0);
    pb.line_to(x1 - radius, y0);
    pb.quad_to(x1, y0, x1, y0 + radius);
    pb.line_to(x1, y1 - radius);
    pb.quad_to(x1, y1, x1 - radius, y1);
    pb.line_to(x0 + radius, y1);
    pb.quad_to(x0, y1, x0, y1 - radius);
    pb.line_to(x0, y0 + radius);
    pb.quad_to(x0, y0, x0 + radius, y0);
    pb.close();
}

/// The middle of a cell, in cell widths from the frame's top-left corner.
pub fn cell_centre(cell: Cell) -> (f32, f32) {
    (
        SIDE + f32::from(cell.col) + 0.5,
        TOP + f32::from(ROWS - 1 - cell.row) + 0.5,
    )
}

/// The column under a point, in cell widths from the frame's corner.
pub fn column_at(x: f32) -> Option<u8> {
    let c = x - SIDE;
    (0.0..COLS as f32).contains(&c).then(|| c as u8)
}

/// The back of the frame, seen through the holes: dark, a little lighter at the top.
pub fn back(unit: f32) -> Pixmap {
    let (w, h) = ((WIDTH * unit).ceil() as u32, (HEIGHT * unit).ceil() as u32);
    let mut pixmap = Pixmap::new(w.max(8), h.max(8)).expect("a back");
    let Some(r) = Rect::from_xywh(SIDE * unit * 0.5, TOP * unit * 0.5, (WIDTH - SIDE) * unit, (ROWS as f32 + TOP) * unit) else {
        return pixmap;
    };
    let mut pb = PathBuilder::new();
    rounded(&mut pb, r, unit * 0.3);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = LinearGradient::new(
            Point::from_xy(0.0, r.top()),
            Point::from_xy(0.0, r.bottom()),
            vec![GradientStop::new(0.0, rgb(shade(BACK, 1.6))), GradientStop::new(1.0, rgb(BACK))],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(rgb(BACK)));
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    pixmap
}

/// A disc seen from the front, its middle at (cx, cy): its shadow on the back, the body with
/// its ridged rings, and the shine on its plastic.
pub fn paint_disc(pixmap: &mut Pixmap, cx: f32, cy: f32, unit: f32, side: Side, alpha: f32) {
    let r = DISC * unit;
    let colour = disc_colour(side);
    if let Some(shadow) = circle(cx + unit * 0.03, cy + unit * 0.05, r) {
        pixmap.fill_path(&shadow, &solid(Color::from_rgba(0.0, 0.0, 0.05, 0.5 * alpha).unwrap_or(Color::BLACK)), FillRule::Winding, Transform::identity(), None);
    }
    if let Some(body) = circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = RadialGradient::new(
            Point::from_xy(cx - r * 0.3, cy - r * 0.35),
            0.0,
            Point::from_xy(cx, cy),
            r * 1.1,
            vec![
                GradientStop::new(0.0, rgba(shade(colour, 1.18), alpha)),
                GradientStop::new(0.6, rgba(colour, alpha)),
                GradientStop::new(1.0, rgba(shade(colour, 0.66), alpha)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(rgba(colour, alpha)));
        pixmap.fill_path(&body, &paint, FillRule::Winding, Transform::identity(), None);
    }
    // The ridges: a dark line with a light one just inside, twice.
    for ring in [0.8, 0.56] {
        for (shift, tone, a) in [(0.0, shade(colour, 0.7), 0.7), (unit * 0.022, shade(colour, 1.25), 0.55)] {
            if let Some(path) = circle(cx, cy, r * ring - shift) {
                let stroke = Stroke {
                    width: (unit * 0.022).max(0.7),
                    ..Default::default()
                };
                pixmap.stroke_path(&path, &solid(rgba(tone, a * alpha)), &stroke, Transform::identity(), None);
            }
        }
    }
    if let Some(shine) = circle(cx - r * 0.38, cy - r * 0.42, r * 0.17) {
        pixmap.fill_path(&shine, &solid(rgba([0xff, 0xff, 0xff], 0.5 * alpha)), FillRule::Winding, Transform::identity(), None);
    }
}

/// One disc alone, `size` pixels a side, for the window to move.
pub fn disc_sprite(side: Side, size: u32) -> Pixmap {
    let size = size.max(8);
    let mut pixmap = Pixmap::new(size, size).expect("a disc");
    let unit = size as f32 / (DISC * 2.0 + 0.12);
    paint_disc(&mut pixmap, size as f32 / 2.0 - unit * 0.015, size as f32 / 2.0 - unit * 0.025, unit, side, 1.0);
    pixmap
}

/// The face of the frame with its holes cut through, its rails, its feet and its shine.
pub fn face(unit: f32) -> Pixmap {
    let (w, h) = ((WIDTH * unit).ceil() as u32, (HEIGHT * unit).ceil() as u32);
    let mut pixmap = Pixmap::new(w.max(8), h.max(8)).expect("a face");
    let body = Rect::from_xywh(0.0, 0.0, WIDTH * unit, (HEIGHT - FEET) * unit).expect("a body");
    // The feet: a stand at each end, under the frame.
    for x in [0.06, WIDTH - 1.14] {
        let mut pb = PathBuilder::new();
        if let Some(r) = Rect::from_xywh((x + 0.08) * unit, (HEIGHT - FEET - 0.3) * unit, 1.0 * unit, (FEET + 0.28) * unit) {
            rounded(&mut pb, r, unit * 0.16);
        }
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.shader = LinearGradient::new(
                Point::from_xy(0.0, (HEIGHT - FEET) * unit),
                Point::from_xy(0.0, HEIGHT * unit),
                vec![GradientStop::new(0.0, rgb(shade(BLUE, 0.8))), GradientStop::new(1.0, rgb(shade(BLUE, 0.55)))],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap_or(Shader::SolidColor(rgb(BLUE)));
            pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    // The face, with every hole cut out of it.
    let mut pb = PathBuilder::new();
    rounded(&mut pb, body, unit * 0.32);
    for col in 0..COLS {
        for row in 0..ROWS {
            let (x, y) = cell_centre(Cell { col, row });
            pb.push_circle(x * unit, y * unit, HOLE * unit);
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(0.0, body.bottom()),
            vec![
                GradientStop::new(0.0, rgb(shade(BLUE, 1.22))),
                GradientStop::new(0.5, rgb(BLUE)),
                GradientStop::new(1.0, rgb(shade(BLUE, 0.78))),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(rgb(BLUE)));
        pixmap.fill_path(&path, &paint, FillRule::EvenOdd, Transform::identity(), None);
    }
    // Every hole's edge: shaded at its top (the face's thickness), lit at its bottom.
    for col in 0..COLS {
        for row in 0..ROWS {
            let (x, y) = cell_centre(Cell { col, row });
            let (cx, cy, r) = (x * unit, y * unit, HOLE * unit);
            let mut arc = |from: f32, to: f32, colour: Color, width: f32| {
                let mut pb = PathBuilder::new();
                let steps = 16;
                for i in 0..=steps {
                    let a = from + (to - from) * i as f32 / steps as f32;
                    let (px, py) = (cx + a.cos() * (r - width / 2.0), cy + a.sin() * (r - width / 2.0));
                    if i == 0 { pb.move_to(px, py) } else { pb.line_to(px, py) }
                }
                if let Some(path) = pb.finish() {
                    let stroke = Stroke {
                        width,
                        line_cap: tiny_skia::LineCap::Round,
                        ..Default::default()
                    };
                    pixmap.stroke_path(&path, &solid(colour), &stroke, Transform::identity(), None);
                }
            };
            use std::f32::consts::PI;
            arc(PI * 1.08, PI * 1.92, rgba(shade(BLUE, 0.42), 0.85), unit * 0.06);
            arc(PI * 0.15, PI * 0.85, rgba([0xc8, 0xdc, 0xff], 0.5), unit * 0.03);
        }
    }
    // A soft shine along the top rail, and the edge of the face.
    if let Some(shine) = Rect::from_xywh(unit * 0.3, unit * 0.06, (WIDTH - 0.6) * unit, TOP * unit * 0.4) {
        let mut pb = PathBuilder::new();
        rounded(&mut pb, shine, TOP * unit * 0.2);
        if let Some(path) = pb.finish() {
            pixmap.fill_path(&path, &solid(rgba([0xff, 0xff, 0xff], 0.16)), FillRule::Winding, Transform::identity(), None);
        }
    }
    let mut pb = PathBuilder::new();
    rounded(&mut pb, body, unit * 0.32);
    if let Some(edge) = pb.finish() {
        let stroke = Stroke {
            width: (unit * 0.03).max(1.0),
            ..Default::default()
        };
        pixmap.stroke_path(&edge, &solid(rgba(shade(BLUE, 0.5), 0.8)), &stroke, Transform::identity(), None);
    }
    pixmap
}

/// A ring round a cell, for the last disc or the four in a line.
pub fn ring(pixmap: &mut Pixmap, cell: Cell, unit: f32, strength: f32, wide: bool) {
    let (x, y) = cell_centre(cell);
    if let Some(path) = circle(x * unit, y * unit, (HOLE + 0.04) * unit) {
        let stroke = Stroke {
            width: unit * if wide { 0.09 } else { 0.05 },
            ..Default::default()
        };
        pixmap.stroke_path(&path, &solid(rgba(GOLD, strength)), &stroke, Transform::identity(), None);
    }
}

/// Five dots wide, seven high: the column numbers under a model's picture.
fn digit(d: u8) -> [&'static str; 7] {
    match d {
        1 => ["  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        2 => [" ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####"],
        3 => ["#### ", "    #", "    #", " ### ", "    #", "    #", "#### "],
        4 => ["   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # "],
        5 => ["#####", "#    ", "#### ", "    #", "    #", "#   #", " ### "],
        6 => [" ### ", "#    ", "#    ", "#### ", "#   #", "#   #", " ### "],
        _ => ["#####", "    #", "   # ", "  #  ", "  #  ", " #   ", " #   "],
    }
}

/// A model's picture: the whole frame with its discs, the last ringed, the line of four
/// ringed wide, the column numbers below; about `width` pixels wide (256 to 768).
pub fn png(state: &State, width: u32) -> Vec<u8> {
    let width = width.clamp(256, 768);
    let unit = width as f32 / (WIDTH + 0.4);
    let height = ((HEIGHT + 1.1) * unit).ceil() as u32;
    let Some(mut pixmap) = Pixmap::new(width, height) else {
        return Vec::new();
    };
    pixmap.fill(rgb(PAGE));
    let (ox, oy) = (unit * 0.2, unit * 0.2);
    let at = Transform::from_translate(ox, oy);
    pixmap.draw_pixmap(0, 0, back(unit).as_ref(), &tiny_skia::PixmapPaint::default(), at, None);
    for (cell, side) in state.game.board().discs() {
        let (x, y) = cell_centre(cell);
        paint_disc(&mut pixmap, ox + x * unit, oy + y * unit, unit, side, 1.0);
    }
    pixmap.draw_pixmap(0, 0, face(unit).as_ref(), &tiny_skia::PixmapPaint::default(), at, None);
    let mut rings = Pixmap::new(width, height).expect("rings");
    if let Some(Outcome::Line(_, cells)) = state.game.outcome() {
        for &cell in cells {
            ring(&mut rings, cell, unit, 1.0, true);
        }
    } else if let Some(last) = state.game.drops().last() {
        ring(&mut rings, last.cell, unit, 1.0, false);
    }
    pixmap.draw_pixmap(0, 0, rings.as_ref(), &tiny_skia::PixmapPaint::default(), at, None);
    let dot = (unit * 0.06).max(1.0);
    let ink = solid(rgb([0x2a, 0x34, 0x48]));
    for col in 0..COLS {
        let (x, _) = cell_centre(Cell { col, row: 0 });
        let (cx, cy) = (ox + x * unit, oy + (HEIGHT + 0.45) * unit);
        for (r, line) in digit(col + 1).iter().enumerate() {
            for (c, mark) in line.chars().enumerate() {
                if mark == '#'
                    && let Some(rect) = Rect::from_xywh(cx - 2.5 * dot + c as f32 * dot, cy - 3.5 * dot + r as f32 * dot, dot, dot)
                {
                    pixmap.fill_rect(rect, &ink, Transform::identity(), None);
                }
            }
        }
    }
    pixmap.encode_png().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    fn a_game(cols: &str) -> Session {
        let session = Session::new();
        {
            let mut state = session.lock();
            state.new_game(crate::session::Opponent::Person, Side::First);
            for c in cols.chars() {
                assert!(state.board_drop(c.to_digit(10).unwrap() as u8 - 1));
            }
        }
        session
    }

    #[test]
    fn the_picture_is_small_and_reads_as_png() {
        let session = a_game("4433526");
        let png = png(&session.lock(), 448);
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(png.len() < 120_000, "{}", png.len());
        assert_eq!(column_at(SIDE + 3.5), Some(3));
        assert_eq!(column_at(SIDE - 0.1), None);
    }

    /// `cargo test -p agon-four-in-a-row picture -- --ignored` writes docs/looks/four-2d*.png.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn pictures_to_look_at() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        std::fs::write(dir.join("four-2d.png"), png(&a_game("4453362").lock(), 900)).unwrap();
        std::fs::write(dir.join("four-2d-won.png"), png(&a_game("1122334").lock(), 900)).unwrap();
    }
}
