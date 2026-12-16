//! A game: both waters, whose shot it is, the shots so far, and how it ends.

use std::fmt;

use crate::waters::{Fleet, Result, Side, Square, Waters};

/// A shot as it was fired.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shot {
    pub side: Side,
    pub at: Square,
    pub result: Result,
    /// How many squares were still open to it.
    pub open: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outcome {
    pub winner: Side,
    /// The loser gave up rather than having its fleet sunk.
    pub resigned: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ShotError {
    GameOver,
    /// A side is still laying out its fleet.
    NotReady(Side),
    NotYourTurn,
    Unreadable(String),
    AlreadyShot(Square),
}

impl fmt::Display for ShotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShotError::GameOver => write!(f, "the game is over"),
            ShotError::NotReady(_) => write!(f, "the fleets are still being laid out"),
            ShotError::NotYourTurn => write!(f, "it is not your turn"),
            ShotError::Unreadable(t) => write!(
                f,
                "'{t}' is not a square I can read: a column a to j and a row 1 to 10, e.g. e5 or j10"
            ),
            ShotError::AlreadyShot(sq) => write!(f, "{sq} was shot before; choose a square not shot yet"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    fleet: Fleet,
    seed: u64,
    /// Each side's own waters: its fleet and the shots that fell on it.
    waters: [Waters; 2],
    ready: [bool; 2],
    first: Side,
    turn: Side,
    shots: Vec<Shot>,
    outcome: Option<Outcome>,
}

impl Game {
    /// Both fleets laid out at random from a seed; the first side shoots first.
    pub fn new(fleet: Fleet, seed: u64) -> Game {
        Game::with_waters(
            Waters::random(fleet, seed),
            Waters::random(fleet, seed.rotate_left(29) ^ 0x5851_F42D_4C95_7F2D),
            seed,
        )
    }

    pub fn with_waters(one: Waters, two: Waters, seed: u64) -> Game {
        assert_eq!(one.fleet, two.fleet);
        Game {
            fleet: one.fleet,
            seed,
            waters: [one, two],
            ready: [false; 2],
            first: Side::One,
            turn: Side::One,
            shots: Vec::new(),
            outcome: None,
        }
    }

    pub fn fleet(&self) -> Fleet {
        self.fleet
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// A side's own waters.
    pub fn waters(&self, side: Side) -> &Waters {
        &self.waters[side as usize]
    }

    /// A side's own waters, to lay out its fleet before the first shot.
    pub fn waters_mut(&mut self, side: Side) -> Option<&mut Waters> {
        (self.shots.is_empty() && !self.ready[side as usize]).then(|| &mut self.waters[side as usize])
    }

    /// A side's own fleet laid out as it chose, before it is ready and before any shot.
    pub fn place(&mut self, side: Side, waters: Waters) -> bool {
        if waters.fleet != self.fleet || waters.shots() > 0 || !waters.is_valid() {
            return false;
        }
        match self.waters_mut(side) {
            Some(own) => {
                *own = waters;
                true
            }
            None => false,
        }
    }

    /// Lays a side's fleet out at random again, before it is ready.
    pub fn shuffle(&mut self, side: Side, seed: u64) -> bool {
        if !self.shots.is_empty() || self.ready[side as usize] {
            return false;
        }
        self.waters[side as usize] = Waters::random(self.fleet, seed);
        true
    }

    pub fn is_ready(&self, side: Side) -> bool {
        self.ready[side as usize]
    }

    pub fn set_ready(&mut self, side: Side) {
        self.ready[side as usize] = true;
    }

    pub fn both_ready(&self) -> bool {
        self.ready[0] && self.ready[1]
    }

    pub fn first(&self) -> Side {
        self.first
    }

    pub fn turn(&self) -> Side {
        self.turn
    }

    pub fn shots(&self) -> &[Shot] {
        &self.shots
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// The squares of the other side's waters a side has not shot yet.
    pub fn open_squares(&self, side: Side) -> Vec<Square> {
        let target = self.waters(side.other());
        Square::all().filter(|&sq| !target.is_shot(sq)).collect()
    }

    /// A side fires at a square of the other side's waters.
    pub fn shoot(&mut self, side: Side, at: Square) -> std::result::Result<Result, ShotError> {
        if self.is_over() {
            return Err(ShotError::GameOver);
        }
        if let Some(waiting) = [Side::One, Side::Two].into_iter().find(|s| !self.is_ready(*s)) {
            return Err(ShotError::NotReady(waiting));
        }
        if side != self.turn {
            return Err(ShotError::NotYourTurn);
        }
        let target = &mut self.waters[side.other() as usize];
        if target.is_shot(at) {
            return Err(ShotError::AlreadyShot(at));
        }
        let open = 100 - target.shots();
        let result = target.take_shot(at);
        self.shots.push(Shot {
            side,
            at,
            result,
            open,
        });
        if target.all_sunk() {
            self.outcome = Some(Outcome {
                winner: side,
                resigned: false,
            });
        } else if !(result.is_hit() && self.fleet.hit_shoots_again()) {
            self.turn = side.other();
        }
        Ok(result)
    }

    /// Reads a square as written and fires at it.
    pub fn shoot_text(&mut self, side: Side, text: &str) -> std::result::Result<(Square, Result), ShotError> {
        let at = Square::parse(text).ok_or_else(|| ShotError::Unreadable(text.trim().to_owned()))?;
        Ok((at, self.shoot(side, at)?))
    }

    /// Takes the last shot back.
    pub fn undo(&mut self) -> Option<Shot> {
        let shot = self.shots.pop()?;
        self.waters[shot.side.other() as usize].untake_shot(shot.at);
        self.turn = shot.side;
        self.outcome = None;
        Some(shot)
    }

    pub fn resign(&mut self, side: Side) -> bool {
        if self.is_over() {
            return false;
        }
        self.outcome = Some(Outcome {
            winner: side.other(),
            resigned: true,
        });
        true
    }

    /// Whose shot comes first: changes only before any shot.
    pub fn set_first(&mut self, side: Side) {
        if self.shots.is_empty() {
            self.first = side;
            self.turn = side;
        }
    }
}
