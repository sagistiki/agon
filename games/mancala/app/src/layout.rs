//! Where things lie on the board, in board units: the board picture is 15 wide and 5.6 deep.
//! The viewer's row is at the bottom with their store on the right; the other row on top,
//! its pits numbered from its own left (the viewer's right), its store on the left.

use mancala_core::{PITS, Side, Spot};

pub const WIDTH: f32 = 15.0;
pub const HEIGHT: f32 = 5.6;
/// A stone's radius.
pub const STONE: f32 = 0.13;
/// A pit's half sizes.
pub const PIT_RX: f32 = 0.658;
pub const PIT_RY: f32 = 0.605;
const PIT_LEFT: f32 = 2.8;
const PIT_RIGHT: f32 = 12.2;
const ROW_TOP: f32 = 1.792;
const ROW_BOTTOM: f32 = 3.808;
/// The stores: their middles and half sizes.
pub const STORE_HX: f32 = 0.75;
pub const STORE_HY: f32 = 1.8;
const STORE_LEFT: f32 = 1.55;
const STORE_RIGHT: f32 = 13.45;
const STORE_Y: f32 = 2.8;

/// The middle of a spot, seen by `viewer`.
pub fn centre(spot: Spot, viewer: Side) -> (f32, f32) {
    let pw = (PIT_RIGHT - PIT_LEFT) / PITS as f32;
    match spot {
        Spot::Pit(side, i) if side == viewer => (PIT_LEFT + pw * (i as f32 + 0.5), ROW_BOTTOM),
        Spot::Pit(_, i) => (PIT_RIGHT - pw * (i as f32 + 0.5), ROW_TOP),
        Spot::Store(side) if side == viewer => (STORE_RIGHT, STORE_Y),
        Spot::Store(_) => (STORE_LEFT, STORE_Y),
    }
}

/// Where the `i`th of `n` stones lies in a spot: spread on a sunflower, a little shaken by the
/// stone's own number so no two pits look alike.
pub fn slot(spot: Spot, viewer: Side, i: usize, n: usize, id: usize) -> (f32, f32) {
    let (cx, cy) = centre(spot, viewer);
    let (rx, ry) = match spot {
        Spot::Pit(..) => (PIT_RX - STONE * 1.35, PIT_RY - STONE * 1.35),
        Spot::Store(_) => (STORE_HX - STONE * 1.4, STORE_HY - STONE * 1.6),
    };
    let fill = n.max(7) as f32;
    let r = ((i as f32 + 0.5) / fill).sqrt();
    let a = i as f32 * 2.399_963 + id as f32 * 0.37;
    let shake = |s: u32| {
        let mut x = (id as u32).wrapping_mul(2_654_435_761) ^ s;
        x ^= x >> 15;
        x = x.wrapping_mul(0x2c1b_3c6d);
        (x >> 8) as f32 / (1u32 << 24) as f32 - 0.5
    };
    (cx + (r * a.cos() * rx + shake(1) * 0.05).clamp(-rx, rx), cy + (r * a.sin() * ry + shake(2) * 0.05).clamp(-ry, ry))
}

/// The spot under a point, if any.
pub fn spot_at(x: f32, y: f32, viewer: Side) -> Option<Spot> {
    for side in [Side::First, Side::Second] {
        for i in 0..PITS as u8 {
            let spot = Spot::Pit(side, i);
            let (cx, cy) = centre(spot, viewer);
            if ((x - cx) / PIT_RX).powi(2) + ((y - cy) / PIT_RY).powi(2) <= 1.0 {
                return Some(spot);
            }
        }
        let spot = Spot::Store(side);
        let (cx, cy) = centre(spot, viewer);
        if (x - cx).abs() <= STORE_HX && (y - cy).abs() <= STORE_HY {
            return Some(spot);
        }
    }
    None
}

/// Where a spot's count is written: above the top row, below the bottom row, under the stores.
pub fn count_at(spot: Spot, viewer: Side) -> (f32, f32) {
    let (cx, cy) = centre(spot, viewer);
    match spot {
        Spot::Pit(side, _) if side == viewer => (cx, cy + PIT_RY + 0.32),
        Spot::Pit(..) => (cx, cy - PIT_RY - 0.32),
        Spot::Store(_) => (cx, cy + STORE_HY + 0.32),
    }
}
