//! The table drawn into pixels: what a model that reads images gets from `game_picture`. The
//! felt in its rail; the seat's own hand at the bottom face up, every other hand face down at
//! its own side (across at two players; left, across and right at three or four); the bout in
//! the middle; the talon with the trump across under it; the discard pile. Each face carries
//! its rank and suit large, to be read at this size.

use durak_core::Card;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

use crate::layout::{Felt, HEIGHT, Place, Seat, WIDTH};
use crate::session::{PERSON, State};
use game_cards::set3d::{CARD_H, CARD_W};

/// Five dots wide, seven high: the digits.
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
        _ => ["     "; 7],
    }
}

/// A count on a dark pill, its middle at (x, y) in table units.
fn count(pixmap: &mut Pixmap, value: usize, x: f32, y: f32, unit: f32) {
    let text = value.to_string();
    let dot = (unit * 0.045).max(1.0);
    let w = text.len() as f32 * 6.0 * dot + dot * 4.0;
    let h = dot * 11.0;
    let (cx, cy) = (x * unit, y * unit);
    if let Some(r) = Rect::from_xywh(cx - w / 2.0, cy - h / 2.0, w, h) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(10, 20, 14, 190));
        pixmap.fill_path(&PathBuilder::from_rect(r), &paint, FillRule::Winding, Transform::identity(), None);
    }
    let width = text.len() as f32 * 6.0 * dot - dot;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(250, 246, 230, 255));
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

/// A picture drawn into place: `w` by `h` table units, its middle at the place, turned.
fn put(pixmap: &mut Pixmap, picture: &Pixmap, place: Place, w: f32, h: f32, unit: f32) {
    let t = Transform::from_scale(w * unit / picture.width() as f32, h * unit / picture.height() as f32)
        .post_translate(-w * unit / 2.0, -h * unit / 2.0)
        .post_rotate(place.turn.to_degrees())
        .post_translate(place.x * unit, place.y * unit);
    pixmap.draw_pixmap(0, 0, picture.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t, None);
}

fn card(pixmap: &mut Pixmap, c: Option<Card>, place: Place, unit: f32) {
    // A shadow under it.
    let shadow = Place { x: place.x + 0.04, y: place.y + 0.07, ..place };
    if let Some(r) = Rect::from_xywh(0.0, 0.0, 1.0, 1.0) {
        let _ = r;
    }
    let mut dark = Pixmap::new(4, 4).expect("a dot");
    dark.fill(Color::from_rgba8(0, 0, 0, 70));
    put(pixmap, &dark, shadow, CARD_W * place.size, CARD_H * place.size, unit);
    let picture = match c {
        Some(c) => game_cards::face(&c.to_string()).unwrap_or(game_cards::back()),
        None => game_cards::back(),
    };
    put(pixmap, picture, place, CARD_W * place.size, CARD_H * place.size, unit);
    if let Some(tag) = c.and_then(|c| game_cards::tag(&c.to_string())) {
        // The tag in the card's top-left corner, turned with the card.
        let (cw, ch) = (CARD_W * place.size, CARD_H * place.size);
        let w = cw * 0.5;
        let h = w * tag.height() as f32 / tag.width() as f32;
        let (dx, dy) = (-cw / 2.0 + 0.05 + w / 2.0, -ch / 2.0 + 0.06 + h / 2.0);
        let (s, co) = place.turn.sin_cos();
        let at = Place { x: place.x + dx * co - dy * s, y: place.y + dx * s + dy * co, ..place };
        put(pixmap, tag, at, w, h, unit);
    }
}

/// The table as the first model sees it, as a PNG about `width` pixels wide (384 to 1024).
pub fn png(state: &State, width: u32) -> Vec<u8> {
    png_from(state, state.model_side(), width)
}

/// The words that go with the picture from `me`'s seat.
pub fn caption(state: &State, me: usize) -> String {
    let n = state.players();
    if n == 2 {
        return if me == PERSON {
            "The table seen from your seat (the person's, which you play): your hand at the bottom, face up; your opponent's at the top, face down; the bout in the middle (each beating card laid across the one it beat); the talon on the left with the trump across under it; the discard pile on the right.".to_owned()
        } else {
            "The table seen from your seat: your hand at the bottom, face up; the person's at the top, face down; the bout in the middle (each beating card laid across the one it beat); the talon on the left with the trump across under it; the discard pile on the right.".to_owned()
        };
    }
    let around: Vec<String> = (1..n)
        .map(|k| (me + k) % n)
        .map(|s| {
            let side = match Seat::of(s, me, n) {
                Seat::Left => "on your left",
                Seat::Top => "across",
                _ => "on your right",
            };
            let name = if s == PERSON { "the person".to_owned() } else { state.seat_name(s) };
            format!("{name} {side}")
        })
        .collect();
    format!(
        "The table seen from your seat: your hand at the bottom, face up; the others' face down at their sides ({}); the bout in the middle (each beating card laid across the one it beat); the talon in the top left corner with the trump across under it; the discard pile in the top right.",
        around.join(", ")
    )
}

