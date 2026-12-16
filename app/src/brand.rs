//! Agon's mark, drawn in code. Agon is Greek for a contest between two: every option
//! shows two sides, in the ivory and ink of the pieces on the walnut of the board.

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pixmap, PixmapPaint, Point, Shader, SpreadMode, Stroke, Transform,
};

const IVORY: [u8; 3] = [0xf4, 0xec, 0xdc];
const IVORY_LOW: [u8; 3] = [0xdc, 0xcf, 0xb8];
const INK: [u8; 3] = [0x2a, 0x26, 0x28];
const INK_LOW: [u8; 3] = [0x17, 0x14, 0x16];
const MAPLE: [u8; 3] = [0xe0, 0xc2, 0x94];
const WALNUT: [u8; 3] = [0x86, 0x58, 0x38];
const WALNUT_LOW: [u8; 3] = [0x5a, 0x38, 0x22];

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

/// A square with the soft corners of an app icon, `size` wide.
fn squircle(size: f32) -> Path {
    let mut pb = PathBuilder::new();
    let (c, a, n) = (size / 2.0, size / 2.0, 5.0f32);
    for i in 0..=360 {
        let t = (i as f32).to_radians();
        let x = c + a * t.cos().signum() * t.cos().abs().powf(2.0 / n);
        let y = c + a * t.sin().signum() * t.sin().abs().powf(2.0 / n);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish().expect("a squircle")
}

fn fade(top: [u8; 3], bottom: [u8; 3], from: f32, to: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, from),
        Point::from_xy(0.0, to),
        vec![GradientStop::new(0.0, rgb(top)), GradientStop::new(1.0, rgb(bottom))],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(rgb(top)));
    paint
}

fn disc(pixmap: &mut Pixmap, mask: &Mask, cx: f32, cy: f32, r: f32, top: [u8; 3], bottom: [u8; 3]) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        pixmap.fill_path(
            &path,
            &fade(top, bottom, cy - r, cy + r),
            FillRule::Winding,
            Transform::identity(),
            Some(mask),
        );
    }
}

fn line(pixmap: &mut Pixmap, mask: &Mask, path: &Path, width: f32, colour: [u8; 3], low: [u8; 3]) {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        ..Default::default()
    };
    let bounds = path.bounds();
    pixmap.stroke_path(
        path,
        &fade(colour, low, bounds.top() - width / 2.0, bounds.bottom() + width / 2.0),
        &stroke,
        Transform::identity(),
        Some(mask),
    );
}

fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Path {
    let mut pb = PathBuilder::new();
    let steps = 64;
    for i in 0..=steps {
        let t = (from + (to - from) * i as f32 / steps as f32).to_radians();
        let (x, y) = (cx + r * t.cos(), cy + r * t.sin());
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.finish().expect("an arc")
}

/// The options the mark was chosen from, by number. Sagi chose the fourth (2026-12-15).
pub const OPTIONS: usize = 4;

/// Agon's mark: four squares of the board and a white pawn where they meet.
pub fn mark(size: u32) -> Pixmap {
    icon(3, size)
}

/// Draws option `which` (0 to 3) as an icon `size` pixels wide.
pub fn icon(which: usize, size: u32) -> Pixmap {
    // Drawn on a 512 grid and scaled, so every size is the same drawing.
    let mut big = Pixmap::new(512, 512).expect("an icon has a size");
    let tile = squircle(512.0);
    let mut mask = Mask::new(512, 512).expect("a mask");
    mask.fill_path(&tile, FillRule::Winding, true, Transform::identity());
    big.fill_path(
        &tile,
        &fade(WALNUT, WALNUT_LOW, 0.0, 512.0),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    match which {
        // Two stones meeting: the two sides of a game, and where they overlap, the board.
        0 => {
            disc(&mut big, &mask, 316.0, 256.0, 132.0, INK, INK_LOW);
            disc(&mut big, &mask, 196.0, 256.0, 132.0, IVORY, IVORY_LOW);
            // The overlap, cut as a lens in maple.
            let mut lens = Mask::new(512, 512).expect("a mask");
            if let Some(a) = PathBuilder::from_circle(316.0, 256.0, 132.0) {
                lens.fill_path(&a, FillRule::Winding, true, Transform::identity());
            }
            if let Some(b) = PathBuilder::from_circle(196.0, 256.0, 132.0) {
                big.fill_path(
                    &b,
                    &fade(MAPLE, [0xc9, 0xa5, 0x72], 140.0, 372.0),
                    FillRule::Winding,
                    Transform::identity(),
                    Some(&lens),
                );
            }
        }
        // An A of two leaning sides, an ivory one and an ink one, with a piece between them.
        1 => {
            let mut ink = PathBuilder::new();
            ink.move_to(366.0, 392.0);
            ink.line_to(262.0, 124.0);
            line(&mut big, &mask, &ink.finish().expect("a line"), 70.0, INK, INK_LOW);
            let mut ivory = PathBuilder::new();
            ivory.move_to(146.0, 392.0);
            ivory.line_to(250.0, 124.0);
            line(&mut big, &mask, &ivory.finish().expect("a line"), 70.0, IVORY, IVORY_LOW);
            disc(&mut big, &mask, 256.0, 322.0, 36.0, MAPLE, [0xc9, 0xa5, 0x72]);
        }
        // A ring of two arcs chasing each other around a piece.
        2 => {
            line(&mut big, &mask, &arc(256.0, 256.0, 150.0, -168.0, -12.0), 60.0, IVORY, IVORY_LOW);
            line(&mut big, &mask, &arc(256.0, 256.0, 150.0, 12.0, 168.0), 60.0, INK, INK_LOW);
            disc(&mut big, &mask, 256.0, 256.0, 50.0, MAPLE, [0xc9, 0xa5, 0x72]);
        }
        // Four squares of the board, and one piece standing where they meet.
        _ => {
            for (x, y, colour, low) in [
                (0.0, 0.0, MAPLE, [0xd2, 0xb2, 0x82]),
                (256.0, 256.0, [0xd2, 0xb2, 0x82], [0xc3, 0xa0, 0x6e]),
            ] {
                if let Some(rect) = tiny_skia::Rect::from_xywh(x, y, 256.0, 256.0) {
                    big.fill_path(
                        &PathBuilder::from_rect(rect),
                        &fade(colour, low, y, y + 256.0),
                        FillRule::Winding,
                        Transform::identity(),
                        Some(&mask),
                    );
                }
            }
            let pawn = mcp_chess::pieces::render(
                chess_piece(),
                360,
            );
            big.draw_pixmap(76, 70, pawn.as_ref(), &PixmapPaint::default(), Transform::identity(), Some(&mask));
        }
    }
    if size == 512 {
        return big;
    }
    let mut out = Pixmap::new(size, size).expect("an icon has a size");
    let scale = size as f32 / 512.0;
    out.draw_pixmap(
        0,
        0,
        big.as_ref(),
        &PixmapPaint {
            quality: tiny_skia::FilterQuality::Bicubic,
            ..Default::default()
        },
        Transform::from_scale(scale, scale),
        None,
    );
    out
}

fn chess_piece() -> mcp_chess::pieces::PieceOf {
    mcp_chess::pieces::white_pawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p agon icons -- --ignored` writes docs/looks/agon-icons.png.
    #[test]
    #[ignore = "writes a picture to look at"]
    fn icons_to_look_at() {
        let (cell, gap) = (512u32, 64u32);
        let width = OPTIONS as u32 * (cell + gap) + gap;
        let mut sheet = Pixmap::new(width, cell + 96 + 64 + gap * 3).unwrap();
        sheet.fill(Color::from_rgba8(0xee, 0xf0, 0xf3, 255));
        // The right half of the strip of small ones on a dark page.
        let mut dark = Paint::default();
        dark.set_color(Color::from_rgba8(0x12, 0x16, 0x1c, 255));
        for which in 0..OPTIONS {
            let x = gap + which as u32 * (cell + gap);
            sheet.draw_pixmap(x as i32, gap as i32, icon(which, 512).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            let y = gap * 2 + cell;
            sheet.draw_pixmap(x as i32, y as i32, icon(which, 96).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            sheet.draw_pixmap((x + 128) as i32, (y + 16) as i32, icon(which, 64).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            sheet.draw_pixmap((x + 224) as i32, (y + 32) as i32, icon(which, 32).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            if let Some(rect) = tiny_skia::Rect::from_xywh((x + 300) as f32, y as f32 - 8.0, 212.0, 112.0) {
                sheet.fill_rect(rect, &dark, Transform::identity(), None);
            }
            sheet.draw_pixmap((x + 320) as i32, (y + 8) as i32, icon(which, 96).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            sheet.draw_pixmap((x + 436) as i32, (y + 24) as i32, icon(which, 64).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/looks");
        std::fs::create_dir_all(&dir).unwrap();
        sheet.save_png(dir.join("agon-icons.png")).unwrap();
    }

    /// `AGON_ICONSET=<dir> cargo test -p agon brand::tests::iconset -- --ignored` writes the
    /// mark at the sizes macOS wants for an app icon (iconutil turns the folder into .icns).
    #[test]
    #[ignore = "writes the app icon"]
    fn iconset() {
        let Some(dir) = std::env::var_os("AGON_ICONSET") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for size in [16u32, 32, 128, 256, 512] {
            mark(size).save_png(dir.join(format!("icon_{size}x{size}.png"))).unwrap();
            mark(size * 2).save_png(dir.join(format!("icon_{size}x{size}@2x.png"))).unwrap();
        }
    }
}
