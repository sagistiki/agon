//! A picture of the board, drawn straight into pixels: what a model that reads images gets
//! from `game_picture`, and the board's look in one place. Seen from one side, with that
//! side's point numbers written along the edges.

use backgammon_core::{Board, Side};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, Rect,
    Shader, SpreadMode, Stroke, Transform,
};

use crate::layout::{
    BAR, FRAME, HALF, HEIGHT, OUTER_HEIGHT, OUTER_WIDTH, POINT_LENGTH, TRAY, WIDTH, checkers,
    point_place, tray_slot,
};
use crate::motion::Hidden;

/// The colours of the wood, as the chess board has them.
pub const FRAME_WOOD: [u8; 3] = [0x4d, 0x30, 0x1f];
pub const FIELD_WOOD: [u8; 3] = [0xd6, 0xb7, 0x87];
pub const DARK_POINT: [u8; 3] = [0x78, 0x4d, 0x30];
pub const LIGHT_POINT: [u8; 3] = [0xf2, 0xe4, 0xc6];
pub const IVORY: [u8; 3] = [0xf4, 0xec, 0xdc];
pub const IVORY_EDGE: [u8; 3] = [0xb9, 0xa8, 0x8a];
pub const INK: [u8; 3] = [0x2c, 0x28, 0x2a];
pub const INK_EDGE: [u8; 3] = [0x0f, 0x0d, 0x0e];

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

fn solid(c: [u8; 3]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(rgb(c));
    paint.anti_alias = true;
    paint
}

fn shade(c: [u8; 3], by: f32) -> [u8; 3] {
    c.map(|v| (f32::from(v) * by).clamp(0.0, 255.0) as u8)
}

