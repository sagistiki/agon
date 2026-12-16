//! Where things lie on the table, in table units (16 wide, 10 deep).
//!
//! At two players (as ever): the viewer's hand at the bottom, the other's at the top, a little
//! smaller; the talon with the trump across under it on the left, the discard pile on the right,
//! the bout in the middle: one row up to three pairs, two rows of three from four on, a little
//! smaller, never overlapping.
//!
//! At three or four (look A, "around the table", Sagi's pick 15.12): each opponent on their own
//! side, on the left, across and on the right, their fan of backs facing the middle and a name
//! tag beside it; the talon with the trump in the top left corner, the discard pile in the top
//! right, the bout in the middle, the viewer's hand at the bottom.

use game_cards::set3d::{CARD_H, CARD_W};

pub use game_cards::set3d::{HEIGHT, WIDTH};

/// Where a player sits, seen from the viewer at the bottom.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    Top,
    Bottom,
    Left,
    Right,
}

impl Seat {
    /// Where table seat `seat` sits for the viewer at `viewer`, at a table of `players`: the
    /// viewer at the bottom, the others clockwise from their left.
    pub fn of(seat: usize, viewer: usize, players: usize) -> Seat {
        let n = players.max(1);
        match ((seat + n - viewer % n) % n, n) {
            (0, _) => Seat::Bottom,
            (_, 2) => Seat::Top,
            (1, _) => Seat::Left,
            (2, 4) => Seat::Top,
            _ => Seat::Right,
        }
    }
}

/// A place on the table: where, turned how far (radians, clockwise), and how big against a
/// full card.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub turn: f32,
    pub size: f32,
}

impl Place {
    pub const fn at(x: f32, y: f32, turn: f32) -> Place {
        Place { x, y, turn, size: 1.0 }
    }
}

/// The other's hand, its backs, against a full card.
pub const ACROSS: f32 = 0.72;
/// The bout's cards from four pairs on.
pub const CROWDED: f32 = 0.66;
const BOUT_X: f32 = 8.2;

/// The `i`th of `n` cards in a hand, fanned (two players).
pub fn hand(seat: Seat, i: usize, n: usize) -> Place {
    Felt::TWO.hand(seat, i, n)
}

/// The `i`th attacking card of a bout of `n`, and the card that beat it laid across it (two
/// players).
pub fn bout(i: usize, n: usize, defence: bool) -> Place {
    Felt::TWO.bout(i, n, defence)
}

/// The talon's top, and where the trump lies across under it (two players).
pub const TALON: Place = Place::at(1.7, 5.0, 0.0);
pub const TRUMP: Place = Place::at(1.7 + CARD_H * 0.3, 5.0, std::f32::consts::FRAC_PI_2);

/// The `k`th card of the discard pile (two players).
pub fn discard(k: usize) -> Place {
    Felt::TWO.discard(k)
}

/// Where a seat's words appear (two players).
pub fn words(seat: Seat) -> (f32, f32) {
    match seat {
        Seat::Top => (12.9, 1.55),
        _ => (12.9, 8.0),
    }
}

/// Under the talon and the discard pile: their counts (two players).
pub const TALON_COUNT: (f32, f32) = (1.7, 6.6);
pub const DISCARD_COUNT: (f32, f32) = (14.1, 6.6);

/// The table's plan for a number of players: today's for two, look A for three and four.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Felt {
    /// Three or four players, around the table.
    pub around: bool,
}

/// Look A's numbers.
mod around {
    use super::{CARD_H, CARD_W};

    /// The talon and the discard pile, a little smaller than a full card.
    pub const PILE: f32 = 0.8;
    pub const TALON: (f32, f32) = (3.8, 2.2);
    pub const DISCARD: (f32, f32) = (12.2, 2.2);
    /// How far under a pile's middle its count sits.
    pub const COUNT_BELOW: f32 = CARD_H * PILE / 2.0 + 0.32;
    /// The hand across, and the side hands' distance from their edge (the same as across).
    pub const SIDE_Y: f32 = 1.55;
    pub const SIDE_X: f32 = 1.85;
    pub const SIDE_MIDDLE: f32 = 4.7;
    /// How much room each fan may take along its edge.
    pub const ROOM_ACROSS: f32 = 4.3;
    pub const ROOM_SIDE: f32 = 4.0;
    pub const ROOM_BOTTOM: f32 = 6.4;
    pub const BOUT: (f32, f32) = (8.0, 4.95);
    pub const ROWS: [f32; 2] = [4.05, 5.75];
    pub const CROWDED: f32 = 0.62;
    /// A full card's width, for the fans.
    pub const W: f32 = CARD_W;
}

