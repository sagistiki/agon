//! The waters drawn straight into pixels, as a wooden case: a walnut frame with brass screws
//! and engraved coordinates, a teal sea with a peg hole in every square, grey steel ships,
//! and white and red pegs. What a model that reads images gets from `game_picture`, and the
//! flat boards on the screen.

use sea_battle_core::{Mark, Ship, ShipKind, Square, Waters};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point,
    RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
};

/// The frame around the squares, in square widths, and the whole board.
pub const FRAME: f32 = 0.72;
pub const OUTER: f32 = 10.0 + FRAME * 2.0;

pub const WALNUT: [u8; 3] = [0x5a, 0x37, 0x22];
pub const SEA: [u8; 3] = [0x1f, 0x5a, 0x6c];
pub const SEA_DEEP: [u8; 3] = [0x15, 0x42, 0x52];
pub const GRID: [u8; 3] = [0x3d, 0x84, 0x96];
pub const STEEL: [u8; 3] = [0x9a, 0xa3, 0xab];
pub const STEEL_DARK: [u8; 3] = [0x5f, 0x68, 0x70];
pub const RUST: [u8; 3] = [0x6e, 0x3a, 0x30];
pub const PEG_WHITE: [u8; 3] = [0xf2, 0xee, 0xe4];
pub const PEG_RED: [u8; 3] = [0xd2, 0x3c, 0x30];
pub const BRASS: [u8; 3] = [0xc9, 0x9a, 0x45];
const ENGRAVED: [u8; 3] = [0xee, 0xdd, 0xbf];
const PAGE: [u8; 3] = [0xf6, 0xf7, 0xf9];
const LAST: [u8; 3] = [0xf2, 0xc4, 0x5a];

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

fn rgba(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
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

fn vertical(c0: Color, c1: Color, y0: f32, y1: f32) -> Shader<'static> {
    LinearGradient::new(
        Point::from_xy(0.0, y0),
        Point::from_xy(0.0, y1),
        vec![GradientStop::new(0.0, c0), GradientStop::new(1.0, c1)],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(c0))
}

fn rounded(r: Rect, radius: f32) -> Path {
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
}

fn circle(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r.max(0.1))
}

