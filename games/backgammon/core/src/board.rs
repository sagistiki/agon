//! The board and what one die lets one checker do.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    White,
    Black,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::White => Side::Black,
            Side::Black => Side::White,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::White => "white",
            Side::Black => "black",
        }
    }

    fn sign(self) -> i8 {
        match self {
            Side::White => 1,
            Side::Black => -1,
        }
    }
}

/// Where a checker is, as its owner counts: a point from 24 down to 1, the bar, or off the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Place {
    Bar,
    Point(u8),
    Off,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Bar => f.write_str("bar"),
            Place::Point(n) => write!(f, "{n}"),
            Place::Off => f.write_str("off"),
        }
    }
}

/// One checker moved by one die.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Step {
    pub from: Place,
    pub to: Place,
    pub die: u8,
    /// It lands on a single checker of the other side and sends it to the bar.
    pub hit: bool,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}{}", self.from, self.to, if self.hit { "*" } else { "" })
    }
}

/// The checkers. `points[0]` is White's 1-point and Black's 24-point; a positive count is
/// White's checkers, a negative one Black's.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    points: [i8; 24],
    bar: [u8; 2],
    off: [u8; 2],
}

impl Board {
    /// The usual first position: fifteen checkers a side.
    pub fn start() -> Board {
        let mut board = Board::empty();
        for (point, count) in [(24, 2), (13, 5), (8, 3), (6, 5)] {
            board.set(Side::White, point, count);
            board.set(Side::Black, point, count);
        }
        board
    }

    pub fn empty() -> Board {
        Board {
            points: [0; 24],
            bar: [0; 2],
            off: [0; 2],
        }
    }

    /// The index of a side's point `n` (24 to 1) in the row of points.
    fn index(side: Side, point: u8) -> usize {
        match side {
            Side::White => point as usize - 1,
            Side::Black => 24 - point as usize,
        }
    }

    /// How many of a side's checkers stand on its point `n`.
    pub fn count(&self, side: Side, point: u8) -> u8 {
        let v = self.points[Board::index(side, point)] * side.sign();
        v.max(0) as u8
    }

    /// Puts `count` of a side's checkers on its point `n` (for setting positions up).
    pub fn set(&mut self, side: Side, point: u8, count: u8) {
        self.points[Board::index(side, point)] = count as i8 * side.sign();
    }

    pub fn bar(&self, side: Side) -> u8 {
        self.bar[side as usize]
    }

    pub fn set_bar(&mut self, side: Side, count: u8) {
        self.bar[side as usize] = count;
    }

    pub fn off(&self, side: Side) -> u8 {
        self.off[side as usize]
    }

    pub fn set_off(&mut self, side: Side, count: u8) {
        self.off[side as usize] = count;
    }

    /// Whose checkers stand on the point a side calls `n`, and how many.
    pub fn at(&self, side: Side, point: u8) -> Option<(Side, u8)> {
        let v = self.points[Board::index(side, point)];
        match v.signum() {
            1 => Some((Side::White, v as u8)),
            -1 => Some((Side::Black, (-v) as u8)),
            _ => None,
        }
    }

    /// The pips a side still has to travel: the sum of its checkers' points, 25 for each on the bar.
    pub fn pips(&self, side: Side) -> u32 {
        (1..=24u8)
            .map(|p| u32::from(p) * u32::from(self.count(side, p)))
            .sum::<u32>()
            + 25 * u32::from(self.bar(side))
    }

    /// Every checker of the side is in its home (points 6 to 1) or off: it may bear off.
    pub fn all_home(&self, side: Side) -> bool {
        self.bar(side) == 0 && (7..=24u8).all(|p| self.count(side, p) == 0)
    }

    /// The other side holds the point (two or more checkers): nothing may land there.
    fn blocked(&self, side: Side, point: u8) -> bool {
        matches!(self.at(side, point), Some((owner, n)) if owner != side && n >= 2)
    }

    fn single_enemy(&self, side: Side, point: u8) -> bool {
        matches!(self.at(side, point), Some((owner, 1)) if owner != side)
    }

    /// What one die lets the side do.
    pub fn steps(&self, side: Side, die: u8) -> Vec<Step> {
        let mut out = Vec::new();
        if self.bar(side) > 0 {
            // A checker on the bar comes in first, on the point the die counts from 25.
            let to = 25 - die;
            if !self.blocked(side, to) {
                out.push(Step {
                    from: Place::Bar,
                    to: Place::Point(to),
                    die,
                    hit: self.single_enemy(side, to),
                });
            }
            return out;
        }
        let home = self.all_home(side);
        for point in (1..=24u8).rev() {
            if self.count(side, point) == 0 {
                continue;
            }
            if point > die {
                let to = point - die;
                if !self.blocked(side, to) {
                    out.push(Step {
                        from: Place::Point(point),
                        to: Place::Point(to),
                        die,
                        hit: self.single_enemy(side, to),
                    });
                }
            } else if home {
                // Off the board: with the exact number, or with a larger one from the
                // highest point that still holds a checker.
                let highest = (point + 1..=6).all(|p| self.count(side, p) == 0);
                if point == die || highest {
                    out.push(Step {
                        from: Place::Point(point),
                        to: Place::Off,
                        die,
                        hit: false,
                    });
                }
            }
        }
        out
    }

