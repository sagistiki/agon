//! The picture as a CRT shows it: every letter drawn in its colour in the terminal's face
//! (Hack, egui's own monospace), then a glow of light around it the way phosphor blooms, wider
//! and stronger for the colours written in upper case, and a slight red and blue fringe. Drawn
//! once per picture on the CPU, so the window and `game_picture` show the same thing. The
//! scanlines, the vignette, the flicker and the rolling band are laid over it by the screen.

use novel_core::{Art, Colour, Ink};
use skrifa::prelude::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider, OutlineGlyph};
use skrifa::outline::{DrawSettings, OutlinePen};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

/// The terminal's face.
pub fn face() -> &'static [u8] {
    epaint_default_fonts::HACK_REGULAR
}

/// Whether the face has a letter (every letter the art allows should be there).
pub fn has_letter(c: char) -> bool {
    FontRef::new(face()).ok().and_then(|f| f.charmap().map(c)).is_some()
}

/// A colour as the phosphor gives it: the sixteen, each a little brighter when it glows.
pub fn rgb(ink: Ink) -> [u8; 3] {
    let [r, g, b] = match ink.colour {
        Colour::White => [226, 232, 255],
        Colour::Grey => [148, 156, 176],
        Colour::DarkGrey => [86, 92, 112],
        Colour::Red => [255, 82, 96],
        Colour::Orange => [255, 148, 60],
        Colour::Yellow => [255, 224, 90],
        Colour::Amber => [255, 182, 72],
        Colour::Green => [70, 222, 120],
        Colour::Lime => [168, 240, 88],
        Colour::Cyan => [84, 226, 255],
        Colour::Blue => [84, 140, 255],
        Colour::Navy => [70, 88, 196],
        Colour::Violet => [172, 122, 255],
        Colour::Pink => [255, 112, 192],
        Colour::Brown => [196, 134, 86],
        Colour::Skin => [255, 202, 164],
    };
    if ink.bright {
        let up = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * 0.3) as u8;
        [up(r), up(g), up(b)]
    } else {
        [r, g, b]
    }
}

/// The size of the drawn picture's parts, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub cell: (f32, f32),
    /// Room around the letters for the glow.
    pub pad: (f32, f32),
}

/// The face's size in pixels the picture is drawn at.
pub const FONT_PX: f32 = 26.0;

pub fn grid(font_px: f32) -> Grid {
    let cell = (font_px * 0.602, (font_px * 1.18).round());
    Grid { cell, pad: (cell.0 * 2.0, cell.1 * 1.0) }
}

/// The picture for `art` (`cols` by `rows` cells, at least the art's own size, centred), the
/// untagged letters in `world_ink`. Premultiplied, on a clear ground: light only.
pub fn render(art: &Art, world_ink: Colour, cols: usize, rows: usize, font_px: f32) -> Pixmap {
    let g = grid(font_px);
    let cols = cols.max(art.width()).max(1);
    let rows = rows.max(art.height()).max(1);
    let w = (cols as f32 * g.cell.0 + 2.0 * g.pad.0).ceil() as u32;
    let h = (rows as f32 * g.cell.1 + 2.0 * g.pad.1).ceil() as u32;
    let mut sharp = Pixmap::new(w, h).expect("a picture has room");
    let mut emit = Pixmap::new(w, h).expect("a picture has room");
    let Ok(font) = FontRef::new(face()) else {
        return sharp;
    };
    let size = Size::new(font_px);
    let metrics = font.metrics(size, LocationRef::default());
    let outlines = font.outline_glyphs();
    let charmap = font.charmap();
    // The art sits in the middle of the grid.
    let left = g.pad.0 + ((cols - art.width()) / 2) as f32 * g.cell.0;
    let top = g.pad.1 + ((rows - art.height()) / 2) as f32 * g.cell.1;
    let baseline = (g.cell.1 + metrics.ascent + metrics.descent) / 2.0;
    for (r, row) in art.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if cell.ch == ' ' {
                continue;
            }
            let ink = cell.ink.unwrap_or(Ink { colour: world_ink, bright: false });
            let Some(glyph) = charmap.map(cell.ch).and_then(|id| outlines.get(id)) else {
                continue;
            };
            let x = left + c as f32 * g.cell.0;
            let y = top + r as f32 * g.cell.1 + baseline;
            let [red, green, blue] = rgb(ink);
            let mut paint = Paint { anti_alias: true, ..Paint::default() };
            let base = if ink.bright { 1.0 } else { 0.86 };
            paint.set_color_rgba8(red, green, blue, (255.0 * base) as u8);
            draw_glyph(&mut sharp, &glyph, size, x, y, &paint);
            if ink.bright {
                paint.set_color_rgba8(red, green, blue, 255);
                draw_glyph(&mut emit, &glyph, size, x, y, &paint);
            }
        }
    }
    bloom(&sharp, &emit, font_px)
}

