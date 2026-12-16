//! The rules of mancala as Kalah, with no interface.
//!
//! Two rows of six pits, one row each, and a store at each end: yours on your right. Each pit
//! starts with the same number of stones (four by default). On your turn you take every stone
//! from one of your pits and sow them one by one into the pits after it, counterclockwise:
//! along your row to your right, into your store, along the other row, and round again,
//! skipping the other side's store. If the last stone lands in your store you move again. If
//! it lands in one of your own pits that was empty, and the pit opposite holds stones, you
//! capture both: the last stone and everything opposite go to your store. When either side has
//! no stones left in its pits, the game ends: the other side puts the stones left in its pits
//! into its own store. More stones in your store wins; the same is a draw.
//!
//! Each side numbers its own pits 1 to 6 from its left. A move is the pit: `3`.
//!
//! ```
//! use mancala_core::{Game, Side};
//! let mut game = Game::new(4);
//! let sown = game.play_text("3").unwrap();
//! assert!(sown.again, "four stones from the third pit end in the store");
//! assert_eq!(game.turn(), Side::First);
//! ```

use std::fmt;

pub const PITS: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    /// Moves first; its row is at the bottom when it is the viewer.
    First = 0,
    Second = 1,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::First => Side::Second,
            Side::Second => Side::First,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::First => "first",
            Side::Second => "second",
        }
    }
}

/// A place a stone can be: one of a side's pits (0 to 5 from that side's left), or its store.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Spot {
    Pit(Side, u8),
    Store(Side),
}

impl fmt::Display for Spot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Spot::Pit(s, i) => write!(f, "{} pit {}", s.name(), i + 1),
            Spot::Store(s) => write!(f, "{} store", s.name()),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    pub pits: [[u8; PITS]; 2],
    pub stores: [u8; 2],
}

impl Board {
    pub fn new(stones: u8) -> Board {
        Board { pits: [[stones; PITS]; 2], stores: [0, 0] }
    }

    pub fn at(&self, spot: Spot) -> u8 {
        match spot {
            Spot::Pit(s, i) => self.pits[s as usize][i as usize],
            Spot::Store(s) => self.stores[s as usize],
        }
    }

    fn add(&mut self, spot: Spot, n: u8) {
        match spot {
            Spot::Pit(s, i) => self.pits[s as usize][i as usize] += n,
            Spot::Store(s) => self.stores[s as usize] += n,
        }
    }

    /// The pit across from a pit.
    pub fn opposite(side: Side, pit: u8) -> Spot {
        Spot::Pit(side.other(), (PITS as u8 - 1) - pit)
    }

    /// Stones still in a side's pits.
    pub fn in_pits(&self, side: Side) -> u32 {
        self.pits[side as usize].iter().map(|&n| u32::from(n)).sum()
    }

    pub fn total(&self) -> u32 {
        self.in_pits(Side::First) + self.in_pits(Side::Second) + u32::from(self.stores[0]) + u32::from(self.stores[1])
    }

