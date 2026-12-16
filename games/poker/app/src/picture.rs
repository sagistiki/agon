//! The table drawn into pixels: what a model that reads images gets from `game_picture`. The
//! felt in its rail, the model's two cards at the bottom face up, the person's at the top face
//! down (face up after a showdown), the board, the chips of the pot, of the bets and of the
//! stacks with their amounts, and the dealer button.

use poker_core::Card;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform};

use crate::layout::{self, CARD_H, CARD_W, CHIP, HEIGHT, WIDTH};
use crate::session::State;

/// Five dots wide, seven high: the digits and the D of the button.
fn glyph(c: char) -> [&'static str; 7] {
    match c {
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
        'D' => ["#### ", "#   #", "#   #", "#   #", "#   #", "#   #", "#### "],
        _ => ["     "; 7],
    }
}

fn write(pixmap: &mut Pixmap, text: &str, cx: f32, cy: f32, dot: f32, colour: Color) {
    let width = text.chars().count() as f32 * 6.0 * dot - dot;
    let mut paint = Paint::default();
    paint.set_color(colour);
    for (i, c) in text.chars().enumerate() {
        let x0 = cx - width / 2.0 + i as f32 * 6.0 * dot;
        for (row, line) in glyph(c).iter().enumerate() {
            for (col, mark) in line.chars().enumerate() {
                if mark == '#'
                    && let Some(r) = Rect::from_xywh(x0 + col as f32 * dot, cy - 3.5 * dot + row as f32 * dot, dot, dot)
                {
                    pixmap.fill_rect(r, &paint, Transform::identity(), None);
                }
            }
        }
    }
}

/// An amount on a dark pill, its middle at (x, y) in table units.
fn amount(pixmap: &mut Pixmap, value: u32, x: f32, y: f32, unit: f32) {
    let text = value.to_string();
    let dot = (unit * 0.045).max(1.0);
    let w = text.len() as f32 * 6.0 * dot + dot * 4.0;
    let (cx, cy) = (x * unit, y * unit);
    let h = dot * 11.0;
    if let Some(r) = Rect::from_xywh(cx - w / 2.0, cy - h / 2.0, w, h) {
        let path = PathBuilder::from_rect(r);
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(10, 20, 14, 190));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    write(pixmap, &text, cx, cy, dot, Color::from_rgba8(250, 246, 230, 255));
}

/// A picture drawn scaled into place, its middle at (cx, cy), `w` by `h` pixels, turned by
/// `lean` radians clockwise.
fn put(pixmap: &mut Pixmap, picture: &Pixmap, cx: f32, cy: f32, w: f32, h: f32, lean: f32) {
    let sx = w / picture.width() as f32;
    let sy = h / picture.height() as f32;
    let t = Transform::from_scale(sx, sy).post_translate(-w / 2.0, -h / 2.0).post_rotate(lean.to_degrees()).post_translate(cx, cy);
    pixmap.draw_pixmap(0, 0, picture.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t, None);
}

fn card(pixmap: &mut Pixmap, c: Option<Card>, at: (f32, f32), unit: f32, scale: f32, lean: f32) {
    let picture = match c {
        Some(c) => game_cards::face(&c.to_string()).unwrap_or(game_cards::back()),
        None => game_cards::back(),
    };
    let (cw, ch) = (CARD_W * scale, CARD_H * scale);
    // A shadow under it.
    if let Some(r) = Rect::from_xywh(-cw / 2.0 * unit, -ch / 2.0 * unit, cw * unit, ch * unit) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(0, 0, 0, 70));
        let place = Transform::from_rotate(lean.to_degrees()).post_translate((at.0 + 0.04) * unit, (at.1 + 0.07) * unit);
        pixmap.fill_rect(r, &paint, place, None);
    }
    put(pixmap, picture, at.0 * unit, at.1 * unit, cw * unit, ch * unit, lean);
    // A face is small in the picture: its rank and suit large in its corner, to be read.
    if let Some(tag) = c.and_then(|c| game_cards::tag(&c.to_string())) {
        let w = cw * 0.5;
        let h = w * tag.height() as f32 / tag.width() as f32;
        let (dx, dy) = (-cw / 2.0 + 0.05 * scale.max(0.6) + w / 2.0, -ch / 2.0 + 0.06 * scale.max(0.6) + h / 2.0);
        let (sin, cos) = lean.sin_cos();
        let (x, y) = (at.0 + dx * cos - dy * sin, at.1 + dx * sin + dy * cos);
        put(pixmap, tag, x * unit, y * unit, w * unit, h * unit, lean);
    }
}