/// Letters and digits five dots wide and seven high, for the coordinates.
fn glyph(c: char) -> [&'static str; 7] {
    match c {
        'a' => ["     ", "     ", " ### ", "    #", " ####", "#   #", " ####"],
        'b' => ["#    ", "#    ", "#### ", "#   #", "#   #", "#   #", "#### "],
        'c' => ["     ", "     ", " ####", "#    ", "#    ", "#    ", " ####"],
        'd' => ["    #", "    #", " ####", "#   #", "#   #", "#   #", " ####"],
        'e' => ["     ", "     ", " ### ", "#   #", "#####", "#    ", " ####"],
        'f' => ["  ## ", " #   ", "#### ", " #   ", " #   ", " #   ", " #   "],
        'g' => ["     ", " ####", "#   #", "#   #", " ####", "    #", " ### "],
        'h' => ["#    ", "#    ", "#### ", "#   #", "#   #", "#   #", "#   #"],
        'i' => ["  #  ", "     ", " ##  ", "  #  ", "  #  ", "  #  ", " ### "],
        'j' => ["   # ", "     ", "  ## ", "   # ", "   # ", "#  # ", " ##  "],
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

/// Writes a short text centred at a point, each dot `dot` pixels wide, engraved: a dark line
/// under a light one.
fn engrave(pixmap: &mut Pixmap, text: &str, at: (f32, f32), dot: f32) {
    let width = text.chars().count() as f32 * 6.0 * dot - dot;
    for (shift, colour) in [(dot * 0.6, [0x2a, 0x18, 0x0e]), (0.0, ENGRAVED)] {
        let paint = solid(rgb(colour));
        for (i, c) in text.chars().enumerate() {
            let x0 = at.0 - width / 2.0 + i as f32 * 6.0 * dot;
            let y0 = at.1 - 3.5 * dot + shift;
            for (row, line) in glyph(c).iter().enumerate() {
                for (col, mark) in line.chars().enumerate() {
                    if mark == '#'
                        && let Some(rect) = Rect::from_xywh(x0 + col as f32 * dot, y0 + row as f32 * dot, dot, dot)
                    {
                        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
                    }
                }
            }
        }
    }
}

/// A brass screw head with its slot.
fn screw(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, turn: f32) {
    if let Some(head) = circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = RadialGradient::new(
            Point::from_xy(cx - r * 0.35, cy - r * 0.4),
            0.0,
            Point::from_xy(cx, cy),
            r * 1.2,
            vec![
                GradientStop::new(0.0, rgb(shade(BRASS, 1.35))),
                GradientStop::new(1.0, rgb(shade(BRASS, 0.7))),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(rgb(BRASS)));
        pixmap.fill_path(&head, &paint, FillRule::Winding, Transform::identity(), None);
        let edge = Stroke {
            width: (r * 0.14).max(0.8),
            ..Default::default()
        };
        pixmap.stroke_path(&head, &solid(rgb(shade(BRASS, 0.45))), &edge, Transform::identity(), None);
    }
    let (s, c) = turn.sin_cos();
    let mut pb = PathBuilder::new();
    pb.move_to(cx - c * r * 0.7, cy - s * r * 0.7);
    pb.line_to(cx + c * r * 0.7, cy + s * r * 0.7);
    if let Some(slot) = pb.finish() {
        let stroke = Stroke {
            width: (r * 0.26).max(0.8),
            line_cap: LineCap::Round,
            ..Default::default()
        };
        pixmap.stroke_path(&slot, &solid(rgb(shade(BRASS, 0.4))), &stroke, Transform::identity(), None);
    }
}

/// The empty case: frame, sea, grid, peg holes and coordinates, `unit` pixels a square, its
/// top-left corner at (x, y).
fn case(pixmap: &mut Pixmap, x: f32, y: f32, unit: f32, coords: bool) {
    let outer = Rect::from_xywh(x, y, OUTER * unit, OUTER * unit).expect("a case");
    let radius = unit * 0.42;
    // Its shadow on the table.
    for (grow, alpha) in [(0.16, 0.10), (0.08, 0.14)] {
        if let Some(r) = Rect::from_xywh(x - grow * unit * 0.2, y + grow * unit, OUTER * unit + grow * unit * 0.4, OUTER * unit) {
            pixmap.fill_path(&rounded(r, radius), &solid(Color::from_rgba(0.0, 0.0, 0.0, alpha).unwrap_or(Color::BLACK)), FillRule::Winding, Transform::identity(), None);
        }
    }
    // The walnut frame, its grain, and a lighter bevel along its top and a darker one below.
    let frame = rounded(outer, radius);
    let mut wood = Paint::default();
    wood.anti_alias = true;
    wood.shader = vertical(rgb(shade(WALNUT, 1.15)), rgb(shade(WALNUT, 0.86)), y, y + OUTER * unit);
    pixmap.fill_path(&frame, &wood, FillRule::Winding, Transform::identity(), None);
    let mut grain = PathBuilder::new();
    let rows = (OUTER * unit / 3.2) as usize;
    for i in 0..rows {
        let gy = y + 2.0 + i as f32 * 3.2;
        let phase = (i as f32 * 1.7).sin() * 3.0;
        grain.move_to(x + radius * 0.4, gy);
        let mut gx = x + radius * 0.4;
        while gx < x + OUTER * unit - radius * 0.4 {
            gx += unit * 0.5;
            grain.line_to(gx, gy + ((gx * 0.013 + phase).sin() * 0.9) + ((gx * 0.05 + i as f32).sin() * 0.35));
        }
    }
    if let Some(grain) = grain.finish() {
        let stroke = Stroke {
            width: 0.7,
            ..Default::default()
        };
        let mut paint = solid(rgba([0x2a, 0x16, 0x0c], 0.16));
        paint.anti_alias = true;
        let mut clip = tiny_skia::Mask::new(pixmap.width(), pixmap.height()).expect("a mask");
        clip.fill_path(&frame, FillRule::Winding, true, Transform::identity());
        pixmap.stroke_path(&grain, &paint, &stroke, Transform::identity(), Some(&clip));
    }
    let bevel = Stroke {
        width: (unit * 0.05).max(1.0),
        ..Default::default()
    };
    if let Some(inner) = Rect::from_xywh(x + unit * 0.03, y + unit * 0.03, OUTER * unit - unit * 0.06, OUTER * unit - unit * 0.06) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = vertical(rgba([0xff, 0xe8, 0xc8], 0.28), rgba([0x10, 0x06, 0x02], 0.4), y, y + OUTER * unit);
        pixmap.stroke_path(&rounded(inner, radius * 0.92), &paint, &bevel, Transform::identity(), None);
    }

    // The sea, sunk into the frame: a darker lip, then the water with its waves.
    let field = (x + FRAME * unit, y + FRAME * unit);
    let sea = Rect::from_xywh(field.0, field.1, 10.0 * unit, 10.0 * unit).expect("the sea");
    if let Some(lip) = Rect::from_xywh(field.0 - unit * 0.06, field.1 - unit * 0.06, 10.12 * unit, 10.12 * unit) {
        pixmap.fill_path(&rounded(lip, unit * 0.12), &solid(rgb([0x2a, 0x17, 0x0d])), FillRule::Winding, Transform::identity(), None);
    }
    let mut water = Paint::default();
    water.anti_alias = true;
    water.shader = vertical(rgb(shade(SEA, 1.12)), rgb(SEA_DEEP), field.1, field.1 + 10.0 * unit);
    pixmap.fill_path(&rounded(sea, unit * 0.08), &water, FillRule::Winding, Transform::identity(), None);
    let mut waves = PathBuilder::new();
    let mut wy = field.1 + unit * 0.22;
    let mut n = 0;
    while wy < field.1 + 10.0 * unit {
        let mut wx = field.0;
        waves.move_to(wx, wy);
        while wx < field.0 + 10.0 * unit {
            wx += unit * 0.2;
            waves.line_to(wx.min(field.0 + 10.0 * unit), wy + ((wx / unit) * 2.1 + n as f32 * 0.9).sin() * unit * 0.035);
        }
        wy += unit * 0.33;
        n += 1;
    }
    if let Some(waves) = waves.finish() {
        let stroke = Stroke {
            width: (unit * 0.022).max(0.6),
            ..Default::default()
        };
        pixmap.stroke_path(&waves, &solid(rgba([0x9f, 0xe0, 0xe8], 0.07)), &stroke, Transform::identity(), None);
    }
    // The grid, and a hole for a peg in every square.
    let mut lines = PathBuilder::new();
    for i in 0..=10 {
        let o = i as f32 * unit;
        lines.move_to(field.0 + o, field.1);
        lines.line_to(field.0 + o, field.1 + 10.0 * unit);
        lines.move_to(field.0, field.1 + o);
        lines.line_to(field.0 + 10.0 * unit, field.1 + o);
    }
    if let Some(lines) = lines.finish() {
        let stroke = Stroke {
            width: (unit * 0.03).max(0.8),
            ..Default::default()
        };
        pixmap.stroke_path(&lines, &solid(rgba(GRID, 0.85)), &stroke, Transform::identity(), None);
    }
    for sq in Square::all() {
        let (cx, cy) = (field.0 + (f32::from(sq.col) + 0.5) * unit, field.1 + (f32::from(sq.row) + 0.5) * unit);
        if let Some(rim) = circle(cx, cy + unit * 0.012, unit * 0.085) {
            pixmap.fill_path(&rim, &solid(rgba([0x8c, 0xc8, 0xd2], 0.28)), FillRule::Winding, Transform::identity(), None);
        }
        if let Some(hole) = circle(cx, cy, unit * 0.075) {
            pixmap.fill_path(&hole, &solid(rgb([0x0b, 0x2c, 0x36])), FillRule::Winding, Transform::identity(), None);
        }
    }
    // Brass screws in the corners.
    let inset = FRAME * unit * 0.5;
    for (i, (sx, sy)) in [(x + inset, y + inset), (x + OUTER * unit - inset, y + inset), (x + inset, y + OUTER * unit - inset), (x + OUTER * unit - inset, y + OUTER * unit - inset)].into_iter().enumerate() {
        screw(pixmap, sx, sy, unit * 0.14, 0.4 + i as f32 * 0.9);
    }
    if coords {
        let dot = (unit * 0.052).max(1.0);
        for i in 0..10u8 {
            let letter = ((b'a' + i) as char).to_string();
            let number = (i + 1).to_string();
            let along = (f32::from(i) + 0.5) * unit;
            engrave(pixmap, &letter, (field.0 + along, y + FRAME * unit * 0.5), dot);
            engrave(pixmap, &letter, (field.0 + along, y + OUTER * unit - FRAME * unit * 0.5), dot);
            engrave(pixmap, &number, (x + FRAME * unit * 0.5, field.1 + along), dot);
            engrave(pixmap, &number, (x + OUTER * unit - FRAME * unit * 0.5, field.1 + along), dot);
        }
    }
}

/// How a ship is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hull {
    Afloat,
    /// Sunk: dark and rusted.
    Sunk,
}