struct Pen(PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(cx0, cy0, x, y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.cubic_to(cx0, cy0, cx1, cy1, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn draw_glyph(target: &mut Pixmap, glyph: &OutlineGlyph<'_>, size: Size, x: f32, baseline: f32, paint: &Paint<'_>) {
    let mut pen = Pen(PathBuilder::new());
    if glyph.draw(DrawSettings::unhinted(size, LocationRef::default()), &mut pen).is_err() {
        return;
    }
    let Some(path) = pen.0.finish() else {
        return;
    };
    // The face's y runs up; the picture's down.
    let at = Transform::from_row(1.0, 0.0, 0.0, -1.0, x, baseline);
    target.fill_path(&path, paint, FillRule::Winding, at, None);
}

/// Light as floats, premultiplied, row by row.
struct Light {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Light {
    fn of(p: &Pixmap) -> Light {
        let px = p.pixels().iter().map(|c| [f32::from(c.red()) / 255.0, f32::from(c.green()) / 255.0, f32::from(c.blue()) / 255.0, f32::from(c.alpha()) / 255.0]).collect();
        Light { w: p.width() as usize, h: p.height() as usize, px }
    }

    /// Half the size each way (the average of four).
    fn half(&self) -> Light {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = vec![[0.0; 4]; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(self.w - 1), (2 * y + dy).min(self.h - 1));
                    let s = self.px[sy * self.w + sx];
                    for k in 0..4 {
                        sum[k] += s[k] * 0.25;
                    }
                }
                px[y * w + x] = sum;
            }
        }
        Light { w, h, px }
    }

    /// Three box blurs of `radius` each way: close to a gaussian.
    fn blur(&mut self, radius: usize) {
        if radius == 0 {
            return;
        }
        for _ in 0..3 {
            self.pass(radius, true);
            self.pass(radius, false);
        }
    }

    fn pass(&mut self, radius: usize, across: bool) {
        let (len, lines) = if across { (self.w, self.h) } else { (self.h, self.w) };
        let at = |line: usize, i: usize, w: usize| if across { line * w + i } else { i * w + line };
        let mut out = vec![[0.0f32; 4]; self.px.len()];
        let norm = 1.0 / (2 * radius + 1) as f32;
        for line in 0..lines {
            let mut sum = [0.0f32; 4];
            let get = |i: isize| -> [f32; 4] {
                if i < 0 || i as usize >= len { [0.0; 4] } else { self.px[at(line, i as usize, self.w)] }
            };
            for i in -(radius as isize)..=(radius as isize) {
                let s = get(i);
                for k in 0..4 {
                    sum[k] += s[k];
                }
            }
            for i in 0..len {
                out[at(line, i, self.w)] = sum.map(|v| v * norm);
                let (add, sub) = (get(i as isize + radius as isize + 1), get(i as isize - radius as isize));
                for k in 0..4 {
                    sum[k] += add[k] - sub[k];
                }
            }
        }
        self.px = out;
    }

    /// The value at a point of the full-size picture, from this smaller one (bilinear).
    fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let x = (x - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (y - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| self.px[y * self.w + x];
        std::array::from_fn(|k| {
            let top = p(x0, y0)[k] * (1.0 - fx) + p(x1, y0)[k] * fx;
            let bottom = p(x0, y1)[k] * (1.0 - fx) + p(x1, y1)[k] * fx;
            top * (1.0 - fy) + bottom * fy
        })
    }
}

/// The letters with their glow: a close halo and a wide one, the glowing colours adding more
/// of both; the red drawn a pixel to the left and the blue a pixel to the right.
fn bloom(sharp: &Pixmap, emit: &Pixmap, font_px: f32) -> Pixmap {
    let base = Light::of(sharp);
    let bright = Light::of(emit);
    // Halos are made at a quarter of the size: soft, and quick.
    let mut near = base.half().half();
    let mut wide = near.half();
    let mut hot = bright.half().half();
    let mut hot_wide = hot.half();
    let unit = font_px / 26.0;
    near.blur((2.0 * unit).round().max(1.0) as usize);
    wide.blur((3.0 * unit).round().max(1.0) as usize);
    hot.blur((2.0 * unit).round().max(1.0) as usize);
    hot_wide.blur((4.0 * unit).round().max(1.0) as usize);
    let (w, h) = (base.w, base.h);
    let mut out = Pixmap::new(w as u32, h as u32).expect("same size");
    let pixels = out.pixels_mut();
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = ((x as f32 + 0.5) / 4.0, (y as f32 + 0.5) / 4.0);
            let glow = |dx: f32| -> [f32; 4] {
                let (fx, fy2) = (fx + dx / 4.0, fy);
                let n = near.sample(fx, fy2);
                let wd = wide.sample(fx / 2.0, fy2 / 2.0);
                let ht = hot.sample(fx, fy2);
                let hw = hot_wide.sample(fx / 2.0, fy2 / 2.0);
                // A halo, not a flood: where the letters stand close together (block shading),
                // their glow would pile up and wash the colour out, so it thins there.
                let room = (1.0 - n[3] * 1.6).clamp(0.12, 1.0);
                let mut g = [0.0; 4];
                for k in 0..4 {
                    g[k] = (n[k] * 0.9 + wd[k] * 0.7) * room + (ht[k] * 1.5 + hw[k] * 1.2) * room.max(0.35);
                }
                g
            };
            let at = |dx: isize| -> [f32; 4] {
                let sx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                base.px[y * w + sx]
            };
            // The fringe: red from the left, blue from the right, green in place.
            let (left, mid, right) = (at(-1), at(0), at(1));
            let (gl, gm, gr) = (glow(-1.5), glow(0.0), glow(1.5));
            let r = left[0] + gl[0];
            let g = mid[1] + gm[1];
            let b = right[2] + gr[2];
            let a = r.max(g).max(b).min(1.0);
            let r = r.min(a);
            let g = g.min(a);
            let b = b.min(a);
            pixels[y * w + x] = tiny_skia::PremultipliedColorU8::from_rgba(
                (r * 255.0) as u8,
                (g * 255.0) as u8,
                (b * 255.0) as u8,
                (a * 255.0) as u8,
            )
            .unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
        }
    }
    out
}

