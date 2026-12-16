//! The rules of four in a row, with no interface.
//!
//! An upright frame of seven columns and six rows. The two sides take turns dropping a disc
//! into a column that is not full; it falls to the lowest empty row. Four of a side's discs in
//! a line, across, up or diagonal, win. A full frame with no line of four is a draw.
//!
//! Columns are numbered 1 to 7 from the left, rows 1 to 6 from the bottom. A move is the
//! column: `4`. Letters `a` to `g` are read as columns 1 to 7 too.
//!
//! ```
//! use four_in_a_row_core::{Game, Side};
//! let mut game = Game::new();
//! let row = game.play_text("4").unwrap();
//! assert_eq!(row, 0);
//! assert_eq!(game.turn(), Side::Second);
//! ```

use std::fmt;

pub const COLS: u8 = 7;
pub const ROWS: u8 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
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

/// A cell: column 0 to 6 from the left, row 0 to 5 from the bottom.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub col: u8,
    pub row: u8,
}

impl fmt::Display for Cell {
    /// Column and row as numbers from 1: "4-1" is the bottom of the middle column.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.col + 1, self.row + 1)
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    cells: [[Option<Side>; ROWS as usize]; COLS as usize],
}

impl Default for Board {
    fn default() -> Self {
        Board::empty()
    }
}

impl Board {
    pub fn empty() -> Board {
        Board {
            cells: [[None; ROWS as usize]; COLS as usize],
        }
    }

    pub fn at(&self, cell: Cell) -> Option<Side> {
        self.cells[cell.col as usize][cell.row as usize]
    }

    pub fn put(&mut self, cell: Cell, side: Option<Side>) {
        self.cells[cell.col as usize][cell.row as usize] = side;
    }

    /// How many discs a column holds.
    pub fn height(&self, col: u8) -> u8 {
        self.cells[col as usize].iter().take_while(|c| c.is_some()).count() as u8
    }

    pub fn is_full(&self) -> bool {
        (0..COLS).all(|c| self.height(c) == ROWS)
    }

    /// Every disc with its cell.
    pub fn discs(&self) -> impl Iterator<Item = (Cell, Side)> + '_ {
        (0..COLS).flat_map(move |col| {
            (0..ROWS).filter_map(move |row| {
                let cell = Cell { col, row };
                self.at(cell).map(|s| (cell, s))
            })
        })
    }

    /// A line of four or more through `cell` of its side's discs, if there is one: the cells
    /// of the longest, from one end.
    pub fn line_through(&self, cell: Cell) -> Option<Vec<Cell>> {
        let side = self.at(cell)?;
        let mut best: Option<Vec<Cell>> = None;
        for (dc, dr) in [(1i8, 0i8), (0, 1), (1, 1), (1, -1)] {
            let mut cells = vec![cell];
            for sign in [1i8, -1] {
                let (mut c, mut r) = (cell.col as i8, cell.row as i8);
                loop {
                    c += dc * sign;
                    r += dr * sign;
                    if !(0..COLS as i8).contains(&c) || !(0..ROWS as i8).contains(&r) {
                        break;
                    }
                    let next = Cell { col: c as u8, row: r as u8 };
                    if self.at(next) != Some(side) {
                        break;
                    }
                    cells.push(next);
                }
            }
            if cells.len() >= 4 && best.as_ref().is_none_or(|b| cells.len() > b.len()) {
                cells.sort();
                best = Some(cells);
            }
        }
        best
    }

    /// The frame as six rows of text, the top first: `X` the first side, `O` the second, `.`
    /// an empty cell, with the column numbers below.
    pub fn ascii(&self) -> String {
        let mut out = String::new();
        for row in (0..ROWS).rev() {
            out.push_str(&format!("{} |", row + 1));
            for col in 0..COLS {
                out.push(' ');
                out.push(match self.at(Cell { col, row }) {
                    Some(Side::First) => 'X',
                    Some(Side::Second) => 'O',
                    None => '.',
                });
            }
            out.push_str(" |\n");
        }
        out.push_str("   ");
        for col in 0..COLS {
            out.push_str(&format!(" {}", col + 1));
        }
        out.push('\n');
        out
    }
}

/// How a game ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// A side made a line; its cells.
    Line(Side, Vec<Cell>),
    /// The frame filled with no line.
    Full,
    Resigned(Side),
}

impl Outcome {
    pub fn winner(&self) -> Option<Side> {
        match self {
            Outcome::Line(side, _) => Some(*side),
            Outcome::Resigned(side) => Some(side.other()),
            Outcome::Full => None,
        }
    }
}

/// A move as it was played.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Placed {
    pub side: Side,
    pub cell: Cell,
    /// How many columns were open to it.
    pub open: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MoveError {
    GameOver,
    Unreadable(String),
    Full(u8),
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveError::GameOver => write!(f, "the game is over"),
            MoveError::Unreadable(t) => write!(f, "'{t}' is not a column I can read: a number 1 to 7"),
            MoveError::Full(c) => write!(f, "column {} is full", c + 1),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Game {
    board: Board,
    drops: Vec<Placed>,
    outcome: Option<Outcome>,
}

impl Game {
    pub fn new() -> Game {
        Game::default()
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn drops(&self) -> &[Placed] {
        &self.drops
    }

    /// The first side always starts; who plays it is up to the players.
    pub fn turn(&self) -> Side {
        if self.drops.len() % 2 == 0 { Side::First } else { Side::Second }
    }

    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// The columns not full, from 0.
    pub fn open_columns(&self) -> Vec<u8> {
        if self.is_over() {
            return Vec::new();
        }
        (0..COLS).filter(|&c| self.board.height(c) < ROWS).collect()
    }

    /// Drops a disc of the side to move into a column (0 to 6); returns the row it lands in.
    pub fn play(&mut self, col: u8) -> Result<u8, MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        if col >= COLS {
            return Err(MoveError::Unreadable((col + 1).to_string()));
        }
        let row = self.board.height(col);
        if row >= ROWS {
            return Err(MoveError::Full(col));
        }
        let side = self.turn();
        let open = self.open_columns().len();
        let cell = Cell { col, row };
        self.board.put(cell, Some(side));
        self.drops.push(Placed { side, cell, open });
        if let Some(line) = self.board.line_through(cell) {
            self.outcome = Some(Outcome::Line(side, line));
        } else if self.board.is_full() {
            self.outcome = Some(Outcome::Full);
        }
        Ok(row)
    }

    /// Reads a column as written (`4`, `d`, `column 4`) and drops into it.
    pub fn play_text(&mut self, text: &str) -> Result<u8, MoveError> {
        let col = read_column(text).ok_or_else(|| MoveError::Unreadable(text.trim().to_owned()))?;
        self.play(col)
    }

    pub fn undo(&mut self) -> Option<Placed> {
        let drop = self.drops.pop()?;
        self.board.put(drop.cell, None);
        self.outcome = None;
        Some(drop)
    }

    pub fn resign(&mut self, side: Side) -> bool {
        if self.is_over() {
            return false;
        }
        self.outcome = Some(Outcome::Resigned(side));
        true
    }
}

/// A column as written: `4`, `d`, `D`, `column 4`, `col 4`. 0 to 6.
pub fn read_column(text: &str) -> Option<u8> {
    let t = text.trim().to_ascii_lowercase();
    let t = t.trim_start_matches("column").trim_start_matches("col").trim();
    if let Ok(n) = t.parse::<u8>() {
        return (1..=COLS).contains(&n).then(|| n - 1);
    }
    let mut chars = t.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if ('a'..='g').contains(&c) => Some(c as u8 - b'a'),
        _ => None,
    }
}