impl Felt {
    /// Two players, as ever.
    pub const TWO: Felt = Felt { around: false };
    /// Three or four, around the table.
    pub const AROUND: Felt = Felt { around: true };

    /// The plan for a table of `players`.
    pub fn of(players: usize) -> Felt {
        Felt { around: players > 2 }
    }

    /// The `i`th of `n` cards in the hand at `seat`, fanned toward the middle.
    pub fn hand(self, seat: Seat, i: usize, n: usize) -> Place {
        let n = n.max(1);
        let k = i as f32 - (n as f32 - 1.0) / 2.0;
        let spread = 0.04_f32.min(0.45 / n as f32);
        if !self.around {
            let (size, room, y, dir) = match seat {
                Seat::Top => (ACROSS, 9.0, 1.55, -1.0),
                _ => (1.0, 10.5, 8.0, 1.0),
            };
            let step = (CARD_W * size * 0.62).min(room / n as f32);
            return Place { x: WIDTH / 2.0 + k * step * dir, y: y + (k * k) * 0.012 * dir, turn: k * spread * dir, size };
        }
        let (size, room) = match seat {
            Seat::Bottom => (1.0, around::ROOM_BOTTOM),
            Seat::Top => (ACROSS, around::ROOM_ACROSS),
            Seat::Left | Seat::Right => (ACROSS, around::ROOM_SIDE),
        };
        let full = around::W * size * 0.62;
        let step = full.min(room / n as f32);
        // A crowded fan bows less, so its ends stay on the felt.
        let (along, bow) = (k * step, k * k * 0.012 * (step / full).powi(2));
        let quarter = std::f32::consts::FRAC_PI_2;
        // Each fan is the bottom one turned to its own side: its ends bow toward its holder.
        match seat {
            Seat::Bottom => Place { x: WIDTH / 2.0 + along, y: 8.0 + bow, turn: k * spread, size },
            Seat::Top => Place { x: WIDTH / 2.0 - along, y: around::SIDE_Y - bow, turn: k * spread, size },
            Seat::Left => Place { x: around::SIDE_X - bow, y: around::SIDE_MIDDLE + along, turn: quarter + k * spread, size },
            Seat::Right => Place { x: WIDTH - around::SIDE_X + bow, y: around::SIDE_MIDDLE - along, turn: -quarter + k * spread, size },
        }
    }

    /// The `i`th attacking card of a bout of `n`, and the card that beat it laid across it.
    pub fn bout(self, i: usize, n: usize, defence: bool) -> Place {
        let n = n.max(1);
        let crowded = if self.around { around::CROWDED } else { CROWDED };
        let (rows, per_row, size) = if n <= 3 { (1, n, 1.0) } else { (2, 3, crowded) };
        let (row, col) = (i / per_row, i % per_row);
        let in_row = if row + 1 == rows { n - per_row * (rows - 1) } else { per_row };
        let pair = (CARD_W + 0.42) * size;
        let gap = 0.3 * size;
        let width = in_row as f32 * pair + (in_row as f32 - 1.0) * gap;
        let middle = if self.around { around::BOUT.0 } else { BOUT_X };
        let x = middle - width / 2.0 + CARD_W * size / 2.0 + col as f32 * (pair + gap);
        let y = match (self.around, rows) {
            (false, 1) => 4.55,
            (false, _) => [3.45, 5.38][row.min(1)],
            (true, 1) => around::BOUT.1,
            (true, _) => around::ROWS[row.min(1)],
        };
        if defence {
            Place { x: x + 0.4 * size, y: y + 0.34 * size, turn: 0.18, size }
        } else {
            Place { x, y, turn: 0.0, size }
        }
    }

