//! Hex: the rules. A rhombus of n by n hexagons, each row shifted half a tile right of the one
//! above. Red joins the top and bottom rows, blue the left and right columns; the first to
//! join their two sides with a chain of their own tiles wins, and there are no draws.
//!
//! Tiles are named by column letter and row number, row 1 at the top: `f6`. With the swap
//! rule, the second player may answer the first tile with `swap`: it becomes theirs, mirrored
//! across the long diagonal, and the first player moves next.

use std::collections::VecDeque;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Colour {
    /// Joins the top and bottom.
    Red,
    /// Joins the left and right.
    Blue,
}

impl Colour {
    pub fn other(self) -> Colour {
        match self {
            Colour::Red => Colour::Blue,
            Colour::Blue => Colour::Red,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Colour::Red => "red",
            Colour::Blue => "blue",
        }
    }
}

/// A tile: column 0 is `a`, row 0 is `1` (the top row).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub col: u8,
    pub row: u8,
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", (b'a' + self.col) as char, self.row + 1)
    }
}

impl Cell {
    /// A tile as written, on a board of `n`.
    pub fn parse(text: &str, n: u8) -> Result<Cell, String> {
        let t = text.trim().to_lowercase();
        let last = (b'a' + n - 1) as char;
        let how = format!("a tile is a column a to {last} and a row 1 to {n}, like f6");
        let mut chars = t.chars();
        let Some(letter) = chars.next() else {
            return Err(how);
        };
        if !letter.is_ascii_lowercase() || letter > last {
            return Err(format!("'{}' is not a tile: {how}", text.trim()));
        }
        let row: u8 = chars.as_str().trim().parse().map_err(|_| format!("'{}' is not a tile: {how}", text.trim()))?;
        if row == 0 || row > n {
            return Err(format!("'{}' is not a tile: {how}", text.trim()));
        }
        Ok(Cell { col: letter as u8 - b'a', row: row - 1 })
    }

    /// The tiles sharing an edge with this one.
    pub fn neighbours(self, n: u8) -> Vec<Cell> {
        let (c, r) = (i16::from(self.col), i16::from(self.row));
        [(c - 1, r), (c + 1, r), (c, r - 1), (c + 1, r - 1), (c - 1, r + 1), (c, r + 1)]
            .into_iter()
            .filter(|(c, r)| (0..i16::from(n)).contains(c) && (0..i16::from(n)).contains(r))
            .map(|(c, r)| Cell { col: c as u8, row: r as u8 })
            .collect()
    }

