//! The board and the stones, drawn by `scripts/mancala_art.py` (look A, carved teak with glass
//! stones) and embedded as PNG, decoded once.

use std::sync::OnceLock;

use tiny_skia::Pixmap;

/// How many colours of stone there are.
pub const COLOURS: usize = 6;
/// The stones' colours, as the art draws them (for the 3D view).
pub const PALETTE: [[u8; 3]; COLOURS] = [[60, 120, 210], [50, 160, 120], [220, 150, 40], [200, 60, 70], [150, 90, 200], [40, 170, 190]];

pub fn board_png() -> &'static [u8] {
    include_bytes!("../assets/board.png")
}

pub fn stone_png(colour: usize) -> &'static [u8] {
    match colour % COLOURS {
        0 => include_bytes!("../assets/stone-0.png"),
        1 => include_bytes!("../assets/stone-1.png"),
        2 => include_bytes!("../assets/stone-2.png"),
        3 => include_bytes!("../assets/stone-3.png"),
        4 => include_bytes!("../assets/stone-4.png"),
        _ => include_bytes!("../assets/stone-5.png"),
    }
}

pub fn board() -> &'static Pixmap {
    static BOARD: OnceLock<Pixmap> = OnceLock::new();
    BOARD.get_or_init(|| Pixmap::decode_png(board_png()).expect("the board decodes"))
}

pub fn stone(colour: usize) -> &'static Pixmap {
    static STONES: OnceLock<Vec<Pixmap>> = OnceLock::new();
    &STONES.get_or_init(|| (0..COLOURS).map(|c| Pixmap::decode_png(stone_png(c)).expect("a stone decodes")).collect())[colour % COLOURS]
}