/// The picture on the screen's dark ground, as a PNG-ready image.
pub fn on_ground(light: &Pixmap, ground: [u8; 3]) -> Pixmap {
    let mut out = Pixmap::new(light.width(), light.height()).expect("same size");
    out.fill(tiny_skia::Color::from_rgba8(ground[0], ground[1], ground[2], 255));
    out.draw_pixmap(0, 0, light.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_face_has_every_letter_the_art_allows() {
        let missing: String = (' '..='\u{2FFF}').filter(|c| novel_core::art::allowed(*c) && !has_letter(*c)).collect();
        assert!(missing.is_empty(), "the face lacks: {missing}");
    }

    #[test]
    fn a_glowing_letter_lights_more_around_it_than_a_plain_one() {
        let plain = render(&Art::coloured("#", "# y", "").unwrap(), Colour::White, 3, 1, 20.0);
        let glowing = render(&Art::coloured("#", "# Y", "").unwrap(), Colour::White, 3, 1, 20.0);
        let halo = |p: &Pixmap| -> u32 {
            let w = p.width() as usize;
            // A column right of the letter: light there is glow, not the letter.
            let x = w / 2 + (grid(20.0).cell.0 * 1.2) as usize;
            (0..p.height() as usize).map(|y| u32::from(p.pixels()[y * w + x].alpha())).sum()
        };
        assert!(halo(&glowing) > halo(&plain) + 10, "{} vs {}", halo(&glowing), halo(&plain));
        assert!(halo(&plain) > 0, "even a plain letter glows a little");
    }
}