    /// Across the long diagonal: row and column change places.
    pub fn mirrored(self) -> Cell {
        Cell { col: self.row, row: self.col }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Place(Cell),
    Swap,
}

impl Move {
    pub fn parse(text: &str, n: u8) -> Result<Move, String> {
        if text.trim().eq_ignore_ascii_case("swap") {
            return Ok(Move::Swap);
        }
        Cell::parse(text, n).map(Move::Place)
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Place(c) => c.fmt(f),
            Move::Swap => f.write_str("swap"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Won(Colour),
    /// The colour named gave up.
    Resigned(Colour),
}

#[derive(Clone, Debug)]
pub struct Game {
    n: u8,
    first: Colour,
    swap_rule: bool,
    board: Vec<Option<Colour>>,
    moves: Vec<(Colour, Move)>,
    chain: Option<(Colour, Vec<Cell>)>,
    resigned: Option<Colour>,
}

impl Game {
    /// A board of `n` by `n` (9, 11 or 13); `first` moves first; the swap rule on or off.
    pub fn new(n: u8, first: Colour, swap_rule: bool) -> Result<Game, String> {
        if ![9, 11, 13].contains(&n) {
            return Err(format!("a board is 9, 11 or 13 tiles a side, not {n}"));
        }
        Ok(Game { n, first, swap_rule, board: vec![None; usize::from(n) * usize::from(n)], moves: Vec::new(), chain: None, resigned: None })
    }

    pub fn n(&self) -> u8 {
        self.n
    }

    pub fn first(&self) -> Colour {
        self.first
    }

    pub fn swap_rule(&self) -> bool {
        self.swap_rule
    }

    fn slot(&self, c: Cell) -> usize {
        usize::from(c.row) * usize::from(self.n) + usize::from(c.col)
    }

    pub fn stone(&self, c: Cell) -> Option<Colour> {
        (c.col < self.n && c.row < self.n).then(|| self.board[self.slot(c)]).flatten()
    }

    /// Whose move it is; None once the game is over.
    pub fn turn(&self) -> Option<Colour> {
        if self.outcome().is_some() {
            return None;
        }
        Some(if self.moves.len().is_multiple_of(2) { self.first } else { self.first.other() })
    }

    /// The second player may answer the first tile with `swap`.
    pub fn may_swap(&self) -> bool {
        self.swap_rule && self.moves.len() == 1 && self.outcome().is_none()
    }

    pub fn play(&mut self, colour: Colour, m: Move) -> Result<(), String> {
        if self.outcome().is_some() {
            return Err("the game is over".into());
        }
        if self.turn() != Some(colour) {
            return Err("it is not your turn".into());
        }
        let placed = match m {
            Move::Place(c) => {
                if c.col >= self.n || c.row >= self.n {
                    return Err(format!("{c} is not on the board"));
                }
                if self.stone(c).is_some() {
                    return Err(format!("{c} is taken"));
                }
                let i = self.slot(c);
                self.board[i] = Some(colour);
                c
            }
            Move::Swap => {
                if !self.swap_rule {
                    return Err("the swap rule is off in this game".into());
                }
                let Some((_, Move::Place(first))) = self.moves.first().copied().filter(|_| self.moves.len() == 1) else {
                    return Err("swap is only the second player's first move, answering the first tile".into());
                };
                let (from, to) = (self.slot(first), self.slot(first.mirrored()));
                self.board[from] = None;
                self.board[to] = Some(colour);
                first.mirrored()
            }
        };
        self.moves.push((colour, m));
        if let Some(path) = self.path(colour) {
            debug_assert!(path.contains(&placed));
            self.chain = Some((colour, path));
        }
        Ok(())
    }

    /// The shortest chain of `colour`'s tiles from its first side to its second, if any:
    /// a breadth-first search from every tile on the first side.
    fn path(&self, colour: Colour) -> Option<Vec<Cell>> {
        let n = self.n;
        let starts = |c: Cell| if colour == Colour::Red { c.row == 0 } else { c.col == 0 };
        let ends = |c: Cell| if colour == Colour::Red { c.row == n - 1 } else { c.col == n - 1 };
        let mut parent: Vec<Option<usize>> = vec![None; self.board.len()];
        let mut seen = vec![false; self.board.len()];
        let mut queue = VecDeque::new();
        for row in 0..n {
            for col in 0..n {
                let c = Cell { col, row };
                if starts(c) && self.stone(c) == Some(colour) {
                    seen[self.slot(c)] = true;
                    queue.push_back(c);
                }
            }
        }
        while let Some(c) = queue.pop_front() {
            if ends(c) {
                let mut path = vec![c];
                let mut at = self.slot(c);
                while let Some(p) = parent[at] {
                    let cell = Cell { col: (p % usize::from(n)) as u8, row: (p / usize::from(n)) as u8 };
                    path.push(cell);
                    at = p;
                }
                path.reverse();
                return Some(path);
            }
            for next in c.neighbours(n) {
                let i = self.slot(next);
                if !seen[i] && self.stone(next) == Some(colour) {
                    seen[i] = true;
                    parent[i] = Some(self.slot(c));
                    queue.push_back(next);
                }
            }
        }
        None
    }

    pub fn moves(&self) -> &[(Colour, Move)] {
        &self.moves
    }

    /// The tile the last move glazed.
    pub fn last(&self) -> Option<Cell> {
        match self.moves.last()? {
            (_, Move::Place(c)) => Some(*c),
            (_, Move::Swap) => match self.moves.first()? {
                (_, Move::Place(c)) => Some(c.mirrored()),
                _ => None,
            },
        }
    }

    pub fn empty(&self) -> usize {
        self.board.iter().filter(|s| s.is_none()).count()
    }

    pub fn outcome(&self) -> Option<Outcome> {
        if let Some(c) = self.resigned {
            return Some(Outcome::Resigned(c));
        }
        self.chain.as_ref().map(|(c, _)| Outcome::Won(*c))
    }

    /// The winning chain, in order from the winner's first side.
    pub fn chain(&self) -> Option<&[Cell]> {
        self.chain.as_ref().map(|(_, p)| p.as_slice())
    }

    /// Takes the last move back.
    pub fn undo(&mut self) -> Option<(Colour, Move)> {
        let (colour, m) = self.moves.pop()?;
        match m {
            Move::Place(c) => {
                let i = self.slot(c);
                self.board[i] = None;
            }
            Move::Swap => {
                if let Some((first_colour, Move::Place(first))) = self.moves.first().copied() {
                    let (to, from) = (self.slot(first.mirrored()), self.slot(first));
                    self.board[to] = None;
                    self.board[from] = Some(first_colour);
                }
            }
        }
        self.chain = None;
        Some((colour, m))
    }

    pub fn resign(&mut self, colour: Colour) {
        if self.outcome().is_none() {
            self.resigned = Some(colour);
        }
    }
}
