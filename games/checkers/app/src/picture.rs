//! The board drawn straight into pixels: what a model that reads images gets from
//! `game_picture`, and the flat board on the screen. The same maple and walnut as the chess
//! board; ivory and ink pieces; a king wears a gold crown.

use checkers_core::{Board, Piece, Side, Square};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, Rect,
    Shader, SpreadMode, Stroke, Transform,
};

use crate::layout::{FRAME, OUTER, centre};

pub const LIGHT: [u8; 3] = [0xe0, 0xc2, 0x94];
pub const DARK: [u8; 3] = [0x78, 0x4d, 0x30];
pub const FRAME_WOOD: [u8; 3] = [0x4d, 0x30, 0x1f];
pub const IVORY: [u8; 3] = [0xf4, 0xec, 0xdc];
pub const IVORY_EDGE: [u8; 3] = [0xb9, 0xa8, 0x8a];
pub const INK: [u8; 3] = [0x2c, 0x28, 0x2a];
pub const INK_EDGE: [u8; 3] = [0x0f, 0x0d, 0x0e];
pub const GOLD: [u8; 3] = [0xe2, 0xb0, 0x4a];
const LAST: [u8; 3] = [0xd9, 0xa8, 0x48];
const PAGE: [u8; 3] = [0xf6, 0xf7, 0xf9];
const WORDS: [u8; 3] = [0xec, 0xdc, 0xc0];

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

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t) as u8)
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
        '1' => ["  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        '2' => [" ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####"],
        '3' => ["#### ", "    #", "    #", " ### ", "    #", "    #", "#### "],
        '4' => ["   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # "],
        '5' => ["#####", "#    ", "#### ", "    #", "    #", "#   #", " ### "],
        '6' => [" ### ", "#    ", "#    ", "#### ", "#   #", "#   #", " ### "],
        '7' => ["#####", "    #", "   # ", "  #  ", "  #  ", " #   ", " #   "],
        '8' => [" ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### "],
        _ => ["     "; 7],
    }
}

fn write(pixmap: &mut Pixmap, c: char, at: (f32, f32), dot: f32, colour: [u8; 3]) {
    let mut paint = Paint::default();
    paint.set_color(rgb(colour));
    let (x0, y0) = (at.0 - 2.5 * dot, at.1 - 3.5 * dot);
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

fn rounded(r: Rect, radius: f32) -> tiny_skia::Path {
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

/// A crown, `size` pixels wide, its middle at (cx, cy).
fn crown(pixmap: &mut Pixmap, cx: f32, cy: f32, size: f32, alpha: f32) {
    let (w, h) = (size, size * 0.72);
    let (x0, y0) = (cx - w / 2.0, cy - h / 2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0 + h);
    pb.line_to(x0, y0 + h * 0.18);
    pb.line_to(x0 + w * 0.27, y0 + h * 0.55);
    pb.line_to(x0 + w * 0.5, y0);
    pb.line_to(x0 + w * 0.73, y0 + h * 0.55);
    pb.line_to(x0 + w, y0 + h * 0.18);
    pb.line_to(x0 + w, y0 + h);
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = solid(GOLD);
        paint.set_color(Color::from_rgba(
            f32::from(GOLD[0]) / 255.0,
            f32::from(GOLD[1]) / 255.0,
            f32::from(GOLD[2]) / 255.0,
            alpha,
        ).unwrap_or(rgb(GOLD)));
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        let mut edge = solid(shade(GOLD, 0.55));
        edge.set_color(Color::from_rgba(0.42, 0.29, 0.08, alpha).unwrap_or(rgb(GOLD)));
        let stroke = Stroke {
            width: (size * 0.07).max(1.0),
            line_join: tiny_skia::LineJoin::Round,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &edge, &stroke, Transform::identity(), None);
    }
}

/// A piece lying on its square, its middle at (cx, cy), the square `unit` pixels wide: a soft
/// shadow, the turned body with its rim and rings, and a crown for a king.
pub fn paint_piece(pixmap: &mut Pixmap, cx: f32, cy: f32, unit: f32, piece: Piece) {
    let radius = unit * 0.4;
    let (body, edge) = match piece.side {
        Side::White => (IVORY, IVORY_EDGE),
        Side::Black => (INK, INK_EDGE),
    };
    if let Some(shadow) = PathBuilder::from_circle(cx + unit * 0.03, cy + unit * 0.05, radius) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(0, 0, 0, 52));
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
                GradientStop::new(0.0, rgb(shade(body, 1.1))),
                GradientStop::new(1.0, rgb(shade(body, 0.84))),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(rgb(body)));
        pixmap.fill_path(&disc, &paint, FillRule::Winding, Transform::identity(), None);
        let stroke = Stroke {
            width: (unit * 0.03).max(1.0),
            ..Default::default()
        };
        pixmap.stroke_path(&disc, &solid(edge), &stroke, Transform::identity(), None);
    }
    let ring = match piece.side {
        Side::White => shade(IVORY, 0.8),
        Side::Black => shade(INK, 1.9),
    };
    for r in [0.7, 0.42] {
        if let Some(circle) = PathBuilder::from_circle(cx, cy, radius * r) {
            let stroke = Stroke {
                width: (unit * 0.025).max(1.0),
                ..Default::default()
            };
            pixmap.stroke_path(&circle, &solid(ring), &stroke, Transform::identity(), None);
        }
    }
    if piece.king {
        crown(pixmap, cx, cy + unit * 0.02, unit * 0.42, 1.0);
    }
}

