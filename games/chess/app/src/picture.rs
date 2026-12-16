//! A small picture of the board for a model that reads images: drawn straight into pixels
//! (no window needed), always from White's side, with the files and ranks written around it.

use chess_core::Square;
use tiny_skia::{Color as Ink, Paint, Pixmap, PixmapPaint, Rect, Transform};

use crate::pieces;
use crate::session::State;

// Maple and walnut, as on the board in the window.
const LIGHT: [u8; 3] = [0xe0, 0xc2, 0x94];
const DARK: [u8; 3] = [0x78, 0x4d, 0x30];
const PAGE: [u8; 3] = [0xf6, 0xf7, 0xf9];
const WORDS: [u8; 3] = [0x3a, 0x45, 0x55];
const LAST: [u8; 4] = [0xff, 0xd9, 0x7d, 0x8c];
const CHECK: [u8; 4] = [0xee, 0x60, 0x55, 0x8c];

/// The letters a to h and the digits 1 to 8, five dots wide and seven high.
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

fn fill(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, colour: Ink) {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.anti_alias = false;
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn rgb(c: [u8; 3]) -> Ink {
    Ink::from_rgba8(c[0], c[1], c[2], 255)
}

fn rgba(c: [u8; 4]) -> Ink {
    Ink::from_rgba8(c[0], c[1], c[2], c[3])
}

/// Writes one character centred at a point, each dot `dot` pixels wide.
fn write(pixmap: &mut Pixmap, c: char, centre: (f32, f32), dot: f32) {
    let rows = glyph(c);
    let (x0, y0) = (centre.0 - 2.5 * dot, centre.1 - 3.5 * dot);
    for (row, line) in rows.iter().enumerate() {
        for (col, mark) in line.chars().enumerate() {
            if mark == '#' {
                fill(
                    pixmap,
                    x0 + col as f32 * dot,
                    y0 + row as f32 * dot,
                    dot,
                    dot,
                    rgb(WORDS),
                );
            }
        }
    }
}

/// The board as a PNG about `size` pixels square (256 to 768).
pub fn png(state: &State, size: u32) -> Vec<u8> {
    let size = size.clamp(256, 768);
    // A margin at the left and under the board for the ranks and files.
    let margin = (size / 16).max(14);
    let side = (size - margin) / 8;
    let board = side * 8;
    let (width, height) = (margin + board, board + margin);
    let mut pixmap = Pixmap::new(width, height).expect("a picture has a size");
    pixmap.fill(rgb(PAGE));
    let position = state.game.position();
    let at = |sq: Square| {
        (
            (margin + u32::from(sq.file()) * side) as f32,
            (u32::from(7 - sq.rank()) * side) as f32,
        )
    };
    let side_f = side as f32;
    for sq in Square::all() {
        let (x, y) = at(sq);
        fill(
            &mut pixmap,
            x,
            y,
            side_f,
            side_f,
            rgb(if sq.is_light() { LIGHT } else { DARK }),
        );
    }
    if let Some(last) = state.game.last_move() {
        for sq in [last.mv.from, last.mv.to] {
            let (x, y) = at(sq);
            fill(&mut pixmap, x, y, side_f, side_f, rgba(LAST));
        }
    }
    let turn = position.turn;
    if position.in_check(turn)
        && let Some(king) = position.king_square(turn)
    {
        let (x, y) = at(king);
        fill(&mut pixmap, x, y, side_f, side_f, rgba(CHECK));
    }
    for (sq, piece) in position.pieces() {
        let (x, y) = at(sq);
        let drawn = pieces::render(piece, side);
        pixmap.draw_pixmap(
            x as i32,
            y as i32,
            drawn.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    let dot = (margin as f32 / 10.0).max(1.0).floor();
    for i in 0..8u8 {
        let file = (b'a' + i) as char;
        let rank = (b'1' + i) as char;
        write(
            &mut pixmap,
            file,
            (
                (margin + u32::from(i) * side) as f32 + side_f / 2.0,
                board as f32 + margin as f32 / 2.0,
            ),
            dot,
        );
        write(
            &mut pixmap,
            rank,
            (
                margin as f32 / 2.0,
                (u32::from(7 - i) * side) as f32 + side_f / 2.0,
            ),
            dot,
        );
    }
    pixmap.encode_png().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    #[test]
    fn the_picture_is_small_and_reads_as_png() {
        let session = Session::new();
        let png = png(&session.lock(), 448);
        assert_eq!(&png[1..4], b"PNG");
        // Light enough to send every move: well under 100 KB.
        assert!(png.len() < 100_000, "{} bytes", png.len());
        let back = Pixmap::decode_png(&png).unwrap();
        assert!(back.width() >= 400 && back.width() <= 448);
        // a1 is a dark square, under its white rook; h8's corner is dark too... a8 is light.
        let margin = back.width() - (back.width() - 448 / 16) / 8 * 8;
        let a8 = back.pixel(margin + 2, 2).unwrap();
        assert_eq!((a8.red(), a8.green(), a8.blue()), (LIGHT[0], LIGHT[1], LIGHT[2]));
    }

    /// `cargo test -p mcp-chess picture_to_look_at -- --ignored` writes target/check/picture.png.
    #[test]
    #[ignore = "writes a picture to look at"]
    fn picture_to_look_at() {
        let session = Session::new();
        {
            let mut state = session.lock();
            state.new_game(crate::session::Opponent::Person, chess_core::Color::White, chess_core::Game::new());
            for mv in ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Bxc6", "dxc6", "O-O", "Bg4", "h3", "Bxf3", "Qxf3", "Qd7", "d3", "O-O-O", "Qg4"] {
                let m = chess_core::parse_move(state.game.position(), mv).unwrap();
                state.board_move(m.from, m.to, m.promotion).unwrap();
            }
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
        std::fs::create_dir_all(&dir).unwrap();
        let png = png(&session.lock(), 448);
        println!("picture: {} bytes", png.len());
        std::fs::write(dir.join("picture.png"), png).unwrap();
    }
}
