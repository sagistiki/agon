//! Dots and Boxes: the rules. A board of n by n boxes (n + 1 by n + 1 dots). On a turn a player
//! draws one line between two neighbouring dots; a line that closes a box (its fourth side)
//! claims it, and its player draws again. When every line is drawn, most boxes wins.
//!
//! Dots are named like squares on a chess board, row 1 at the top: `a1`, `b3`. A line is
//! written by its two dots, `a1-b1` across or `a1-a2` down. A box is named by its top-left dot.

use std::fmt;

/// The two players, in the order the game began with.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    First,
    Second,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::First => Side::Second,
            Side::Second => Side::First,
        }
    }
}

/// A dot: column 0 is `a`, row 0 is `1` (the top row).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Dot {
    pub col: u8,
    pub row: u8,
}

impl fmt::Display for Dot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", (b'a' + self.col) as char, self.row + 1)
    }
}

/// A line: from its top or left dot, across (to the right) or down.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Line {
    pub from: Dot,
    pub down: bool,
}

impl Line {
    /// The dot at its other end.
    pub fn to(self) -> Dot {
        if self.down {
            Dot { col: self.from.col, row: self.from.row + 1 }
        } else {
            Dot { col: self.from.col + 1, row: self.from.row }
        }
    }

    /// A line as written: two neighbouring dots, either first, apart by `-`, a space or a comma.
    pub fn parse(text: &str, n: u8) -> Result<Line, String> {
        let how = "a line is two neighbouring dots, like a1-b1 (across) or a1-a2 (down)";
        let cleaned = text.trim().to_lowercase().replace(['–', '—'], "-");
        let words: Vec<&str> = cleaned.split(|c: char| c == '-' || c == ',' || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
        let [a, b] = words[..] else {
            return Err(format!("'{}' is not a line: {how}", text.trim()));
        };
        let (a, b) = (dot(a, n)?, dot(b, n)?);
        if a == b {
            return Err(format!("{a} to {a} is one dot: {how}"));
        }
        if a.col != b.col && a.row != b.row {
            return Err(format!("{a} to {b} is not across or down: {how}"));
        }
        if a.col.abs_diff(b.col) + a.row.abs_diff(b.row) != 1 {
            return Err(format!("{a} and {b} are not neighbours: {how}"));
        }
        Ok(Line { from: a.min(b), down: a.col == b.col })
    }
}

/// A dot as written, on a board of `n` boxes.
fn dot(text: &str, n: u8) -> Result<Dot, String> {
    let last = (b'a' + n) as char;
    let none = || format!("there is no dot {text}: dots run from a to {last} and 1 to {}", n + 1);
    let mut chars = text.chars();
    let letter = chars.next().ok_or_else(none)?;
    let row: u8 = chars.as_str().parse().map_err(|_| none())?;
    if !letter.is_ascii_lowercase() || letter > last || row == 0 || row > n + 1 {
        return Err(none());
    }
    Ok(Dot { col: letter as u8 - b'a', row: row - 1 })
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.from, self.to())
    }
}

/// A box, by its top-left dot.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct BoxAt {
    pub col: u8,
    pub row: u8,
}

impl fmt::Display for BoxAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Dot { col: self.col, row: self.row }.fmt(f)
    }
}

/// A line as it was drawn: by whom, the boxes it closed, and whether its player drew again.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Drawn {
    pub side: Side,
    pub line: Line,
    pub boxes: Vec<BoxAt>,
    pub again: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Won(Side),
    Draw,
    /// The side named gave up.
    Resigned(Side),
}

#[derive(Clone, Debug)]
pub struct Game {
    n: u8,
    first: Side,
    /// Lines across: n + 1 rows of n.
    across: Vec<bool>,
    /// Lines down: n rows of n + 1.
    down: Vec<bool>,
    owners: Vec<Option<Side>>,
    moves: Vec<Drawn>,
    turn: Side,
    resigned: Option<Side>,
}

impl Game {
    /// A board of `n` by `n` boxes, 3 to 7; `first` draws first.
    pub fn new(n: u8, first: Side) -> Result<Game, String> {
        if !(3..=7).contains(&n) {
            return Err(format!("a board is 3 to 7 boxes a side, not {n}"));
        }
        let k = usize::from(n);
        Ok(Game {
            n,
            first,
            across: vec![false; (k + 1) * k],
            down: vec![false; k * (k + 1)],
            owners: vec![None; k * k],
            moves: Vec::new(),
            turn: first,
            resigned: None,
        })
    }

    pub fn n(&self) -> u8 {
        self.n
    }

    pub fn first(&self) -> Side {
        self.first
    }

    /// Whose line it is; None once the game is over.
    pub fn turn(&self) -> Option<Side> {
        self.outcome().is_none().then_some(self.turn)
    }