/// The table as `me` sees it: its own hand at the bottom face up, the others' face down at
/// their sides.
pub fn png_from(state: &State, me: usize, width: u32) -> Vec<u8> {
    let width = width.clamp(384, 1024);
    let unit = width as f32 / WIDTH;
    let Some(mut pixmap) = Pixmap::new(width, (HEIGHT * unit).round() as u32) else {
        return Vec::new();
    };
    let table = game_cards::table();
    put(&mut pixmap, table, Place::at(WIDTH / 2.0, HEIGHT / 2.0, 0.0), WIDTH, HEIGHT, unit);
    let g = &state.game;
    let n = g.players();
    let felt = Felt::of(n);
    // The trump across under the talon, then the talon over it.
    if !g.talon.is_empty() {
        card(&mut pixmap, Some(g.trump), felt.trump(), unit);
        let backs = g.talon.len().saturating_sub(1);
        let top = felt.talon();
        for k in 0..backs.min(4) {
            let d = k as f32 * 0.03;
            card(&mut pixmap, None, Place { x: top.x - d, y: top.y - d, ..top }, unit);
        }
        let (x, y) = felt.talon_count();
        count(&mut pixmap, g.talon.len(), x, y, unit);
    }
    for k in 0..g.discard.len().min(10) {
        card(&mut pixmap, None, felt.discard(k), unit);
    }
    if !g.discard.is_empty() {
        let (x, y) = felt.discard_count();
        count(&mut pixmap, g.discard.len(), x, y, unit);
    }
    for (seat, hand) in g.hands.iter().enumerate() {
        let side = Seat::of(seat, me, n);
        for (i, c) in hand.iter().enumerate() {
            let face = (seat == me).then_some(*c);
            card(&mut pixmap, face, felt.hand(side, i, hand.len()), unit);
        }
    }
    let k = g.table.len();
    for (i, (attack, beaten)) in g.table.iter().enumerate() {
        card(&mut pixmap, Some(*attack), felt.bout(i, k, false), unit);
        if let Some(b) = beaten {
            card(&mut pixmap, Some(*b), felt.bout(i, k, true), unit);
        }
    }
    pixmap.encode_png().unwrap_or_default()
}

/// The picture on the home screen's tile, 1200 by 500: the talon with the trump across
/// under it, and a bout in the middle, each attack beaten.
pub fn tile() -> Pixmap {
    let (w, h) = (1200u32, 500u32);
    let mut pixmap = Pixmap::new(w, h).expect("a tile");
    // The felt: the middle of the table, filling the picture.
    let unit = 100.0;
    put(&mut pixmap, game_cards::table(), Place::at(6.0, 2.5, 0.0), WIDTH * 1.25, HEIGHT * 1.25, unit);
    let big = 1.9 * 1.22 / CARD_W;
    let card = |pixmap: &mut Pixmap, face: Option<&str>, place: Place| {
        let mut dark = Pixmap::new(4, 4).expect("a dot");
        dark.fill(Color::from_rgba8(0, 0, 0, 60));
        put(pixmap, &dark, Place { x: place.x + 0.09, y: place.y + 0.14, ..place }, CARD_W * big, CARD_H * big, unit);
        let picture = face.and_then(game_cards::face).unwrap_or(game_cards::back());
        put(pixmap, picture, place, CARD_W * big, CARD_H * big, unit);
    };
    // The trump across, under the talon.
    card(&mut pixmap, Some("Qh"), Place::at(2.55, 2.55, std::f32::consts::FRAC_PI_2));
    for k in 0..4 {
        let d = k as f32 * 0.05;
        card(&mut pixmap, None, Place::at(1.85 - d, 2.55 - d, 0.0));
    }
    // The bout: a nine beaten by an ace, a nine beaten by a trump.
    card(&mut pixmap, Some("9s"), Place::at(5.6, 2.35, -0.05));
    card(&mut pixmap, Some("As"), Place::at(6.15, 2.75, 0.2));
    card(&mut pixmap, Some("9d"), Place::at(8.6, 2.35, 0.04));
    card(&mut pixmap, Some("7h"), Place::at(9.15, 2.75, 0.26));
    pixmap
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use durak_core::Variant;

    #[test]
    fn the_picture_is_a_png() {
        let session = Session::new();
        {
            let mut state = session.lock();
            state.new_game(2, Variant::ThrowIn, 12);
            // A few moves: whoever attacks leads their first card; the defender beats or takes.
            for _ in 0..3 {
                let Some(side) = state.to_move() else { break };
                let mv = state.game.legal()[0];
                if side == PERSON {
                    state.person_plays(mv);
                } else {
                    state.model_plays(&mv.to_string(), None).unwrap();
                }
            }
        }
        let png = png(&session.lock(), 768);
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        std::fs::write(dir.join("durak-picture.png"), &png).unwrap();
        tile().save_png(dir.join("durak-tile.png")).unwrap();
    }

    #[test]
    fn a_table_of_four_from_each_seat() {
        let session = Session::new();
        session.lock().new_game(4, Variant::Transfer, 6);
        let state = session.lock();
        let pictures: Vec<Vec<u8>> = (0..4).map(|me| png_from(&state, me, 640)).collect();
        assert!(pictures.iter().all(|p| p.starts_with(&[0x89, b'P', b'N', b'G'])));
        assert!(pictures[1] != pictures[2], "each seat sees its own hand");
        assert!(caption(&state, 2).contains("the person across"), "{}", caption(&state, 2));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("durak-picture-four.png"), &pictures[2]);
    }
}
