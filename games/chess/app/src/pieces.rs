//! The chess pieces: drawn here as vector shapes on a 100 by 100 grid and rasterised with
//! tiny-skia at whatever size the board asks for. No font glyphs, no image files.
//!
//! Each piece is a few closed shapes (its silhouette, drawn outline first and fill over it,
//! so shapes that overlap join into one body) and a few fine lines over them.

use chess_core::{Color, Piece, PieceKind};
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, Shader, SpreadMode, Stroke, Transform,
};

/// The colours a set of pieces is painted in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// The body, from its top to its foot.
    pub top: [u8; 3],
    pub bottom: [u8; 3],
    /// The line around the body.
    pub outline: [u8; 3],
    /// The fine lines on the body.
    pub detail: [u8; 3],
}

/// Ivory with an ink line.
pub const IVORY: Material = Material {
    top: [0xff, 0xfc, 0xf4],
    bottom: [0xe7, 0xdf, 0xcf],
    outline: [0x2a, 0x2c, 0x36],
    detail: [0x2a, 0x2c, 0x36],
};

/// Ink with a pale line.
pub const INK: Material = Material {
    top: [0x4d, 0x51, 0x60],
    bottom: [0x23, 0x25, 0x2e],
    outline: [0x12, 0x13, 0x18],
    detail: [0xc9, 0xcf, 0xdc],
};

/// Ink for small pictures on a dark ground: the same body with a pale line around it.
pub const INK_ON_DARK: Material = Material {
    top: [0x4d, 0x51, 0x60],
    bottom: [0x23, 0x25, 0x2e],
    outline: [0xa9, 0xb1, 0xc2],
    detail: [0xc9, 0xcf, 0xdc],
};

pub fn material(color: Color) -> Material {
    match color {
        Color::White => IVORY,
        Color::Black => INK,
    }
}

/// A piece, as other crates name it.
pub type PieceOf = Piece;

/// A white pawn: the plainest piece, for marks and pictures.
pub fn white_pawn() -> Piece {
    Piece::new(Color::White, PieceKind::Pawn)
}

/// A piece's drawing: closed shapes for the body, open lines over it.
struct Art {
    body: Vec<Path>,
    lines: Vec<Path>,
    /// Small filled marks in the detail colour (an eye).
    dots: Vec<Path>,
}

/// Reads a path written like an SVG `d` with absolute M, L, C, Q and Z.
fn path(d: &str) -> Path {
    let mut pb = PathBuilder::new();
    let mut tokens = d.split_whitespace().peekable();
    let mut command = 'M';
    let next = |tokens: &mut std::iter::Peekable<std::str::SplitWhitespace>| -> f32 {
        tokens
            .next()
            .and_then(|t| t.trim_end_matches(',').parse().ok())
            .expect("a number in a piece's path")
    };
    while let Some(token) = tokens.peek() {
        if token.len() == 1 && token.chars().all(|c| c.is_ascii_alphabetic()) {
            command = token.chars().next().unwrap();
            tokens.next();
            if command == 'Z' {
                pb.close();
            }
            continue;
        }
        match command {
            'M' => {
                let (x, y) = (next(&mut tokens), next(&mut tokens));
                pb.move_to(x, y);
                command = 'L';
            }
            'L' => {
                let (x, y) = (next(&mut tokens), next(&mut tokens));
                pb.line_to(x, y);
            }
            'Q' => {
                let (x1, y1) = (next(&mut tokens), next(&mut tokens));
                let (x, y) = (next(&mut tokens), next(&mut tokens));
                pb.quad_to(x1, y1, x, y);
            }
            'C' => {
                let (x1, y1) = (next(&mut tokens), next(&mut tokens));
                let (x2, y2) = (next(&mut tokens), next(&mut tokens));
                let (x, y) = (next(&mut tokens), next(&mut tokens));
                pb.cubic_to(x1, y1, x2, y2, x, y);
            }
            other => panic!("unknown path command {other}"),
        }
    }
    pb.finish().expect("a piece's path is not empty")
}

fn circle(cx: f32, cy: f32, r: f32) -> Path {
    PathBuilder::from_circle(cx, cy, r).expect("a circle")
}