/// The hull outline of a ship `len` squares long, in squares: along x from its stern, across
/// y about its middle; the bow points to +x.
fn hull_outline(len: f32, beam: f32) -> Path {
    let b = beam / 2.0;
    let mut pb = PathBuilder::new();
    pb.move_to(0.12, -b * 0.82);
    pb.quad_to(0.12, -b, 0.3, -b);
    pb.line_to(len - 0.62, -b);
    pb.quad_to(len - 0.22, -b * 0.75, len - 0.07, 0.0);
    pb.quad_to(len - 0.22, b * 0.75, len - 0.62, b);
    pb.line_to(0.3, b);
    pb.quad_to(0.12, b, 0.12, b * 0.82);
    pb.close();
    pb.finish().expect("a hull")
}

/// A ship drawn on the waters whose first square is at (ox, oy), `unit` pixels a square.
pub fn paint_ship(pixmap: &mut Pixmap, ship: &Ship, ox: f32, oy: f32, unit: f32, hull: Hull, alpha: f32) {
    let (c, r) = (f32::from(ship.at.col), f32::from(ship.at.row));
    let place = if ship.down {
        Transform::from_row(0.0, unit, -unit, 0.0, ox + (c + 0.5) * unit, oy + r * unit)
    } else {
        Transform::from_row(unit, 0.0, 0.0, unit, ox + c * unit, oy + (r + 0.5) * unit)
    };
    let len = f32::from(ship.kind.len());
    let slim = matches!(ship.kind, ShipKind::Submarine);
    let beam = if slim { 0.5 } else if len <= 1.0 { 0.52 } else { 0.66 };
    let outline = hull_outline(len, beam);
    let (light, dark) = match hull {
        Hull::Afloat => (STEEL, STEEL_DARK),
        Hull::Sunk => (shade(RUST, 1.25), shade(RUST, 0.6)),
    };
    // Its shadow on the water.
    let shadow = place.pre_translate(0.05, 0.08);
    pixmap.fill_path(&outline, &solid(rgba([0x05, 0x18, 0x20], 0.45 * alpha)), FillRule::Winding, shadow, None);
    let mut body = Paint::default();
    body.anti_alias = true;
    body.shader = LinearGradient::new(
        Point::from_xy(0.0, -beam / 2.0),
        Point::from_xy(0.0, beam / 2.0),
        vec![
            GradientStop::new(0.0, rgba(shade(light, 1.15), alpha)),
            GradientStop::new(0.45, rgba(light, alpha)),
            GradientStop::new(1.0, rgba(dark, alpha)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(rgba(light, alpha)));
    pixmap.fill_path(&outline, &body, FillRule::Winding, place, None);
    let edge = Stroke {
        width: 0.035,
        ..Default::default()
    };
    pixmap.stroke_path(&outline, &solid(rgba(shade(dark, 0.7), alpha)), &edge, place, None);
    // The deck: a lighter band down the middle.
    let deck_colour = rgba(shade(light, 1.22), alpha * 0.55);
    if let Some(deck) = Rect::from_xywh(0.3, -beam * 0.16, (len - 0.9).max(0.05), beam * 0.32) {
        pixmap.fill_path(&rounded(deck, beam * 0.12), &solid(deck_colour), FillRule::Winding, place, None);
    }
    let block = |pixmap: &mut Pixmap, x: f32, w: f32, h: f32| {
        if let Some(r) = Rect::from_xywh(x, -h / 2.0, w, h) {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.shader = LinearGradient::new(
                Point::from_xy(0.0, -h / 2.0),
                Point::from_xy(0.0, h / 2.0),
                vec![
                    GradientStop::new(0.0, rgba(shade(light, 1.3), alpha)),
                    GradientStop::new(1.0, rgba(shade(dark, 0.95), alpha)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap_or(Shader::SolidColor(rgba(light, alpha)));
            pixmap.fill_path(&rounded(r, h * 0.2), &paint, FillRule::Winding, place, None);
            pixmap.stroke_path(&rounded(r, h * 0.2), &solid(rgba(shade(dark, 0.6), alpha)), &Stroke { width: 0.025, ..Default::default() }, place, None);
        }
    };
    let turret = |pixmap: &mut Pixmap, x: f32, facing: f32| {
        let mut barrel = PathBuilder::new();
        barrel.move_to(x, 0.0);
        barrel.line_to(x + facing * 0.3, 0.0);
        if let Some(barrel) = barrel.finish() {
            let stroke = Stroke {
                width: 0.06,
                line_cap: LineCap::Round,
                ..Default::default()
            };
            pixmap.stroke_path(&barrel, &solid(rgba(shade(dark, 0.8), alpha)), &stroke, place, None);
        }
        if let Some(t) = circle(x, 0.0, beam * 0.2) {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.shader = RadialGradient::new(
                Point::from_xy(x - 0.04, -0.05),
                0.0,
                Point::from_xy(x, 0.0),
                beam * 0.24,
                vec![
                    GradientStop::new(0.0, rgba(shade(light, 1.35), alpha)),
                    GradientStop::new(1.0, rgba(shade(dark, 0.9), alpha)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap_or(Shader::SolidColor(rgba(light, alpha)));
            pixmap.fill_path(&t, &paint, FillRule::Winding, place, None);
        }
    };
    match ship.kind {
        ShipKind::Carrier => {
            // A flight deck with its centre line, and the island to one side.
            if let Some(deck) = Rect::from_xywh(0.25, -beam * 0.38, len - 0.75, beam * 0.76) {
                pixmap.fill_path(&rounded(deck, 0.06), &solid(rgba(shade(dark, 0.85), alpha)), FillRule::Winding, place, None);
            }
            let mut dashes = PathBuilder::new();
            let mut dx = 0.45;
            while dx < len - 0.7 {
                dashes.move_to(dx, 0.0);
                dashes.line_to(dx + 0.18, 0.0);
                dx += 0.34;
            }
            if let Some(dashes) = dashes.finish() {
                pixmap.stroke_path(&dashes, &solid(rgba([0xf1, 0xe9, 0xd2], alpha * 0.85)), &Stroke { width: 0.035, ..Default::default() }, place, None);
            }
            if let Some(island) = Rect::from_xywh(len * 0.55, -beam * 0.5, 0.55, beam * 0.24) {
                pixmap.fill_path(&rounded(island, 0.05), &solid(rgba(shade(light, 1.2), alpha)), FillRule::Winding, place, None);
            }
        }
        ShipKind::Submarine => {
            block(pixmap, len * 0.42, 0.55, beam * 0.5);
            let mut line = PathBuilder::new();
            line.move_to(0.4, 0.0);
            line.line_to(len * 0.42 - 0.05, 0.0);
            line.move_to(len * 0.42 + 0.6, 0.0);
            line.line_to(len - 0.45, 0.0);
            if let Some(line) = line.finish() {
                pixmap.stroke_path(&line, &solid(rgba(shade(dark, 0.8), alpha * 0.7)), &Stroke { width: 0.03, ..Default::default() }, place, None);
            }
        }
        ShipKind::Battleship | ShipKind::Four => {
            turret(pixmap, 0.62, -1.0);
            block(pixmap, len * 0.38, 1.05, beam * 0.5);
            turret(pixmap, len - 1.32, 1.0);
            turret(pixmap, len - 0.86, 1.0);
        }
        ShipKind::Cruiser | ShipKind::Three => {
            turret(pixmap, 0.6, -1.0);
            block(pixmap, len * 0.36, 0.8, beam * 0.48);
            turret(pixmap, len - 0.9, 1.0);
        }
        ShipKind::Destroyer | ShipKind::Two => {
            block(pixmap, 0.42, 0.62, beam * 0.46);
            turret(pixmap, len - 0.75, 1.0);
        }
        ShipKind::One => {
            block(pixmap, 0.28, 0.36, beam * 0.5);
        }
    }
}

/// A peg seen from above: its shadow, its round top with light on it, `scale` of its size
/// (it drops in larger), `alpha` of its strength.
pub fn paint_peg(pixmap: &mut Pixmap, cx: f32, cy: f32, unit: f32, red: bool, scale: f32, alpha: f32) {
    let r = unit * 0.19 * scale;
    let colour = if red { PEG_RED } else { PEG_WHITE };
    let lift = (scale - 1.0).max(0.0);
    if let Some(shadow) = circle(cx + unit * (0.04 + lift * 0.2), cy + unit * (0.06 + lift * 0.3), r * 0.95) {
        pixmap.fill_path(&shadow, &solid(rgba([0x02, 0x10, 0x16], 0.45 * alpha / (1.0 + lift * 2.0))), FillRule::Winding, Transform::identity(), None);
    }
    if let Some(top) = circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = RadialGradient::new(
            Point::from_xy(cx - r * 0.35, cy - r * 0.4),
            0.0,
            Point::from_xy(cx, cy),
            r * 1.15,
            vec![
                GradientStop::new(0.0, rgba(shade(colour, 1.22), alpha)),
                GradientStop::new(0.55, rgba(colour, alpha)),
                GradientStop::new(1.0, rgba(shade(colour, 0.62), alpha)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(rgba(colour, alpha)));
        pixmap.fill_path(&top, &paint, FillRule::Winding, Transform::identity(), None);
        let rim = Stroke {
            width: (unit * 0.022).max(0.7),
            ..Default::default()
        };
        pixmap.stroke_path(&top, &solid(rgba(shade(colour, 0.5), alpha)), &rim, Transform::identity(), None);
    }
    if let Some(glint) = circle(cx - r * 0.38, cy - r * 0.42, r * 0.22) {
        pixmap.fill_path(&glint, &solid(rgba([0xff, 0xff, 0xff], 0.55 * alpha)), FillRule::Winding, Transform::identity(), None);
    }
}

/// What one board shows.
#[derive(Clone, Debug, Default)]
pub struct Board {
    /// The owner's own view: every ship shown. Otherwise only the sunk ones.
    pub owner: bool,
    /// The last shot on these waters, ringed.
    pub last: Option<Square>,
    /// Squares whose peg is not drawn (it is falling in).
    pub hidden: Vec<Square>,
    /// Ships not drawn (they are appearing or sinking): by index.
    pub hidden_ships: Vec<usize>,
    /// The game is over: the ships not found are shown too, faintly.
    pub reveal: bool,
}

/// Draws one board of waters, `width` pixels wide, its coordinates engraved on the frame.
pub fn draw(waters: &Waters, board: &Board, width: u32) -> Pixmap {
    let mut pixmap = Pixmap::new(width.max(16), width.max(16)).expect("a board has a size");
    let unit = width as f32 / OUTER;
    paint_board(&mut pixmap, waters, board, 0.0, 0.0, unit);
    pixmap
}

/// One board drawn into a pixmap at (x, y), `unit` pixels a square.
pub fn paint_board(pixmap: &mut Pixmap, waters: &Waters, board: &Board, x: f32, y: f32, unit: f32) {
    case(pixmap, x, y, unit, true);
    let (ox, oy) = (x + FRAME * unit, y + FRAME * unit);
    for (i, ship) in waters.ships.iter().enumerate() {
        if board.hidden_ships.contains(&i) {
            continue;
        }
        let sunk = waters.is_sunk(i);
        if board.owner || sunk {
            paint_ship(pixmap, ship, ox, oy, unit, if sunk { Hull::Sunk } else { Hull::Afloat }, 1.0);
        } else if board.reveal {
            paint_ship(pixmap, ship, ox, oy, unit, Hull::Afloat, 0.55);
        }
    }
    if let Some(last) = board.last
        && let Some(ring) = circle(ox + (f32::from(last.col) + 0.5) * unit, oy + (f32::from(last.row) + 0.5) * unit, unit * 0.36)
    {
        let stroke = Stroke {
            width: (unit * 0.06).max(1.0),
            ..Default::default()
        };
        pixmap.stroke_path(&ring, &solid(rgba(LAST, 0.9)), &stroke, Transform::identity(), None);
    }
    for sq in Square::all() {
        if board.hidden.contains(&sq) {
            continue;
        }
        let mark = waters.mark(sq);
        if mark == Mark::Unknown {
            continue;
        }
        let (cx, cy) = (ox + (f32::from(sq.col) + 0.5) * unit, oy + (f32::from(sq.row) + 0.5) * unit);
        paint_peg(pixmap, cx, cy, unit, mark != Mark::Miss, 1.0, 1.0);
    }
}

/// One ship alone on a clear board the size of `draw`'s, with the pegs on its squares: laid
/// over the board while it sinks or comes into view.
pub fn ship_layer(waters: &Waters, index: usize, hull: Hull, width: u32) -> Pixmap {
    let mut pixmap = Pixmap::new(width.max(16), width.max(16)).expect("a layer has a size");
    let unit = width as f32 / OUTER;
    let (ox, oy) = (FRAME * unit, FRAME * unit);
    let ship = &waters.ships[index];
    paint_ship(&mut pixmap, ship, ox, oy, unit, hull, 1.0);
    for sq in ship.squares() {
        if waters.is_shot(sq) {
            let (cx, cy) = (ox + (f32::from(sq.col) + 0.5) * unit, oy + (f32::from(sq.row) + 0.5) * unit);
            paint_peg(&mut pixmap, cx, cy, unit, true, 1.0, 1.0);
        }
    }
    pixmap
}

/// A peg alone, `size` pixels a side: what the window drops into a square.
pub fn peg_sprite(red: bool, size: u32) -> Pixmap {
    let size = size.max(8);
    let mut pixmap = Pixmap::new(size, size).expect("a peg has a size");
    let unit = size as f32 / 0.6;
    paint_peg(&mut pixmap, size as f32 * 0.47, size as f32 * 0.45, unit, red, 1.0, 1.0);
    pixmap
}

/// A model's picture: their waters on the left, its own fleet on the right, as a PNG about
/// `width` pixels wide (384 to 960).
pub fn png(theirs: &Waters, mine: &Waters, width: u32) -> Vec<u8> {
    let width = width.clamp(384, 960);
    let gap = 0.5;
    let unit = width as f32 / (OUTER * 2.0 + gap + 0.4);
    let height = (OUTER * unit + unit * 0.4).ceil() as u32;
    let Some(mut pixmap) = Pixmap::new(width, height) else {
        return Vec::new();
    };
    pixmap.fill(rgb(PAGE));
    let pad = unit * 0.2;
    paint_board(&mut pixmap, theirs, &Board::default(), pad, pad, unit);
    paint_board(
        &mut pixmap,
        mine,
        &Board {
            owner: true,
            ..Default::default()
        },
        pad + (OUTER + gap) * unit,
        pad,
        unit,
    );
    pixmap.encode_png().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_battle_core::{Fleet, Game, Side};

    fn some_shots() -> Game {
        let mut game = Game::new(Fleet::Classic, 21);
        game.set_ready(Side::One);
        game.set_ready(Side::Two);
        let mut i = 0;
        while game.shots().len() < 46 {
            let side = game.turn();
            let open = game.open_squares(side);
            game.shoot(side, open[(i * 13) % open.len()]).unwrap();
            i += 1;
        }
        game
    }

    #[test]
    fn the_picture_is_small_and_reads_as_png() {
        let game = some_shots();
        let png = png(game.waters(Side::Two), game.waters(Side::One), 640);
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(png.len() < 220_000, "{}", png.len());
    }

    /// `cargo test -p agon-sea-battle picture -- --ignored` writes docs/looks/sea-2d.png and a sheet of ships.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn pictures_to_look_at() {
        let game = some_shots();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        std::fs::write(dir.join("sea-2d.png"), png(game.waters(Side::Two), game.waters(Side::One), 1200)).unwrap();
        let ten = Game::new(Fleet::Ten, 5);
        let mine = draw(ten.waters(Side::One), &Board { owner: true, ..Default::default() }, 700);
        mine.save_png(dir.join("sea-2d-ten.png")).unwrap();
    }
}
