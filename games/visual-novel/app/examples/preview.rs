//! Checks a move before it is sent, and shows its picture as the screen will.
//!
//!     cargo run -p agon-novel --example preview -- <move.txt> [world]
//!
//! Reads the move as `game_move` would (a character, a chapter or an ending), says what is wrong
//! if it would be refused, prints the art with a column ruler and the width of every row, and
//! draws the CRT picture to `target/check/novel-preview.png` in the world's ink (`station` by
//! default). A storyteller's tool: draw, look, fix, then send.

use novel_core::{Art, Move, World};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: preview <move.txt> [world]");
        std::process::exit(2);
    };
    let world = args.next().and_then(|w| World::from_id(&w)).unwrap_or(World::Station);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            std::process::exit(2);
        }
    };
    let mv = match novel_core::parse(&text) {
        Ok(mv) => mv,
        Err(why) => {
            println!("REFUSED: {why}");
            std::process::exit(1);
        }
    };
    let (kind, art, words) = match &mv {
        Move::Character { character, art, options } => ("character", art, format!("{} · {} options", character.name, options.len())),
        Move::Chapter { title, text, art, options, .. } => ("chapter", art, format!("{title} · {} letters · {} options", text.chars().count(), options.len())),
        Move::Ending { title, text, art, .. } => ("ending", art, format!("{title} · {} letters", text.chars().count())),
    };
    println!("OK: a {kind}: {words}");
    print_ruler(art);
    let png = agon_novel::picture::png(art, world.ink(), 900);
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/novel-preview.png");
    let _ = std::fs::create_dir_all(out.parent().expect("a folder"));
    match std::fs::write(&out, png) {
        Ok(()) => println!("picture: {}", out.display()),
        Err(e) => println!("picture not written: {e}"),
    }
}

/// The art with a ruler over it, each row's width beside it, and which places have a colour.
fn print_ruler(art: &Art) {
    let width = art.width();
    let tens: String = (0..width).map(|i| if i % 10 == 0 { char::from(b'0' + (i / 10 % 10) as u8) } else { ' ' }).collect();
    let ones: String = (0..width).map(|i| char::from(b'0' + (i % 10) as u8)).collect();
    println!("     {tens}\n     {ones}");
    for (n, row) in art.rows.iter().enumerate() {
        let letters: String = row.iter().map(|c| c.ch).collect();
        let inks: String = row.iter().map(|c| c.ink.map_or(if c.ch == ' ' { ' ' } else { '·' }, |i| if i.bright { i.colour.letter().to_ascii_uppercase() } else { i.colour.letter() })).collect();
        println!("{n:>2} {:>2}|{letters}", row.len());
        println!("     {inks}");
    }
    println!("{} columns, {} rows (at most {} by {})", width, art.height(), novel_core::MAX_COLUMNS, novel_core::MAX_ROWS);
}