    /// Where a line is kept, if it lies on the board.
    fn slot(&self, line: Line) -> Option<usize> {
        let (n, c, r) = (usize::from(self.n), usize::from(line.from.col), usize::from(line.from.row));
        if line.down {
            (c <= n && r < n).then_some(r * (n + 1) + c)
        } else {
            (c < n && r <= n).then_some(r * n + c)
        }
    }

    pub fn is_drawn(&self, line: Line) -> bool {
        match self.slot(line) {
            Some(i) if line.down => self.down[i],
            Some(i) => self.across[i],
            None => false,
        }
    }

    fn set(&mut self, line: Line, drawn: bool) {
        if let Some(i) = self.slot(line) {
            if line.down {
                self.down[i] = drawn;
            } else {
                self.across[i] = drawn;
            }
        }
    }

    fn closed(&self, b: BoxAt) -> bool {
        let d = |col, row| Dot { col, row };
        [
            Line { from: d(b.col, b.row), down: false },
            Line { from: d(b.col, b.row + 1), down: false },
            Line { from: d(b.col, b.row), down: true },
            Line { from: d(b.col + 1, b.row), down: true },
        ]
        .into_iter()
        .all(|l| self.is_drawn(l))
    }

    /// The boxes on either side of a line.
    fn beside(&self, line: Line) -> Vec<BoxAt> {
        let (c, r) = (line.from.col, line.from.row);
        let mut boxes = Vec::new();
        if line.down {
            if c > 0 {
                boxes.push(BoxAt { col: c - 1, row: r });
            }
            if c < self.n {
                boxes.push(BoxAt { col: c, row: r });
            }
        } else {
            if r > 0 {
                boxes.push(BoxAt { col: c, row: r - 1 });
            }
            if r < self.n {
                boxes.push(BoxAt { col: c, row: r });
            }
        }
        boxes
    }

    fn owner_slot(&self, b: BoxAt) -> usize {
        usize::from(b.row) * usize::from(self.n) + usize::from(b.col)
    }

    /// `side` draws `line`.
    pub fn draw(&mut self, side: Side, line: Line) -> Result<Drawn, String> {
        if self.outcome().is_some() {
            return Err("the game is over".into());
        }
        if side != self.turn {
            return Err("it is not your turn".into());
        }
        if self.slot(line).is_none() {
            return Err(format!("{line} is not on the board"));
        }
        if self.is_drawn(line) {
            return Err(format!("{line} is drawn already"));
        }
        self.set(line, true);
        let boxes: Vec<BoxAt> = self.beside(line).into_iter().filter(|b| self.closed(*b)).collect();
        for b in &boxes {
            let i = self.owner_slot(*b);
            self.owners[i] = Some(side);
        }
        let again = !boxes.is_empty();
        if !again {
            self.turn = side.other();
        }
        let drawn = Drawn { side, line, boxes, again };
        self.moves.push(drawn.clone());
        Ok(drawn)
    }

    /// Every line drawn so far, in order.
    pub fn moves(&self) -> &[Drawn] {
        &self.moves
    }

    pub fn owner(&self, b: BoxAt) -> Option<Side> {
        (b.col < self.n && b.row < self.n).then(|| self.owners[self.owner_slot(b)]).flatten()
    }

    /// The lines not drawn yet: row by row from the top, left to right, across before down.
    pub fn open_lines(&self) -> Vec<Line> {
        let mut open = Vec::new();
        for row in 0..=self.n {
            for col in 0..self.n {
                open.push(Line { from: Dot { col, row }, down: false });
            }
            if row < self.n {
                for col in 0..=self.n {
                    open.push(Line { from: Dot { col, row }, down: true });
                }
            }
        }
        open.retain(|l| !self.is_drawn(*l));
        open
    }

    pub fn score(&self, side: Side) -> u8 {
        self.owners.iter().filter(|o| **o == Some(side)).count() as u8
    }

    pub fn outcome(&self) -> Option<Outcome> {
        if let Some(side) = self.resigned {
            return Some(Outcome::Resigned(side));
        }
        if self.owners.iter().any(Option::is_none) {
            return None;
        }
        let (a, b) = (self.score(Side::First), self.score(Side::Second));
        Some(match a.cmp(&b) {
            std::cmp::Ordering::Greater => Outcome::Won(Side::First),
            std::cmp::Ordering::Less => Outcome::Won(Side::Second),
            std::cmp::Ordering::Equal => Outcome::Draw,
        })
    }

    /// Takes the last line back, and the boxes it closed.
    pub fn undo(&mut self) -> Option<Drawn> {
        let drawn = self.moves.pop()?;
        self.set(drawn.line, false);
        for b in &drawn.boxes {
            let i = self.owner_slot(*b);
            self.owners[i] = None;
        }
        self.turn = drawn.side;
        Some(drawn)
    }

    pub fn resign(&mut self, side: Side) {
        if self.outcome().is_none() {
            self.resigned = Some(side);
        }
    }
}
