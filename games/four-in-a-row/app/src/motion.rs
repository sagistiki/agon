//! What the frame shows: the game a moment behind, so every disc is seen falling. A disc
//! the other side drops waits a moment over its column, then falls behind the face and
//! settles with a small bounce; a disc taken back rises out of its column. When four line
//! up, they light up. Nothing here draws.

use four_in_a_row_core::{Board, Cell, ROWS, Side};
use game_motion::{Line, settle};

use crate::picture::TOP;

/// How long things take, in seconds: quick and crisp.
pub mod pace {
    /// The moment a disc of the other side waits over its column, to be seen.
    pub const HOVER: f32 = 0.16;
    /// A fall: this much, and a little more for every cell of the way.
    pub const FALL: f32 = 0.09;
    pub const PER_CELL: f32 = 0.028;
    pub const BOUNCE: f32 = 0.08;
    pub const LIFT: f32 = 0.18;
    /// The four in a line lighting up.
    pub const LINE: f32 = 0.4;
}

/// Where a disc starts, over the frame, in cells from the frame's top.
pub const ABOVE: f32 = -0.7;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Drop { side: Side, cell: Cell, hover: f32, fall: f32 },
    Lift { side: Side, cell: Cell },
    /// The four lighting up.
    Line(Vec<Cell>),
}

impl Act {
    pub fn drop(side: Side, cell: Cell, own: bool) -> Act {
        let way = TOP + f32::from(ROWS - 1 - cell.row) + 0.5 - ABOVE;
        Act::Drop {
            side,
            cell,
            hover: if own { 0.0 } else { pace::HOVER },
            fall: pace::FALL + pace::PER_CELL * way,
        }
    }

    pub fn seconds(&self) -> f32 {
        match self {
            Act::Drop { hover, fall, .. } => hover + fall + pace::BOUNCE,
            Act::Lift { .. } => pace::LIFT,
            Act::Line(_) => pace::LINE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Lands { after: f32 },
    Line { after: f32 },
}

/// A disc on its way, at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    pub side: Side,
    pub col: u8,
    /// How far down it is, in cells from the frame's top (its middle).
    pub down: f32,
    /// How much of it shows (it fades in as it appears over the column).
    pub shown: f32,
}

pub struct Shown {
    line: Line<Act>,
    /// Discs the frame does not show yet: dropped in the game, still to fall.
    pending: Vec<Cell>,
    /// The four lit, and how far (1 when lit in full).
    pub lit: Option<(Vec<Cell>, f32)>,
    pub revision: u64,
}

impl Default for Shown {
    fn default() -> Self {
        Shown::new()
    }
}

/// Where a cell's disc rests, in cells from the frame's top.
pub fn rest(cell: Cell) -> f32 {
    TOP + f32::from(ROWS - 1 - cell.row) + 0.5
}

impl Shown {
    pub fn new() -> Shown {
        Shown {
            line: Line::new(),
            pending: Vec::new(),
            lit: None,
            revision: 1,
        }
    }

    pub fn restart(&mut self, lit: Option<Vec<Cell>>) {
        self.line.clear();
        self.pending.clear();
        self.lit = lit.map(|cells| (cells, 1.0));
        self.revision += 1;
    }

    pub fn push(&mut self, act: Act, scale: f32) {
        match &act {
            Act::Drop { cell, .. } => self.pending.push(*cell),
            Act::Lift { cell, .. } => {
                self.pending.retain(|c| c != cell);
                self.lit = None;
            }
            Act::Line(_) => {}
        }
        let seconds = act.seconds() * scale;
        self.line.push(act, seconds);
        self.revision += 1;
    }

    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    pub fn advance(&mut self, now: f64) -> Vec<Cue> {
        let mut cues = Vec::new();
        for _ in 0..128 {
            let hurry = match self.line.waiting() {
                0..=1 => 1.0,
                2..=3 => 1.6,
                _ => 2.6,
            };
            let stepped = self.line.step(now, hurry);
            for act in &stepped.ended {
                match act {
                    Act::Drop { cell, .. } => self.pending.retain(|c| c != cell),
                    Act::Line(cells) => self.lit = Some((cells.clone(), 1.0)),
                    Act::Lift { .. } => {}
                }
                self.revision += 1;
            }
            if !stepped.began {
                break;
            }
            let seconds = self.line.playing_seconds().unwrap_or(0.0);
            if let Some((act, _)) = self.line.playing(now) {
                match act {
                    Act::Drop { hover, fall, .. } => {
                        let share = seconds / act.seconds().max(0.001);
                        cues.push(Cue::Lands { after: (hover + fall) * share });
                    }
                    Act::Line(_) => cues.push(Cue::Line { after: 0.0 }),
                    Act::Lift { .. } => {}
                }
            }
            if seconds > 0.0 {
                break;
            }
        }
        if let Some((Act::Line(cells), t)) = self.line.playing(now) {
            self.lit = Some((cells.clone(), settle(t)));
        }
        cues
    }