/// A rectangle with round corners.
fn slab(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.quad_to(x1, y0, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.quad_to(x1, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.quad_to(x0, y1, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.quad_to(x0, y0, x0 + r, y0);
    pb.close();
    pb.finish().expect("a slab")
}

/// The foot every piece stands on.
fn foot(half: f32) -> Path {
    slab(50.0 - half, 79.0, 50.0 + half, 90.0, 4.5)
}

fn art(kind: PieceKind) -> Art {
    match kind {
        PieceKind::Pawn => Art {
            body: vec![
                circle(50.0, 33.0, 12.5),
                // The collar under the head.
                slab(38.5, 44.0, 61.5, 50.5, 3.2),
                // The skirt.
                path("M 43.5 48 C 43 60 33 66 31.5 80 L 68.5 80 C 67 66 57 60 56.5 48 Z"),
                foot(24.0),
            ],
            lines: vec![],
            dots: vec![],
        },
        PieceKind::Rook => Art {
            body: vec![
                // The battlements: three merlons over a band.
                path(
                    "M 28 17 L 38.5 17 L 38.5 23.5 L 45 23.5 L 45 17 L 55 17 L 55 23.5 L 61.5 23.5 \
                     L 61.5 17 L 72 17 L 72 33 Q 72 36 69 36 L 31 36 Q 28 36 28 33 Z",
                ),
                // The tower, a little wider at its foot.
                path("M 34.5 34 L 65.5 34 L 68 72 L 32 72 Z"),
                slab(27.5, 69.0, 72.5, 80.5, 3.5),
                foot(27.0),
            ],
            lines: vec![path("M 36 42.5 L 64 42.5")],
            dots: vec![],
        },
        PieceKind::Knight => Art {
            body: vec![
                // The horse's head and neck, facing left: from the back of the foot up the
                // mane, over the ear, down the face to the muzzle, back under the jaw and
                // down the chest.
                path(
                    "M 72.5 80 C 76 58 71 33 53.5 21.5 L 50.5 10.5 L 42.5 20.5 \
                     C 33.5 25 25.5 37 19.5 48 C 16 54.5 19.5 61.5 26.5 61 \
                     C 31.5 60.6 34 57 38.5 54.5 C 41 53.2 44.5 52.2 47 52.6 \
                     C 45.5 62 35.5 67 31 80 Z",
                ),
                foot(27.0),
            ],
            lines: vec![
                // The mane, down the back of the neck.
                path("M 55 27.5 C 63.5 36 67 48 66.5 62"),
                // The nostril and the line of the mouth.
                path("M 21.5 55 Q 24.5 56.5 27 54.5"),
            ],
            dots: vec![circle(36.0, 34.5, 2.6)],
        },
        PieceKind::Bishop => Art {
            body: vec![
                circle(50.0, 12.5, 4.6),
                // The mitre: an almond.
                path("M 50 15.5 C 63.5 26 66.5 42 58.5 55 L 41.5 55 C 33.5 42 36.5 26 50 15.5 Z"),
                slab(37.5, 53.0, 62.5, 60.0, 3.4),
                path("M 44 58 C 43.5 66 33.5 70 31 80 L 69 80 C 66.5 70 56.5 66 56 58 Z"),
                foot(26.0),
            ],
            // The cut in the mitre.
            lines: vec![path("M 55 26.5 L 47.5 40")],
            dots: vec![],
        },
        PieceKind::Queen => Art {
            body: vec![
                circle(21.0, 29.0, 4.6),
                circle(35.0, 21.5, 4.6),
                circle(50.0, 18.5, 4.6),
                circle(65.0, 21.5, 4.6),
                circle(79.0, 29.0, 4.6),
                // The crown: five points, down to a narrow waist.
                path(
                    "M 21 30 L 31.5 50 L 35 23 L 43 48.5 L 50 20 L 57 48.5 L 65 23 L 68.5 50 L 79 30 \
                     C 76.5 46 71.5 60 69.5 80 L 30.5 80 C 28.5 60 23.5 46 21 30 Z",
                ),
                foot(27.0),
            ],
            lines: vec![path("M 30.5 66 Q 50 60 69.5 66")],
            dots: vec![],
        },
        PieceKind::King => Art {
            body: vec![
                // The cross.
                slab(46.6, 7.0, 53.4, 30.0, 2.2),
                slab(40.0, 12.6, 60.0, 19.4, 2.2),
                // The crown: two full lobes, drawn in to the waist.
                path(
                    "M 50 37 C 44 25.5 25 28.5 25 44.5 C 25 58 31.5 66 32 80 L 68 80 \
                     C 68.5 66 75 58 75 44.5 C 75 28.5 56 25.5 50 37 Z",
                ),
                foot(27.0),
            ],
            lines: vec![
                path("M 50 38 L 50 61"),
                path("M 31.5 67.5 Q 50 61.5 68.5 67.5"),
            ],
            dots: vec![],
        },
    }
}

fn rgb(c: [u8; 3]) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c[0], c[1], c[2], 255)
}

/// Draws a piece into a square of `size` pixels, on a clear ground.
pub fn render(piece: Piece, size: u32) -> Pixmap {
    render_in(piece.kind, material(piece.color), size)
}

/// Draws a piece's shape in any material.
pub fn render_in(kind: PieceKind, material: Material, size: u32) -> Pixmap {
    let size = size.max(8);
    let mut pixmap = Pixmap::new(size, size).expect("a piece has a size");
    let scale = size as f32 / 100.0;
    // A little room above: the pieces stand on the lower part of their square.
    let transform = Transform::from_scale(scale, scale).post_translate(0.0, 1.5 * scale);
    let art = art(kind);

    let mut outline = Paint::default();
    outline.set_color(rgb(material.outline));
    outline.anti_alias = true;
    let ring = Stroke {
        width: 6.4,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    for shape in &art.body {
        pixmap.stroke_path(shape, &outline, &ring, transform, None);
    }

    let mut fill = Paint::default();
    fill.anti_alias = true;
    fill.shader = LinearGradient::new(
        Point::from_xy(38.0, 8.0),
        Point::from_xy(62.0, 92.0),
        vec![
            GradientStop::new(0.0, rgb(material.top)),
            GradientStop::new(1.0, rgb(material.bottom)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(rgb(material.top)));
    for shape in &art.body {
        pixmap.fill_path(shape, &fill, FillRule::Winding, transform, None);
    }

    let mut detail = Paint::default();
    detail.set_color(rgb(material.detail));
    detail.anti_alias = true;
    let fine = Stroke {
        width: 3.0,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    for line in &art.lines {
        pixmap.stroke_path(line, &detail, &fine, transform, None);
    }
    for dot in &art.dots {
        pixmap.fill_path(dot, &detail, FillRule::Winding, transform, None);
    }
    pixmap
}

/// Every piece of both colours on a checked ground, for looking at the set as a whole.
pub fn contact_sheet(cell: u32, light: [u8; 3], dark: [u8; 3]) -> Pixmap {
    let mut sheet = Pixmap::new(cell * 6, cell * 2).expect("a sheet");
    for (row, color) in [Color::Black, Color::White].into_iter().enumerate() {
        for (col, kind) in [
            PieceKind::King,
            PieceKind::Queen,
            PieceKind::Rook,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Pawn,
        ]
        .into_iter()
        .enumerate()
        {
            let ground = if (row + col) % 2 == 0 { light } else { dark };
            let mut paint = Paint::default();
            paint.set_color(rgb(ground));
            let rect = tiny_skia::Rect::from_xywh(
                (col as u32 * cell) as f32,
                (row as u32 * cell) as f32,
                cell as f32,
                cell as f32,
            )
            .expect("a cell");
            sheet.fill_rect(rect, &paint, Transform::identity(), None);
            let piece = render(Piece::new(color, kind), cell);
            sheet.draw_pixmap(
                (col as u32 * cell) as i32,
                (row as u32 * cell) as i32,
                piece.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_draws_inside_its_square() {
        for color in [Color::White, Color::Black] {
            for kind in PieceKind::ALL {
                let pixmap = render(Piece::new(color, kind), 96);
                let alpha = |x: u32, y: u32| pixmap.pixel(x, y).unwrap().alpha();
                // Something is drawn, the corners are clear, and nothing touches the edge.
                assert!(alpha(48, 80) > 250, "{kind:?} has a foot");
                for (x, y) in [(0, 0), (95, 0), (0, 95), (95, 95)] {
                    assert_eq!(alpha(x, y), 0, "{kind:?} corner");
                }
                for i in 0..96 {
                    assert_eq!(alpha(i, 0), 0, "{kind:?} top edge");
                    assert_eq!(alpha(i, 95), 0, "{kind:?} bottom edge");
                    assert_eq!(alpha(0, i), 0, "{kind:?} left edge");
                    assert_eq!(alpha(95, i), 0, "{kind:?} right edge");
                }
            }
        }
    }

    /// `cargo test -p mcp-chess contact_sheet -- --ignored` writes target/pieces.png.
    #[test]
    #[ignore = "writes a picture to look at"]
    fn contact_sheet_to_look_at() {
        let sheet = contact_sheet(240, [0xe4, 0xea, 0xf0], [0x7f, 0x9c, 0xb4]);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target");
        sheet.save_png(dir.join("pieces.png")).unwrap();
    }
}
