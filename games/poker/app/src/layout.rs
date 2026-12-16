//! Where things lie on the table, in table units: the table picture is 16 wide and 10 high.
//! The viewer (the person on the screen, a model in its picture) sits at the bottom with their
//! two cards; the others sit by the rim clockwise from the viewer's left, each with two small
//! cards above a name tag (look A, Sagi's pick 15.12): five places, left, upper left, across,
//! upper right and right, fewer players spread evenly over them. Each bet lies between its seat
//! and the middle; the board lies in the middle with the pot line under it.

pub use game_cards::set3d::{CARD_H, CARD_W, CHIP, HEIGHT, WIDTH};

/// The viewer's own cards against a full card.
pub const OWN: f32 = 0.79;
/// The board's cards against a full card.
pub const BOARD: f32 = 0.614;
/// An opponent's two cards against a full card, face down.
pub const SMALL: f32 = 0.384;
/// An opponent's two cards once a showdown turns them, a little larger to be read.
pub const SHOWN: f32 = 0.46;
/// A name tag's width and height.
pub const TAG_W: f32 = 2.6;
pub const TAG_H: f32 = 0.66;
/// From a tag's middle up to the middle of its two cards.
const CARDS_ABOVE: f32 = 0.97;
/// How far an opponent's two cards stand from their middle, and how they lean (radians).
const FAN: f32 = 0.26;
const LEAN: f32 = 6.0 * std::f32::consts::PI / 180.0;
/// The viewer's two cards: their middles and how they lean.
const OWN_CARDS: [(f32, f32, f32); 2] = [(7.435, 8.9, -4.0), (8.565, 8.94, 4.0)];

/// The person's own tag, left of their cards (Sagi 15.12: every seat has a tag, the person's too).
pub const OWN_TAG: (f32, f32) = (5.55, 9.05);

/// The places by the rim, clockwise from the viewer's left: each tag's middle, its bet and the
/// dealer button's place beside it.
const RIM: [Place; 5] = [
    Place { tag: (1.32, 6.30), bet: (3.66, 5.70), button: (2.98, 6.30) },
    Place { tag: (2.78, 2.10), bet: (4.64, 3.01), button: (4.48, 2.10) },
    Place { tag: (8.0, 1.15), bet: (8.0, 2.45), button: (9.70, 1.15) },
    Place { tag: (13.22, 2.10), bet: (11.36, 3.01), button: (11.52, 2.10) },
    Place { tag: (14.68, 6.30), bet: (12.34, 5.70), button: (13.02, 6.30) },
];

/// Which places the opponents take, by how many there are.
const TAKEN: [&[usize]; 6] = [&[], &[2], &[1, 3], &[0, 2, 4], &[0, 1, 3, 4], &[0, 1, 2, 3, 4]];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    tag: (f32, f32),
    bet: (f32, f32),
    button: (f32, f32),
}

/// The viewer's bet, between their cards and the pot line.
const OWN_BET: (f32, f32) = (8.0, 7.15);
/// The dealer button beside the viewer's cards.
const OWN_BUTTON: (f32, f32) = (9.74, 8.28);

/// Where the pot line lies, under the board.
pub const POT: (f32, f32) = (8.0, 6.1);
/// Where the dealer deals from: the middle of the table.
pub const DECK: (f32, f32) = (8.0, 5.0);

/// The place by the rim of a seat other than the viewer's, at a table of `n`.
fn place(seat: usize, viewer: usize, n: usize) -> Option<Place> {
    let n = n.clamp(2, 6);
    let around = (seat + n - viewer) % n;
    (around > 0).then(|| RIM[TAKEN[n - 1][around - 1]])
}

/// The middle of a seat's name tag; `None` for the viewer, who has none.
pub fn tag(seat: usize, viewer: usize, n: usize) -> Option<(f32, f32)> {
    place(seat, viewer, n).map(|p| p.tag)
}

/// Where a seat's card `i` lies: its middle, how far it is turned (radians, clockwise) and its
/// size against a full card (`up`: an opponent's turned at a showdown).
pub fn hole(seat: usize, viewer: usize, n: usize, i: usize, up: bool) -> ((f32, f32), f32, f32) {
    match place(seat, viewer, n) {
        None => {
            let (x, y, lean) = OWN_CARDS[i.min(1)];
            ((x, y), lean.to_radians(), OWN)
        }
        Some(p) => {
            let side = if i == 0 { -1.0 } else { 1.0 };
            let scale = if up { SHOWN } else { SMALL };
            let fan = FAN * scale / SMALL;
            // Larger cards stand a little higher, clear of the tag.
            let lift = (scale - SMALL) * CARD_H / 2.0;
            ((p.tag.0 + side * fan, p.tag.1 - CARDS_ABOVE - lift), side * LEAN, scale)
        }
    }
}

/// Where a seat's bet for the round lies: between it and the middle.
pub fn bet(seat: usize, viewer: usize, n: usize) -> (f32, f32) {
    place(seat, viewer, n).map_or(OWN_BET, |p| p.bet)
}

/// Where a seat's chips come from and go to: its tag, or the viewer's cards.
pub fn purse(seat: usize, viewer: usize, n: usize) -> (f32, f32) {
    place(seat, viewer, n).map_or((8.0, 8.9), |p| p.tag)
}

/// The dealer button beside the seat that has it.
pub fn button(seat: usize, viewer: usize, n: usize) -> (f32, f32) {
    place(seat, viewer, n).map_or(OWN_BUTTON, |p| p.button)
}

/// How far under a tag's middle the words under it lie ("Folded").
pub const BELOW_TAG: f32 = TAG_H / 2.0 + 0.26;

/// Where the board's cards lie.
pub fn board(i: usize) -> (f32, f32) {
    (8.0 + (i as f32 - 2.0) * 1.217, 5.0)
}

/// Where an amount's label lies, under a pile of chips at `at`.
pub fn under(at: (f32, f32)) -> (f32, f32) {
    (at.0, at.1 + 0.45)
}

/// Where the viewer's stack is written when no panel beside the table shows it: left of their cards.
pub const OWN_STACK: (f32, f32) = (5.9, 8.9);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opponents_spread_evenly_clockwise_from_the_left() {
        // Six: left, upper left, across, upper right, right.
        let tags: Vec<(f32, f32)> = (1..6).map(|s| tag(s, 0, 6).unwrap()).collect();
        assert!(tags[0].0 < 2.0 && tags[2].0 == 8.0 && tags[4].0 > 14.0);
        // Two: one across; three: upper left and upper right; the viewer has no tag.
        assert_eq!(tag(1, 0, 2).unwrap().0, 8.0);
        assert!(tag(1, 1, 3).is_none());
        assert!(tag(2, 1, 3).unwrap().0 < 8.0 && tag(0, 1, 3).unwrap().0 > 8.0);
        // The viewer's cards at the bottom, the others' small.
        assert_eq!(hole(0, 0, 4, 0, false).2, OWN);
        assert_eq!(hole(1, 0, 4, 1, false).2, SMALL);
    }
}