    /// The frame as it is shown: the game's discs less those still to fall.
    pub fn view(&self, board: &Board) -> Board {
        let mut shown = board.clone();
        for cell in &self.pending {
            shown.put(*cell, None);
        }
        shown
    }

    /// The disc on its way now.
    pub fn moving(&self, now: f64) -> Option<Moving> {
        let (act, t) = self.line.playing(now)?;
        let s = t * act.seconds();
        match *act {
            Act::Drop { side, cell, hover, fall } => {
                let end = rest(cell);
                if s < hover {
                    return Some(Moving { side, col: cell.col, down: ABOVE, shown: settle(s / hover.max(0.001)) });
                }
                let u = ((s - hover) / fall).min(1.0);
                let mut down = ABOVE + (end - ABOVE) * u * u;
                if s > hover + fall {
                    // A small bounce as it comes to rest.
                    let b = (s - hover - fall) / pace::BOUNCE;
                    down = end - 0.09 * (b * std::f32::consts::PI).sin().max(0.0);
                }
                Some(Moving { side, col: cell.col, down, shown: 1.0 })
            }
            Act::Lift { side, cell } => {
                let start = rest(cell);
                let u = settle(t);
                Some(Moving { side, col: cell.col, down: start + (ABOVE - start) * u, shown: 1.0 - u * u })
            }
            Act::Line(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use four_in_a_row_core::Game;

    #[test]
    fn a_disc_waits_over_its_column_falls_and_rests() {
        let mut game = Game::new();
        let mut shown = Shown::new();
        game.play(3).unwrap();
        let cell = game.drops()[0].cell;
        let act = Act::drop(Side::First, cell, false);
        let total = f64::from(act.seconds());
        shown.push(act, 1.0);
        let cues = shown.advance(1.0);
        assert!(matches!(cues[0], Cue::Lands { .. }));
        // Waiting over the column, then falling behind the face, then in its cell.
        assert!(shown.view(game.board()).at(cell).is_none());
        let first = shown.moving(1.0 + 0.05).unwrap();
        assert_eq!((first.col, first.down), (3, ABOVE));
        let mid = shown.moving(1.0 + total * 0.6).unwrap();
        assert!(mid.down > ABOVE && mid.down < rest(cell));
        let mut now = 1.0;
        while !shown.is_idle() {
            now += 1.0 / 60.0;
            shown.advance(now);
        }
        assert_eq!(shown.view(game.board()), *game.board());
        assert!(shown.moving(now).is_none());
    }

    #[test]
    fn four_light_up_after_the_last_falls() {
        let mut game = Game::new();
        let mut shown = Shown::new();
        for c in "1122334".chars() {
            game.play_text(&c.to_string()).unwrap();
            let d = *game.drops().last().unwrap();
            shown.push(Act::drop(d.side, d.cell, true), 1.0);
        }
        if let Some(four_in_a_row_core::Outcome::Line(_, cells)) = game.outcome() {
            shown.push(Act::Line(cells.clone()), 1.0);
        }
        let mut now = 0.0;
        let mut lines = 0;
        while !shown.is_idle() || now == 0.0 {
            lines += shown.advance(now).iter().filter(|c| matches!(c, Cue::Line { .. })).count();
            now += 1.0 / 60.0;
            assert!(now < 30.0);
        }
        assert_eq!(lines, 1);
        assert_eq!(shown.lit.as_ref().unwrap().0.len(), 4);
        assert_eq!(shown.view(game.board()), *game.board());
    }
}