/// The ten digits, five dots wide and seven high.
fn digit(d: u8) -> [&'static str; 7] {
    match d {
        0 => [" ### ", "#   #", "#  ##", "# # #", "##  #", "#   #", " ### "],
        1 => ["  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        2 => [" ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####"],
        3 => ["#### ", "    #", "    #", " ### ", "    #", "    #", "#### "],
        4 => ["   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # "],
        5 => ["#####", "#    ", "#### ", "    #", "    #", "#   #", " ### "],
        6 => [" ### ", "#    ", "#    ", "#### ", "#   #", "#   #", " ### "],
        7 => ["#####", "    #", "   # ", "  #  ", "  #  ", " #   ", " #   "],
        8 => [" ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### "],
        _ => [" ### ", "#   #", "#   #", " ####", "    #", "    #", " ### "],
    }
}

/// Writes a number centred at a point, each dot `dot` pixels wide.
fn number(pixmap: &mut Pixmap, value: u32, centre: (f32, f32), dot: f32, colour: [u8; 3]) {
    let digits: Vec<u8> = value.to_string().bytes().map(|b| b - b'0').collect();
    let width = digits.len() as f32 * 6.0 * dot - dot;
    let mut paint = Paint::default();
    paint.set_color(rgb(colour));
    paint.anti_alias = false;
    for (i, d) in digits.iter().enumerate() {
        let x0 = centre.0 - width / 2.0 + i as f32 * 6.0 * dot;
        let y0 = centre.1 - 3.5 * dot;
        for (row, line) in digit(*d).iter().enumerate() {
            for (col, mark) in line.chars().enumerate() {
                if mark == '#'
                    && let Some(rect) =
                        Rect::from_xywh(x0 + col as f32 * dot, y0 + row as f32 * dot, dot, dot)
                {
                    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
                }
            }
        }
    }
}

/// What is on the board besides the checkers.
#[derive(Clone, Debug, Default)]
pub struct Extras {
    /// The dice of the roll and how many of them are still to be played.
    pub dice: Option<(u8, u8, usize)>,
    /// Whose roll it is.
    pub roller: Option<Side>,
}

/// One die alone on a clear square, `size` pixels a side: what the window throws across the
/// board.
pub fn die_sprite(value: u8, faded: bool, size: u32) -> Pixmap {
    let size = size.max(8);
    let mut pixmap = Pixmap::new(size, size).expect("a die has a size");
    let edge = size as f32 * 0.04;
    die(&mut pixmap, (edge, edge), size as f32 - edge * 2.0, value, faded);
    pixmap
}

/// One die face, `size` pixels wide, at its top-left corner.
fn die(pixmap: &mut Pixmap, at: (f32, f32), size: f32, value: u8, faded: bool) {
    let face = if faded { shade(IVORY, 0.78) } else { IVORY };
    let r = size * 0.2;
    let (x, y) = at;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + size - r, y);
    pb.quad_to(x + size, y, x + size, y + r);
    pb.line_to(x + size, y + size - r);
    pb.quad_to(x + size, y + size, x + size - r, y + size);
    pb.line_to(x + r, y + size);
    pb.quad_to(x, y + size, x, y + size - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &solid(face), FillRule::Winding, Transform::identity(), None);
        let stroke = Stroke {
            width: (size * 0.05).max(1.0),
            ..Default::default()
        };
        pixmap.stroke_path(&path, &solid(IVORY_EDGE), &stroke, Transform::identity(), None);
    }
    let pip = |px: f32, py: f32, pixmap: &mut Pixmap| {
        if let Some(path) =
            PathBuilder::from_circle(x + px * size, y + py * size, size * 0.095)
        {
            pixmap.fill_path(
                &path,
                &solid(if faded { shade(INK, 2.4) } else { INK }),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    };
    let (a, b, c) = (0.27, 0.5, 0.73);
    let spots: &[(f32, f32)] = match value {
        1 => &[(b, b)],
        2 => &[(a, a), (c, c)],
        3 => &[(a, a), (b, b), (c, c)],
        4 => &[(a, a), (c, a), (a, c), (c, c)],
        5 => &[(a, a), (c, a), (b, b), (a, c), (c, c)],
        _ => &[(a, a), (c, a), (a, b), (c, b), (a, c), (c, c)],
    };
    for &(px, py) in spots {
        pip(px, py, pixmap);
    }
}

/// A checker lying flat, its middle at (cx, cy), `unit` pixels wide: a soft shadow under it,
/// the body, its rim and the ring turned into its face.
pub fn paint_checker(pixmap: &mut Pixmap, cx: f32, cy: f32, unit: f32, side: Side) {
    let radius = unit * 0.45;
    let (body, edge) = match side {
        Side::White => (IVORY, IVORY_EDGE),
        Side::Black => (INK, INK_EDGE),
    };
    if let Some(shadow) = PathBuilder::from_circle(cx + unit * 0.03, cy + unit * 0.05, radius) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(0, 0, 0, 46));
        paint.anti_alias = true;
        pixmap.fill_path(&shadow, &paint, FillRule::Winding, Transform::identity(), None);
    }
    if let Some(disc) = PathBuilder::from_circle(cx, cy, radius) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = LinearGradient::new(
            Point::from_xy(cx, cy - radius),
            Point::from_xy(cx, cy + radius),
            vec![
                GradientStop::new(0.0, rgb(shade(body, 1.08))),
                GradientStop::new(1.0, rgb(shade(body, 0.86))),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(rgb(body)));
        pixmap.fill_path(&disc, &paint, FillRule::Winding, Transform::identity(), None);
        let stroke = Stroke {
            width: (unit * 0.035).max(1.0),
            ..Default::default()
        };
        pixmap.stroke_path(&disc, &solid(edge), &stroke, Transform::identity(), None);
    }
    if let Some(ring) = PathBuilder::from_circle(cx, cy, radius * 0.62) {
        let stroke = Stroke {
            width: (unit * 0.03).max(1.0),
            ..Default::default()
        };
        let tone = match side {
            Side::White => shade(IVORY, 0.8),
            Side::Black => shade(INK, 1.9),
        };
        pixmap.stroke_path(&ring, &solid(tone), &stroke, Transform::identity(), None);
    }
}

/// A sprite's side in checker widths.
pub const SPRITE: f32 = 1.25;

/// One checker alone on a clear square, `SPRITE` checker widths a side with the checker
/// `unit` pixels wide in its middle: what the window carries across the board when a
/// checker moves.
pub fn checker_sprite(side: Side, unit: f32) -> Pixmap {
    let size = (unit * SPRITE).ceil().max(4.0) as u32;
    let mut pixmap = Pixmap::new(size, size).expect("a sprite has a size");
    paint_checker(&mut pixmap, size as f32 / 2.0, size as f32 / 2.0, unit, side);
    pixmap
}