    /// The place beside a bout of `n` attacks where a card passing the attack is laid: the next
    /// attacking place, with the bout laid out for `n + 1`.
    pub fn pass_place(self, n: usize) -> Place {
        self.bout(n, n + 1, false)
    }

    /// The talon's top.
    pub fn talon(self) -> Place {
        if self.around { Place { x: around::TALON.0, y: around::TALON.1, turn: 0.0, size: around::PILE } } else { TALON }
    }

    /// Where the trump lies across under the talon.
    pub fn trump(self) -> Place {
        if self.around {
            let t = self.talon();
            Place { x: t.x + CARD_H * t.size * 0.3, y: t.y, turn: std::f32::consts::FRAC_PI_2, size: t.size }
        } else {
            TRUMP
        }
    }

    /// The `k`th card of the discard pile: laid loosely, each a little turned.
    pub fn discard(self, k: usize) -> Place {
        let r = |s: u32| {
            let mut x = (k as u32).wrapping_mul(2654435761) ^ s;
            x ^= x >> 13;
            x = x.wrapping_mul(0x5bd1e995);
            (x >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        };
        let (x, y, size) = if self.around { (around::DISCARD.0, around::DISCARD.1, around::PILE) } else { (14.1, 5.0, 1.0) };
        Place { x: x + r(1) * 0.22, y: y + r(2) * 0.22, turn: 0.35 + r(3) * 0.5, size }
    }

    /// Under the talon: its count.
    pub fn talon_count(self) -> (f32, f32) {
        if self.around { (around::TALON.0, around::TALON.1 + around::COUNT_BELOW) } else { TALON_COUNT }
    }

    /// Under the discard pile: its count.
    pub fn discard_count(self) -> (f32, f32) {
        if self.around { (around::DISCARD.0, around::DISCARD.1 + around::COUNT_BELOW) } else { DISCARD_COUNT }
    }

    /// Where an opponent's name tag lies (look A): its middle, and which way it reaches from
    /// there (-1 to the left of it, 0 both ways, 1 to the right).
    pub fn tag(self, seat: Seat) -> ((f32, f32), f32) {
        match seat {
            Seat::Top => ((WIDTH / 2.0, 2.95), 0.0),
            Seat::Left => ((0.8, 7.55), 1.0),
            Seat::Right => ((WIDTH - 0.8, 7.55), -1.0),
            Seat::Bottom => ((WIDTH / 2.0, 9.5), 0.0),
        }
    }

    /// Where the soft arrow from the bout, showing where the attack goes, ends near an
    /// opponent's tag.
    pub fn arrow_end(self, seat: Seat) -> (f32, f32) {
        match seat {
            Seat::Left => (2.9, 6.95),
            Seat::Right => (WIDTH - 2.9, 6.95),
            _ => (6.35, 3.15),
        }
    }
}

/// Whether a point lies on a card at `place` (for clicks).
pub fn on_card(place: Place, x: f32, y: f32) -> bool {
    let (dx, dy) = (x - place.x, y - place.y);
    let (s, c) = place.turn.sin_cos();
    let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
    u.abs() <= CARD_W * place.size / 2.0 && v.abs() <= CARD_H * place.size / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_others_sit_clockwise_from_the_viewers_left() {
        assert_eq!(Seat::of(1, 0, 2), Seat::Top);
        assert_eq!([1, 2].map(|s| Seat::of(s, 0, 3)), [Seat::Left, Seat::Right]);
        assert_eq!([1, 2, 3].map(|s| Seat::of(s, 0, 4)), [Seat::Left, Seat::Top, Seat::Right]);
        // From seat 2 of four, the person sits across.
        assert_eq!([3, 0, 1, 2].map(|s| Seat::of(s, 2, 4)), [Seat::Left, Seat::Top, Seat::Right, Seat::Bottom]);
    }

    #[test]
    fn two_players_lie_as_ever() {
        assert_eq!(Felt::of(2).hand(Seat::Top, 2, 6), hand(Seat::Top, 2, 6));
        assert_eq!(Felt::of(2).talon(), TALON);
        assert_eq!(Felt::of(2).discard(3), discard(3));
    }
}