/// A sprite's side in square widths.
pub const SPRITE: f32 = 1.1;

/// One piece alone on a clear square, `SPRITE` squares a side, the square `unit` pixels
/// wide: what the window carries across the board when a piece moves.
pub fn piece_sprite(piece: Piece, unit: f32) -> Pixmap {
    let size = (unit * SPRITE).ceil().max(4.0) as u32;
    let mut pixmap = Pixmap::new(size, size).expect("a sprite has a size");
    paint_piece(&mut pixmap, size as f32 / 2.0, size as f32 / 2.0, unit, piece);
    pixmap
}

/// What is shown on the board besides the pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// The last move's first and last squares, tinted.
    pub last: Option<(Square, Square)>,
    /// Squares whose piece is drawn elsewhere (it is in the air).
    pub hidden: Vec<Square>,
}

/// Draws the board `width` pixels wide, seen from `below`'s side, with the coordinates on
/// the frame when `coords` is set (for a model's picture).
pub fn draw(board: &Board, below: Side, view: &View, width: u32, coords: bool) -> Pixmap {
    let margin = if coords { 0.0 } else { 0.0 };
    let unit = width as f32 / (OUTER + margin * 2.0);
    let height = width;
    let mut pixmap = Pixmap::new(width, height.max(8)).expect("a picture has a size");
    if coords {
        pixmap.fill(rgb(PAGE));
    }
    let outer = Rect::from_xywh(0.0, 0.0, OUTER * unit, OUTER * unit).expect("a board");
    let mut wood = Paint::default();
    wood.anti_alias = true;
    wood.shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(0.0, OUTER * unit),
        vec![
            GradientStop::new(0.0, rgb(shade(FRAME_WOOD, 1.12))),
            GradientStop::new(1.0, rgb(shade(FRAME_WOOD, 0.9))),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(rgb(FRAME_WOOD)));
    pixmap.fill_path(&rounded(outer, unit * 0.32), &wood, FillRule::Winding, Transform::identity(), None);
    let field = FRAME * unit;
    let at = |x: f32, y: f32| (field + x * unit, field + y * unit);

    // The squares, the last move's two tinted.
    for i in 0..64u8 {
        let sq = Square(i);
        let (x, y) = centre(sq, below);
        let mut colour = if sq.is_dark() { DARK } else { LIGHT };
        if view.last.is_some_and(|(a, b)| a == sq || b == sq) {
            colour = mix(colour, LAST, 0.42);
        }
        let (px, py) = at(x - 0.5, y - 0.5);
        if let Some(rect) = Rect::from_xywh(px, py, unit + 0.5, unit + 0.5) {
            pixmap.fill_rect(rect, &solid(colour), Transform::identity(), None);
        }
    }

    // The coordinates on the frame, as the side below reads them.
    if coords {
        let dot = (unit * 0.045).max(1.0).round();
        for i in 0..8u8 {
            let (file_sq, rank_sq) = (Square::new(i, 0), Square::new(0, i));
            let (fx, _) = centre(file_sq, below);
            let (_, ry) = centre(rank_sq, below);
            let letter = (b'a' + i) as char;
            let digit = (b'1' + i) as char;
            write(&mut pixmap, letter, at(fx, 8.0 + FRAME / 2.0), dot, WORDS);
            write(&mut pixmap, letter, at(fx, -FRAME / 2.0), dot, WORDS);
            write(&mut pixmap, digit, at(-FRAME / 2.0, ry), dot, WORDS);
            write(&mut pixmap, digit, at(8.0 + FRAME / 2.0, ry), dot, WORDS);
        }
    }

    for (sq, piece) in board.pieces() {
        if view.hidden.contains(&sq) {
            continue;
        }
        let (x, y) = centre(sq, below);
        let (px, py) = at(x, y);
        paint_piece(&mut pixmap, px, py, unit, piece);
    }
    pixmap
}

/// The picture as a PNG, about `width` pixels wide (256 to 768).
pub fn png(board: &Board, below: Side, view: &View, width: u32) -> Vec<u8> {
    draw(board, below, view, width.clamp(256, 768), true)
        .encode_png()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use checkers_core::{Game, Rules};

    fn mid_game() -> (Game, View) {
        let mut game = Game::new(Rules::Flying);
        for mv in ["c3-d4", "f6-e5", "d4xf6", "g7xe5", "e3-d4", "e5xc3", "b2xd4"] {
            game.play_text(mv).unwrap();
        }
        let mut board = game.board().clone();
        board.put(Square::new(6, 6), Some(Piece::king(Side::White)));
        board.put(Square::new(1, 1), Some(Piece::king(Side::Black)));
        let game = Game::from_board(board, Side::Black, Rules::Flying);
        (game, View {
            last: Some((Square::new(1, 1), Square::new(3, 3))),
            hidden: Vec::new(),
        })
    }

    #[test]
    fn the_picture_is_small_and_reads_as_png() {
        let (game, view) = mid_game();
        let png = png(game.board(), Side::White, &view, 448);
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(png.len() < 90_000, "{}", png.len());
    }

    /// `cargo test -p agon-checkers picture -- --ignored` writes docs/looks/checkers-2d.png.
    #[test]
    #[ignore = "writes a picture to look at"]
    fn picture_to_look_at() {
        let (game, view) = mid_game();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        draw(game.board(), Side::White, &view, 1000, true)
            .save_png(dir.join("checkers-2d.png"))
            .unwrap();
    }
}