/// Draws the board `width` pixels wide, seen from `below`'s side, with `below`'s point
/// numbers along the edges when `numbers` is set.
pub fn draw(board: &Board, below: Side, extras: &Extras, width: u32, numbers: bool) -> Pixmap {
    draw_with(board, below, extras, width, numbers, &Hidden::default())
}

/// As `draw`, leaving out the checkers that are in the air (the window draws those itself).
pub fn draw_with(
    board: &Board,
    below: Side,
    extras: &Extras,
    width: u32,
    numbers: bool,
    hidden: &Hidden,
) -> Pixmap {
    let margin = if numbers { 0.62 } else { 0.0 };
    let unit = width as f32 / OUTER_WIDTH;
    let height = ((OUTER_HEIGHT + margin * 2.0) * unit).round() as u32;
    let mut pixmap = Pixmap::new(width, height.max(8)).expect("a picture has a size");
    if numbers {
        pixmap.fill(Color::from_rgba8(0xf6, 0xf7, 0xf9, 255));
    }
    let top = margin * unit;
    // The field's corner in pixels.
    let (fx, fy) = (FRAME * unit, top + FRAME * unit);
    let at = |x: f32, y: f32| (fx + x * unit, fy + y * unit);

    // The frame, the field's two halves, the tray.
    let frame = Rect::from_xywh(0.0, top, width as f32, OUTER_HEIGHT * unit).expect("a frame");
    let mut wood = Paint::default();
    wood.anti_alias = true;
    wood.shader = LinearGradient::new(
        Point::from_xy(0.0, top),
        Point::from_xy(0.0, top + OUTER_HEIGHT * unit),
        vec![
            GradientStop::new(0.0, rgb(shade(FRAME_WOOD, 1.12))),
            GradientStop::new(1.0, rgb(shade(FRAME_WOOD, 0.9))),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(rgb(FRAME_WOOD)));
    let rounded = |r: Rect, radius: f32| {
        let mut pb = PathBuilder::new();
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
        pb.finish().expect("a rounded rect")
    };
    pixmap.fill_path(
        &rounded(frame, unit * 0.45),
        &wood,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    for (x, w) in [(0.0, HALF), (HALF + BAR, HALF)] {
        let (px, py) = at(x, 0.0);
        if let Some(rect) = Rect::from_xywh(px, py, w * unit, HEIGHT * unit) {
            pixmap.fill_path(
                &rounded(rect, unit * 0.12),
                &solid(FIELD_WOOD),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    let (tx, ty) = at(WIDTH + FRAME, 0.0);
    if let Some(rect) = Rect::from_xywh(tx, ty, TRAY * unit, HEIGHT * unit) {
        pixmap.fill_path(
            &rounded(rect, unit * 0.12),
            &solid(shade(FRAME_WOOD, 0.72)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    // The twenty-four points.
    for point in 1..=24u8 {
        let (x, is_top) = point_place(point);
        let (base_y, tip_y) = if is_top {
            (0.0, POINT_LENGTH)
        } else {
            (HEIGHT, HEIGHT - POINT_LENGTH)
        };
        let mut pb = PathBuilder::new();
        let (ax, ay) = at(x - 0.46, base_y);
        let (bx, by) = at(x + 0.46, base_y);
        let (cx, cy) = at(x, tip_y);
        pb.move_to(ax, ay);
        pb.line_to(bx, by);
        pb.line_to(cx, cy);
        pb.close();
        // Dark and light in turn, the same colour facing across the board.
        let dark = point % 2 == 0;
        if let Some(path) = pb.finish() {
            pixmap.fill_path(
                &path,
                &solid(if dark { DARK_POINT } else { LIGHT_POINT }),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        if numbers {
            let (nx, _) = at(x, 0.0);
            let ny = if is_top {
                top - margin * unit * 0.5
            } else {
                top + (OUTER_HEIGHT + margin * 0.5) * unit
            };
            number(
                &mut pixmap,
                u32::from(point),
                (nx, ny),
                (unit * 0.055).max(1.0).round(),
                [0x3a, 0x45, 0x55],
            );
        }
    }

    // The checkers, the lower layers first.
    let mut lying = checkers(board, below);
    lying.sort_by_key(|c| c.layer);
    for c in &lying {
        if hidden.lying.contains(c) {
            continue;
        }
        let (cx, cy) = at(c.x, c.y);
        paint_checker(&mut pixmap, cx, cy, unit, c.side);
    }
    // More than five on a point: their number on the one lying on top.
    for point in 1..=24u8 {
        if let Some((side, count)) = board.at(below, point)
            && count > 5
            && let Some(last) = lying.iter().rev().find(|c| c.point == point)
            && !hidden.lying.contains(last)
        {
            let (cx, cy) = at(last.x, last.y);
            number(
                &mut pixmap,
                u32::from(count),
                (cx, cy),
                (unit * 0.06).max(1.0).round(),
                if side == Side::White { INK } else { IVORY },
            );
        }
    }

    // Checkers borne off, standing on edge in the tray.
    for side in [Side::White, Side::Black] {
        let (body, edge) = match side {
            Side::White => (IVORY, IVORY_EDGE),
            Side::Black => (INK, INK_EDGE),
        };
        let shown = board.off(side).saturating_sub(hidden.off[side as usize]);
        for k in 0..shown {
            let (x, y) = tray_slot(below, side, k);
            let (px, py) = at(x - 0.45, y - 0.13);
            if let Some(rect) = Rect::from_xywh(px, py, 0.9 * unit, 0.26 * unit) {
                let path = rounded(rect, unit * 0.06);
                pixmap.fill_path(&path, &solid(body), FillRule::Winding, Transform::identity(), None);
                let stroke = Stroke {
                    width: 1.0,
                    ..Default::default()
                };
                pixmap.stroke_path(&path, &solid(edge), &stroke, Transform::identity(), None);
            }
        }
    }

    // The dice, on the right half for the side below and on the left for the other.
    if let Some((a, b, left)) = extras.dice {
        let size = unit * 0.9;
        let on_right = extras.roller.is_none_or(|r| r == below);
        let middle = if on_right { HALF + BAR + HALF / 2.0 } else { HALF / 2.0 };
        let faces: Vec<u8> = if a == b { vec![a; 4] } else { vec![a, b] };
        let total = faces.len() as f32 * 1.1 - 0.2;
        for (i, value) in faces.iter().enumerate() {
            let (px, py) = at(middle - total / 2.0 + i as f32 * 1.1, HEIGHT / 2.0 - 0.45);
            // The dice already played are the first ones, faded.
            let used = i < faces.len().saturating_sub(left);
            die(&mut pixmap, (px, py), size, *value, used);
        }
    }
    pixmap
}

/// The picture as a PNG, about `width` pixels wide (256 to 768).
pub fn png(board: &Board, below: Side, extras: &Extras, width: u32) -> Vec<u8> {
    draw(board, below, extras, width.clamp(256, 768), true)
        .encode_png()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p agon-backgammon picture -- --ignored` writes docs/looks/backgammon-2d.png.
    #[test]
    #[ignore = "writes a picture to look at"]
    fn picture_to_look_at() {
        let mut board = Board::start();
        // A few moves in, with a checker on the bar and two borne off, to see everything.
        board.set(Side::White, 24, 1);
        board.set(Side::White, 20, 1);
        board.set(Side::Black, 13, 4);
        board.set_bar(Side::Black, 1);
        board.set(Side::White, 6, 4);
        board.set(Side::White, 5, 2);
        board.set(Side::White, 8, 2);
        let extras = Extras {
            dice: Some((5, 3, 1)),
            roller: Some(Side::White),
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        std::fs::create_dir_all(&dir).unwrap();
        draw(&board, Side::White, &extras, 1400, true)
            .save_png(dir.join("backgammon-2d.png"))
            .unwrap();
        let small = png(&board, Side::White, &extras, 448);
        println!("picture: {} bytes", small.len());
        assert!(small.len() < 100_000);
    }
}