    /// The board as text, seen from `side`: the other's row on top (their pits from your
    /// right to your left, as they lie across), stores at the ends, your row below.
    pub fn ascii(&self, side: Side) -> String {
        let other = side.other();
        let theirs: Vec<String> = (0..PITS).rev().map(|i| format!("{:>2}", self.pits[other as usize][i])).collect();
        let mine: Vec<String> = (0..PITS).map(|i| format!("{:>2}", self.pits[side as usize][i])).collect();
        format!(
            "      {}\n {:>2}  {}  {:>2}\n      {}\n",
            theirs.join(" "),
            self.stores[other as usize],
            " ".repeat(PITS * 3 - 1),
            self.stores[side as usize],
            mine.join(" ")
        )
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The game ended with more stones in the winner's store (`None`: the same, a draw).
    Stores { winner: Option<Side>, first: u8, second: u8 },
    Resigned(Side),
}

impl Outcome {
    pub fn winner(&self) -> Option<Side> {
        match self {
            Outcome::Stores { winner, .. } => *winner,
            Outcome::Resigned(s) => Some(s.other()),
        }
    }
}

/// One move and everything it did, for the record and the window.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sown {
    pub side: Side,
    /// The pit emptied, 0 to 5 from the mover's left.
    pub pit: u8,
    /// Where each stone went, in order.
    pub path: Vec<Spot>,
    /// The last stone captured the pit opposite: (the pit it landed in, the pit opposite, stones taken from it).
    pub capture: Option<(Spot, Spot, u8)>,
    /// The last stone ended in the mover's store: they move again.
    pub again: bool,
    /// The game ended with this move: each side's stones left in its pits went to its store.
    pub swept: Option<[u8; 2]>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MoveError {
    Over,
    NoSuchPit(String),
    Empty(u8),
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveError::Over => write!(f, "the game is over"),
            MoveError::NoSuchPit(t) => write!(f, "'{t}' is not a pit: write a number from 1 to 6, your pits from your left"),
            MoveError::Empty(p) => write!(f, "pit {} is empty", p + 1),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    pub stones: u8,
    board: Board,
    turn: Side,
    moves: Vec<Sown>,
    outcome: Option<Outcome>,
}

impl Game {
    pub fn new(stones: u8) -> Game {
        Game { stones, board: Board::new(stones), turn: Side::First, moves: Vec::new(), outcome: None }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn moves(&self) -> &[Sown] {
        &self.moves
    }

    pub fn turn(&self) -> Side {
        self.turn
    }

    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// The pits the side to move may sow from, 0 to 5.
    pub fn legal(&self) -> Vec<u8> {
        if self.is_over() {
            return Vec::new();
        }
        (0..PITS as u8).filter(|&i| self.board.pits[self.turn as usize][i as usize] > 0).collect()
    }

    /// The next place after `spot` for stones sown by `side`.
    pub fn next(side: Side, spot: Spot) -> Spot {
        match spot {
            Spot::Pit(s, i) if (i as usize) < PITS - 1 => Spot::Pit(s, i + 1),
            Spot::Pit(s, _) if s == side => Spot::Store(side),
            Spot::Pit(s, _) => Spot::Pit(s.other(), 0),
            Spot::Store(s) => Spot::Pit(s.other(), 0),
        }
    }

    /// A game from a board as it stands, with nothing played (for tests and studies).
    pub fn from_board(board: Board, turn: Side) -> Game {
        let stones = 0;
        Game { stones, board, turn, moves: Vec::new(), outcome: None }
    }

    /// Sows from a pit of the side to move (0 to 5 from its left).
    pub fn play(&mut self, pit: u8) -> Result<Sown, MoveError> {
        if self.is_over() {
            return Err(MoveError::Over);
        }
        let side = self.turn;
        if pit as usize >= PITS {
            return Err(MoveError::NoSuchPit((pit + 1).to_string()));
        }
        let mut stones = self.board.pits[side as usize][pit as usize];
        if stones == 0 {
            return Err(MoveError::Empty(pit));
        }
        self.board.pits[side as usize][pit as usize] = 0;
        let mut at = Spot::Pit(side, pit);
        let mut path = Vec::with_capacity(stones as usize);
        while stones > 0 {
            at = Game::next(side, at);
            // The other side's store is skipped.
            if at == Spot::Store(side.other()) {
                continue;
            }
            self.board.add(at, 1);
            path.push(at);
            stones -= 1;
        }
        let mut capture = None;
        let again = at == Spot::Store(side);
        if let Spot::Pit(s, i) = at
            && s == side
            && self.board.at(at) == 1
        {
            let across = Board::opposite(side, i);
            let taken = self.board.at(across);
            if taken > 0 {
                if let Spot::Pit(o, j) = across {
                    self.board.pits[o as usize][j as usize] = 0;
                }
                self.board.pits[side as usize][i as usize] = 0;
                self.board.stores[side as usize] += taken + 1;
                capture = Some((at, across, taken));
            }
        }
        let mut swept = None;
        if self.board.in_pits(Side::First) == 0 || self.board.in_pits(Side::Second) == 0 {
            let left = [self.board.in_pits(Side::First) as u8, self.board.in_pits(Side::Second) as u8];
            for s in [Side::First, Side::Second] {
                self.board.stores[s as usize] += left[s as usize];
                self.board.pits[s as usize] = [0; PITS];
            }
            swept = Some(left);
            let (a, b) = (self.board.stores[0], self.board.stores[1]);
            let winner = match a.cmp(&b) {
                std::cmp::Ordering::Greater => Some(Side::First),
                std::cmp::Ordering::Less => Some(Side::Second),
                std::cmp::Ordering::Equal => None,
            };
            self.outcome = Some(Outcome::Stores { winner, first: a, second: b });
        }
        if !again && self.outcome.is_none() {
            self.turn = side.other();
        }
        let sown = Sown { side, pit, path, capture, again: again && self.outcome.is_none(), swept };
        self.moves.push(sown.clone());
        Ok(sown)
    }

    /// Reads and plays a move as written: `3`, `pit 3`.
    pub fn play_text(&mut self, text: &str) -> Result<Sown, MoveError> {
        let pit = read_pit(text).ok_or_else(|| MoveError::NoSuchPit(text.trim().to_owned()))?;
        self.play(pit)
    }

    /// Takes back the last move by replaying the game without it.
    pub fn undo(&mut self) -> Option<Sown> {
        let last = self.moves.pop()?;
        let moves = std::mem::take(&mut self.moves);
        let mut fresh = Game::new(self.stones);
        for m in &moves {
            fresh.play(m.pit).expect("a move played before");
        }
        *self = fresh;
        Some(last)
    }

    pub fn resign(&mut self, side: Side) -> bool {
        if self.is_over() {
            return false;
        }
        self.outcome = Some(Outcome::Resigned(side));
        true
    }
}

/// A pit as written: `3`, `pit 3`, `#3`; 1 to 6 becomes 0 to 5.
pub fn read_pit(text: &str) -> Option<u8> {
    let t = text.trim().to_ascii_lowercase();
    let t = t.trim_start_matches("pit").trim_start_matches('#').trim();
    let n: u8 = t.parse().ok()?;
    (1..=PITS as u8).contains(&n).then(|| n - 1)
}