    /// Makes a step the board offered.
    pub fn apply(&mut self, side: Side, step: Step) {
        match step.from {
            Place::Bar => self.bar[side as usize] -= 1,
            Place::Point(p) => self.points[Board::index(side, p)] -= side.sign(),
            Place::Off => {}
        }
        match step.to {
            Place::Point(p) => {
                let i = Board::index(side, p);
                if step.hit {
                    self.points[i] = 0;
                    self.bar[side.other() as usize] += 1;
                }
                self.points[i] += side.sign();
            }
            Place::Off => self.off[side as usize] += 1,
            Place::Bar => {}
        }
    }

    /// Takes a step back: what `apply` did, undone.
    pub fn unapply(&mut self, side: Side, step: Step) {
        match step.to {
            Place::Point(p) => {
                let i = Board::index(side, p);
                self.points[i] -= side.sign();
                if step.hit {
                    self.bar[side.other() as usize] -= 1;
                    self.points[i] = side.other().sign();
                }
            }
            Place::Off => self.off[side as usize] -= 1,
            Place::Bar => {}
        }
        match step.from {
            Place::Bar => self.bar[side as usize] += 1,
            Place::Point(p) => self.points[Board::index(side, p)] += side.sign(),
            Place::Off => {}
        }
    }

    /// The most dice of `dice` the side can play from here, in any order.
    pub fn most_playable(&self, side: Side, dice: &[u8]) -> usize {
        let mut best = 0;
        let mut tried: Vec<u8> = Vec::new();
        for (i, &die) in dice.iter().enumerate() {
            if tried.contains(&die) {
                continue;
            }
            tried.push(die);
            let mut rest = dice.to_vec();
            rest.remove(i);
            for step in self.steps(side, die) {
                let mut next = self.clone();
                next.apply(side, step);
                best = best.max(1 + next.most_playable(side, &rest));
                if best == dice.len() {
                    return best;
                }
            }
        }
        best
    }

    /// The steps the rules allow now with the dice still to play: as many dice as possible
    /// must be used, and when only one of two can be, the larger.
    pub fn legal_steps(&self, side: Side, dice: &[u8]) -> Vec<Step> {
        let most = self.most_playable(side, dice);
        if most == 0 {
            return Vec::new();
        }
        let mut out: Vec<Step> = Vec::new();
        let mut tried: Vec<u8> = Vec::new();
        for (i, &die) in dice.iter().enumerate() {
            if tried.contains(&die) {
                continue;
            }
            tried.push(die);
            let mut rest = dice.to_vec();
            rest.remove(i);
            for step in self.steps(side, die) {
                let mut next = self.clone();
                next.apply(side, step);
                if 1 + next.most_playable(side, &rest) == most {
                    out.push(step);
                }
            }
        }
        // Only one die can be played and either could be: the larger one must.
        if most == 1 && dice.len() == 2 && dice[0] != dice[1] {
            let larger = dice[0].max(dice[1]);
            if out.iter().any(|s| s.die == larger) {
                out.retain(|s| s.die == larger);
            }
        }
        out
    }

    /// The board as lines of text, from White's side: the top row is White's points 13 to
    /// 24 (left to right), the bottom row 12 down to 1. `W` and `B` with a count.
    pub fn ascii(&self) -> String {
        let cell = |point: u8| match self.at(Side::White, point) {
            Some((Side::White, n)) => format!("W{n:<2}"),
            Some((Side::Black, n)) => format!("B{n:<2}"),
            None => " . ".to_owned(),
        };
        let row = |points: &mut dyn Iterator<Item = u8>| {
            let cells: Vec<String> = points.map(cell).collect();
            format!("{} | {}", cells[..6].join(" "), cells[6..].join(" "))
        };
        format!(
            "white's points: 13  14  15  16  17  18 | 19  20  21  22  23  24\n\
             \x20                {}\n\
             \x20                {}\n\
             white's points: 12  11  10   9   8   7 |  6   5   4   3   2   1\n\
             bar: white {}, black {}.  off: white {}, black {}.",
            row(&mut (13..=24u8)),
            row(&mut (1..=12u8).rev()),
            self.bar(Side::White),
            self.bar(Side::Black),
            self.off(Side::White),
            self.off(Side::Black),
        )
    }
}
