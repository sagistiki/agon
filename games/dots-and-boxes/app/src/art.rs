//! The pegboard's pieces as sprites for the screen, drawn with the picture's own painting:
//! the slab with its pegs, a stick of each colour each way, a tile of each colour.

use tiny_skia::Pixmap;

use crate::layout::MARGIN;
use crate::picture::{paint_peg, paint_slab, paint_stick, paint_tile};

/// Room round a stick for its shadow, in steps.
pub const STICK_PAD: f32 = 0.06;

/// The slab of `n` by `n` boxes, `step` pixels between dots; its pegs are drawn apart, over
/// the sticks' ends.
pub fn slab(n: u8, step: f32) -> Pixmap {
    let size = ((f32::from(n) + 2.0 * MARGIN) * step).ceil() as u32;
    let mut pixmap = Pixmap::new(size.max(8), size.max(8)).expect("a slab");
    paint_slab(&mut pixmap, 0.0, 0.0, size as f32, size as f32);
    pixmap
}

/// Room round a peg sprite for its shadow, in steps.
pub const PEG_BOX: f32 = 0.32;

/// One brass peg, centred in its sprite, `step` pixels between dots.
pub fn peg(step: f32) -> Pixmap {
    let size = (PEG_BOX * step).ceil() as u32;
    let mut pixmap = Pixmap::new(size.max(4), size.max(4)).expect("a peg");
    let c = size as f32 / 2.0;
    paint_peg(&mut pixmap, c, c, step * 0.09);
    pixmap
}

/// A stick, `step` pixels between its pegs, with room for its shadow.
pub fn stick(blue: bool, across: bool, step: f32) -> Pixmap {
    let (len, thick, pad) = (step * 0.84, step * 0.12, step * STICK_PAD);
    let (w, h) = if across { (len, thick) } else { (thick, len) };
    let mut pixmap = Pixmap::new((w + 2.0 * pad).ceil() as u32 + 1, (h + 2.0 * pad).ceil() as u32 + 1).expect("a stick");
    paint_stick(&mut pixmap, (pad, pad, w, h), blue, 1.0);
    pixmap
}

/// A tile filling a box of `step` pixels.
pub fn tile(blue: bool, step: f32) -> Pixmap {
    let size = step.ceil() as u32;
    let mut pixmap = Pixmap::new(size.max(4), size.max(4)).expect("a tile");
    paint_tile(&mut pixmap, 0.0, 0.0, step, blue, 1.0);
    pixmap
}