/// Chips for an amount, in piles side by side, their middle at `at`.
pub fn chips(pixmap: &mut Pixmap, value: u32, at: (f32, f32), unit: f32) {
    if value == 0 {
        return;
    }
    let piles: Vec<(u32, u32)> = game_cards::chips_for(value)
        .into_iter()
        .flat_map(|(v, n)| {
            let full = n / 10;
            let rest = n % 10;
            std::iter::repeat_n((v, 10), full as usize).chain((rest > 0).then_some((v, rest)))
        })
        .take(6)
        .collect();
    let n = piles.len() as f32;
    for (i, (v, count)) in piles.iter().enumerate() {
        let x = at.0 + (i as f32 - (n - 1.0) / 2.0) * CHIP * 0.95;
        let Some(face) = game_cards::chip(*v) else { continue };
        for k in 0..*count {
            let y = at.1 - k as f32 * CHIP * 0.09;
            put(pixmap, face, x * unit, y * unit, CHIP * unit, CHIP * unit, 0.0);
        }
    }
}

/// The dealer button.
fn dealer(pixmap: &mut Pixmap, at: (f32, f32), unit: f32) {
    let r = unit * 0.24;
    if let Some(path) = PathBuilder::from_circle(at.0 * unit, at.1 * unit, r) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(250, 248, 240, 255));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        let mut edge = Paint::default();
        edge.set_color(Color::from_rgba8(60, 60, 60, 255));
        edge.anti_alias = true;
        pixmap.stroke_path(&path, &edge, &Stroke { width: unit * 0.025, ..Default::default() }, Transform::identity(), None);
    }
    write(pixmap, "D", at.0 * unit, at.1 * unit, unit * 0.04, Color::from_rgba8(30, 30, 34, 255));
}

/// The table as the first model sees it, as a PNG about `width` pixels wide (384 to 1024).
pub fn png(state: &State, width: u32) -> Vec<u8> {
    png_from(state, state.model_side(), width)
}

/// The table as the seat `me` sees it: its own two cards at the bottom face up, the others' by
/// the rim face down until a showdown shows them, each seat's stack under its cards and its bet
/// toward the middle, the board with the pot under it, and the dealer button.
pub fn png_from(state: &State, me: usize, width: u32) -> Vec<u8> {
    let width = width.clamp(384, 1024);
    let unit = width as f32 / WIDTH;
    let Some(mut pixmap) = Pixmap::new(width, (HEIGHT * unit).round() as u32) else {
        return Vec::new();
    };
    put(&mut pixmap, game_cards::table(), WIDTH * unit / 2.0, HEIGHT * unit / 2.0, WIDTH * unit, HEIGHT * unit, 0.0);
    let game = &state.game;
    let hand = game.hand();
    let n = state.players();
    let showdown = hand.ended.as_ref().is_some_and(|e| !e.by_fold);
    for seat in 0..n {
        let in_hand = hand.dealt[seat] && !hand.folded[seat];
        let up = seat == me || (showdown && in_hand);
        if in_hand {
            for i in 0..2 {
                let (at, lean, scale) = layout::hole(seat, me, n, i, up && seat != me);
                card(&mut pixmap, up.then_some(hand.holes[seat][i]), at, unit, scale, lean);
            }
        }
        let bet = hand.bets[seat];
        if bet > 0 {
            let at = layout::bet(seat, me, n);
            chips(&mut pixmap, bet, at, unit);
            let (x, y) = layout::under(at);
            amount(&mut pixmap, bet, x, y, unit);
        }
        if game.out.contains(&seat) {
            continue;
        }
        let (x, y) = layout::tag(seat, me, n).unwrap_or(layout::OWN_STACK);
        amount(&mut pixmap, game.stacks[seat], x, y, unit);
    }
    for (i, c) in hand.board.iter().enumerate() {
        card(&mut pixmap, Some(*c), layout::board(i), unit, layout::BOARD, 0.0);
    }
    for i in hand.board.len()..5 {
        // The empty places of the board, faintly.
        let (x, y) = layout::board(i);
        let (cw, ch) = (CARD_W * layout::BOARD, CARD_H * layout::BOARD);
        if let Some(r) = Rect::from_xywh((x - cw / 2.0) * unit, (y - ch / 2.0) * unit, cw * unit, ch * unit) {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(255, 255, 255, 22));
            pixmap.fill_rect(r, &paint, Transform::identity(), None);
        }
    }
    if hand.pot > 0 {
        amount(&mut pixmap, hand.pot, layout::POT.0, layout::POT.1, unit);
    }
    dealer(&mut pixmap, layout::button(hand.button, me, n), unit);
    pixmap.encode_png().unwrap_or_default()
}

