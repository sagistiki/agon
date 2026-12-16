//! The pictures outside the screen: the current page for `game_picture`, and the home tile
//! (a lighthouse at night, drawn as a model would write it).

use novel_core::{Art, Colour};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::crt;

/// The CRT's dark ground.
pub const GROUND: [u8; 3] = [7, 9, 16];

/// The tile's scene, written as a model writes its art: the art, and its mask.
pub const LIGHTHOUSE: &str = r#" .       +         .         *        .                +
     *    _/\_          .          .       _.--._         *
 .       /____\ ===-----                 .'::▒:::'.     .
    .    |[**]|======----------         /:::▒::::▒:\   +
        _|____|_===-----                |:▒::::::::|
  +      |    |                         \::::::▒:::/    .
   .     |####|                          '.::::::.'        *
 *       |    |            .               '-..-'      .
         |####|       .         |\             *
   .     |    |           .     | \                      +
        /|____|\                |  \         .
▄▄▓▓▄▄ /________\▄▄     *    ___|___\___                  .
▓▓▒▒▓▓▓▒▒▓▓▓▒▒▓▓▓▒▄~~~~~ ~~~~\_________/~~-=-=-=-=-~ ~~~~~~ ~~
▓▒▒░░▒▒▓▓▒░░▒▒▓▒~~~~~ ~~~~~~ ~~~~~~ ~~~~~~=-=-=-=-=~~~~~ ~~~~~
▒░░~▒░~~~~~ ~~~~~~ ~~~~~~ ~~~~~~ ~~~~~~ ~~-=-=-=-=-~~ ~~~~~~ ~
~ ~~~~~~ ~~~~~~ ~~~~~~ ~~~~~~ ~~~~~~ ~~~~~=-=-=-=-=~~~~~~ ~~~~
~~~~~ ~~~~~~ ~~~~~~ ~~~~~~ ~~~~~~ ~~~~~~ ~-=-=-=-=-~~~ ~~~~~~"#;

pub const LIGHTHOUSE_MASK: &str = r#".w.......k.........w.........W........k................k
.....W....rrrr..........w..........k.......aaaaaa.........W
.w.......rrrrrr.YYYyyyyy.................aaaakaaaaa.....k
....w....wYYYYwYYYYYYyyyyyyyyyy.........aaaakaaaakaa...k
........wwwwwwwwYYYyyyyy................aakaaaaaaaaa
..k......w....w.........................aaaaaaakaaaa....w
...w.....wrrrrw..........................aaaaaaaaaa........W
.W.......w....w............k...............aaaaaa......k
.........wrrrrw.......k.........ww.............W
...k.....w....w...........w.....w.w......................k
........wwwwwwww................w..w.........w
dddddd.wwwwwwwwwwdd.....W....tttwtttwttt..................w
ddkkdddkkdddkkdddkdbbbbb.bbbbtttttttttttbbYYYYYYYYYb.bbbbbb.bb
dkkkkkkddkkkkkdkbbbbb.bbbbbb.bbbbbb.bbbbbbyyyyyyyyybbbbb.bbbbb
kkknkknnnnn.nnnnnn.nnnnnn.nnnnnn.nnnnnn.nnyyyyyyyyynn.nnnnnn.n
n.nnnnnn.nnnnnn.nnnnnn.nnnnnn.nnnnnn.nnnnnaaaaaaaaannnnnn.nnnn
nnnnn.nnnnnn.nnnnnn.nnnnnn.nnnnnn.nnnnnn.naaaaaaaaannn.nnnnnn"#;

/// The picture as `game_picture` gives it: the CRT image on its ground, `size` pixels wide.
pub fn png(art: &Art, ink: Colour, size: u32) -> Vec<u8> {
    let light = crt::render(art, ink, art.width(), art.height(), crt::FONT_PX);
    let full = crt::on_ground(&light, GROUND);
    let w = size.clamp(240, 1024);
    let scale = w as f32 / full.width() as f32;
    let h = ((full.height() as f32 * scale).round() as u32).max(1);
    let mut out = Pixmap::new(w, h).expect("a picture");
    let paint = PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..PixmapPaint::default() };
    out.draw_pixmap(0, 0, full.as_ref(), &paint, Transform::from_scale(scale, scale), None);
    out.encode_png().unwrap_or_default()
}

/// The home tile: the lighthouse glowing on the dark ground, 1200 by 500.
pub fn tile() -> Pixmap {
    let (w, h) = (1200u32, 500u32);
    let mut out = Pixmap::new(w, h).expect("a tile");
    out.fill(tiny_skia::Color::from_rgba8(GROUND[0], GROUND[1], GROUND[2], 255));
    let Ok(art) = Art::coloured(LIGHTHOUSE, "", LIGHTHOUSE_MASK) else {
        return out;
    };
    let light = crt::render(&art, Colour::Blue, art.width(), art.height(), crt::FONT_PX);
    let scale = (w as f32 / light.width() as f32).min(h as f32 / light.height() as f32) * 1.08;
    let (dx, dy) = ((w as f32 - light.width() as f32 * scale) / 2.0, (h as f32 - light.height() as f32 * scale) / 2.0);
    let paint = PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..PixmapPaint::default() };
    out.draw_pixmap(0, 0, light.as_ref(), &paint, Transform::from_row(scale, 0.0, 0.0, scale, dx, dy), None);
    // Scanlines, faint, every third pixel.
    let mut line = tiny_skia::Paint::default();
    line.set_color_rgba8(0, 0, 0, 70);
    let mut y = 0.0;
    while y < h as f32 {
        if let Some(rect) = tiny_skia::Rect::from_xywh(0.0, y, w as f32, 1.0) {
            out.fill_rect(rect, &line, Transform::identity(), None);
        }
        y += 3.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lighthouse_reads_and_the_pictures_draw() {
        let art = Art::coloured(LIGHTHOUSE, "", LIGHTHOUSE_MASK).unwrap_or_else(|e| panic!("{e}"));
        assert!(art.width() <= novel_core::MAX_COLUMNS && art.height() <= novel_core::MAX_ROWS);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
        let _ = std::fs::create_dir_all(&dir);
        let png = png(&art, Colour::Blue, 900);
        assert!(png.len() > 10_000);
        let _ = std::fs::write(dir.join("novel-picture.png"), &png);
        let _ = tile().save_png(dir.join("novel-tile.png"));
    }
}