/// The picture on the home screen's tile, 1200 by 500: a royal flush fanned on the felt.
pub fn tile() -> Pixmap {
    let (w, h) = (1200u32, 500u32);
    let mut pixmap = Pixmap::new(w, h).expect("a tile");
    // The felt: the middle of the table, filling the picture.
    let table = game_cards::table();
    let scale = 1.25;
    let t = Transform::from_row(scale, 0.0, 0.0, scale, w as f32 / 2.0 - table.width() as f32 * scale / 2.0, h as f32 / 2.0 - table.height() as f32 * scale / 2.0);
    pixmap.draw_pixmap(0, 0, table.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t, None);
    let cards = ["Th", "Jh", "Qh", "Kh", "Ah"];
    let ch = 330.0;
    let cw = ch * game_cards::ASPECT;
    for (i, name) in cards.iter().enumerate() {
        let k = i as f32 - 2.0;
        let angle = k * 7.0;
        let (cx, cy) = (w as f32 / 2.0 + k * 150.0, h as f32 / 2.0 + 10.0 + k * k * 9.0);
        let Some(face) = game_cards::face(name) else { continue };
        let place = |dx: f32, dy: f32| {
            Transform::from_translate(-cw / 2.0, -ch / 2.0)
                .post_rotate(angle)
                .post_translate(cx + dx, cy + dy)
        };
        // A soft shadow: a few dark plates, each a little larger and fainter.
        for (grow, alpha) in [(0.0, 50u8), (6.0, 26), (12.0, 14)] {
            if let Some(r) = Rect::from_xywh(-grow, -grow, cw + grow * 2.0, ch + grow * 2.0) {
                let mut paint = Paint::default();
                paint.set_color(Color::from_rgba8(0, 0, 0, alpha));
                paint.anti_alias = true;
                let path = PathBuilder::from_rect(r);
                pixmap.fill_path(&path, &paint, FillRule::Winding, place(8.0, 14.0), None);
            }
        }
        let sx = cw / face.width() as f32;
        let t = Transform::from_scale(sx, sx).post_concat(place(0.0, 0.0));
        pixmap.draw_pixmap(0, 0, face.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t, None);
    }
    pixmap
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use poker_core::Action;

    #[test]
    fn the_picture_is_a_png() {
        let session = Session::new();
        {
            let mut state = session.lock();
            state.new_match(0, 2, poker_core::Settings::default(), 21);
            state.person_acts(Action::To(60));
            state.model_acts("call", None).unwrap();
        }
        let png = png(&session.lock(), 768);
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        std::fs::write(dir.join("poker-picture.png"), &png).unwrap();
        tile().save_png(dir.join("poker-tile.png")).unwrap();
    }
}
