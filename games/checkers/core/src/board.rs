//! The board, its squares and pieces, and the moves a side may make.

use std::fmt;

use crate::game::Rules;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    White = 0,
    Black = 1,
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

    /// The way its men go: up the ranks for White, down for Black.
    pub fn forward(self) -> i8 {
        match self {
            Side::White => 1,
            Side::Black => -1,
        }
    }

    /// The row where its men are crowned.
    pub fn last_rank(self) -> u8 {
        match self {
            Side::White => 7,
            Side::Black => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub side: Side,
    pub king: bool,
}

impl Piece {
    pub fn man(side: Side) -> Piece {
        Piece { side, king: false }
    }

    pub fn king(side: Side) -> Piece {
        Piece { side, king: true }
    }
}

/// A square, `file + 8 * rank`; a1 is 0, h8 is 63.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Square(pub u8);

impl Square {
    pub fn new(file: u8, rank: u8) -> Square {
        debug_assert!(file < 8 && rank < 8);
        Square(rank * 8 + file)
    }

    pub fn file(self) -> u8 {
        self.0 % 8
    }

    pub fn rank(self) -> u8 {
        self.0 / 8
    }

    /// The pieces stand on the dark squares only; a1 is dark.
    pub fn is_dark(self) -> bool {
        (self.file() + self.rank()) % 2 == 0
    }

    /// The square `by` steps away along a diagonal, if it is on the board.
    pub fn step(self, (df, dr): (i8, i8), by: i8) -> Option<Square> {
        let f = self.file() as i8 + df * by;
        let r = self.rank() as i8 + dr * by;
        ((0..8).contains(&f) && (0..8).contains(&r)).then(|| Square::new(f as u8, r as u8))
    }

    /// Reads `c3` (any case).
    pub fn parse(text: &str) -> Option<Square> {
        let mut chars = text.trim().chars();
        let file = chars.next()?.to_ascii_lowercase();
        let rank = chars.next()?;
        if chars.next().is_some() || !('a'..='h').contains(&file) || !('1'..='8').contains(&rank) {
            return None;
        }
        Some(Square::new(file as u8 - b'a', rank as u8 - b'1'))
    }

    /// The 32 dark squares, from a1 up to h8.
    pub fn dark() -> impl Iterator<Item = Square> {
        (0..64u8).map(Square).filter(|s| s.is_dark())
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", (b'a' + self.file()) as char, self.rank() + 1)
    }
}

pub const DIAGONALS: [(i8, i8); 4] = [(1, 1), (-1, 1), (1, -1), (-1, -1)];

/// A move: the squares the piece passes through (from, every landing), the pieces it takes
/// (in the order taken), and whether it ends crowned.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Move {
    pub path: Vec<Square>,
    pub taken: Vec<Square>,
    pub crowns: bool,
}

impl Move {
    pub fn from(&self) -> Square {
        self.path[0]
    }

    pub fn to(&self) -> Square {
        *self.path.last().expect("a move has a path")
    }

    pub fn is_capture(&self) -> bool {
        !self.taken.is_empty()
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joint = if self.is_capture() { "x" } else { "-" };
        let names: Vec<String> = self.path.iter().map(Square::to_string).collect();
        write!(f, "{}", names.join(joint))
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    squares: [Option<Piece>; 64],
}

impl Board {
    /// Twelve men a side on the dark squares of their first three rows.
    pub fn start() -> Board {
        let mut board = Board::empty();
        for sq in Square::dark() {
            match sq.rank() {
                0..=2 => board.put(sq, Some(Piece::man(Side::White))),
                5..=7 => board.put(sq, Some(Piece::man(Side::Black))),
                _ => {}
            }
        }
        board
    }

    pub fn empty() -> Board {
        Board { squares: [None; 64] }
    }

    pub fn at(&self, sq: Square) -> Option<Piece> {
        self.squares[sq.0 as usize]
    }

    pub fn put(&mut self, sq: Square, piece: Option<Piece>) {
        self.squares[sq.0 as usize] = piece;
    }

    /// Every piece with its square, from a1 up.
    pub fn pieces(&self) -> impl Iterator<Item = (Square, Piece)> + '_ {
        Square::dark().filter_map(|sq| self.at(sq).map(|p| (sq, p)))
    }

    /// How many men and kings a side has.
    pub fn count(&self, side: Side) -> (u8, u8) {
        self.pieces().filter(|(_, p)| p.side == side).fold((0, 0), |(m, k), (_, p)| {
            if p.king { (m, k + 1) } else { (m + 1, k) }
        })
    }

    /// Plays a move: the piece goes to its last square (crowned if it is), and the pieces it
    /// took leave the board.
    pub fn apply(&mut self, mv: &Move) {
        let mut piece = self.at(mv.from()).expect("a move starts on a piece");
        self.put(mv.from(), None);
        for &sq in &mv.taken {
            self.put(sq, None);
        }
        if mv.crowns {
            piece.king = true;
        }
        self.put(mv.to(), Some(piece));
    }

    /// Every move the side may make: the captures if there are any, else the plain moves.
    pub fn moves(&self, side: Side, rules: Rules) -> Vec<Move> {
        let mut captures = Vec::new();
        for (sq, piece) in self.pieces().filter(|(_, p)| p.side == side) {
            let mut path = vec![sq];
            let mut taken = Vec::new();
            self.captures_from(sq, piece, sq, rules, &mut path, &mut taken, &mut captures);
        }
        if !captures.is_empty() {
            return captures;
        }
        let mut out = Vec::new();
        for (sq, piece) in self.pieces().filter(|(_, p)| p.side == side) {
            for dir in DIAGONALS {
                if !piece.king && dir.1 != side.forward() {
                    continue;
                }
                let reach = if piece.king && rules == Rules::Flying { 7 } else { 1 };
                for by in 1..=reach {
                    match sq.step(dir, by) {
                        Some(to) if self.at(to).is_none() => out.push(Move {
                            path: vec![sq, to],
                            taken: Vec::new(),
                            crowns: !piece.king && to.rank() == side.last_rank(),
                        }),
                        _ => break,
                    }
                }
            }
        }
        out
    }

    /// Follows every capture of `piece` (now on `at`, having started on `start`), adding each
    /// finished one to `out`. A capture is finished when nothing more can be taken.
    #[allow(clippy::too_many_arguments)]
    fn captures_from(
        &self,
        at: Square,
        piece: Piece,
        start: Square,
        rules: Rules,
        path: &mut Vec<Square>,
        taken: &mut Vec<Square>,
        out: &mut Vec<Move>,
    ) {
        // Empty for this capture: the start (the piece has left it) and any empty square.
        let free = |sq: Square| sq == start || self.at(sq).is_none();
        let mut jumps: Vec<(Square, Vec<Square>)> = Vec::new();
        for dir in DIAGONALS {
            if !piece.king && rules == Rules::English && dir.1 != piece.side.forward() {
                continue;
            }
            let flying = piece.king && rules == Rules::Flying;
            // The first piece along the way: one square off for a man or a short king.
            let mut by = 1;
            let over = loop {
                let Some(sq) = at.step(dir, by) else { break None };
                if free(sq) && flying {
                    by += 1;
                    continue;
                }
                break (!free(sq)).then_some((sq, by));
            };
            let Some((over, by)) = over else { continue };
            let theirs = self.at(over).is_some_and(|p| p.side != piece.side);
            if !theirs || taken.contains(&over) {
                continue;
            }
            let mut landings = Vec::new();
            let mut beyond = by + 1;
            while let Some(sq) = at.step(dir, beyond) {
                if !free(sq) {
                    break;
                }
                landings.push(sq);
                if !flying {
                    break;
                }
                beyond += 1;
            }
            if !landings.is_empty() {
                jumps.push((over, landings));
            }
        }
        if jumps.is_empty() {
            if !taken.is_empty() {
                let mut mv = Move {
                    path: path.clone(),
                    taken: taken.clone(),
                    crowns: false,
                };
                mv.crowns = finish(piece, start, &mv);
                out.push(mv);
            }
            return;
        }
        for (over, landings) in jumps {
            taken.push(over);
            // Of the landings past a piece, those from which the capture goes on must be
            // chosen when there are any.
            let mut going_on = Vec::new();
            for &land in &landings {
                let crowned = crowned_on(piece, land);
                if crowned && rules == Rules::English {
                    continue;
                }
                let next = if crowned { Piece::king(piece.side) } else { piece };
                if self.can_take_from(land, next, start, rules, taken) {
                    going_on.push(land);
                }
            }
            let chosen: Vec<Square> = if going_on.is_empty() { landings } else { going_on };
            for land in chosen {
                path.push(land);
                let crowned = crowned_on(piece, land);
                if crowned && rules == Rules::English {
                    // Crowned: the move ends here.
                    out.push(Move {
                        path: path.clone(),
                        taken: taken.clone(),
                        crowns: true,
                    });
                } else {
                    let next = if crowned { Piece::king(piece.side) } else { piece };
                    let before = out.len();
                    self.captures_from(land, next, start, rules, path, taken, out);
                    // A man crowned on the way is a king at the end.
                    if crowned {
                        for mv in &mut out[before..] {
                            mv.crowns = true;
                        }
                    }
                }
                path.pop();
            }
            taken.pop();
        }
    }

    /// Whether `piece` on `at` could take anything more.
    fn can_take_from(&self, at: Square, piece: Piece, start: Square, rules: Rules, taken: &[Square]) -> bool {
        let mut path = vec![at];
        let mut taken = taken.to_vec();
        let mut out = Vec::new();
        let before = taken.len();
        self.captures_from(at, piece, start, rules, &mut path, &mut taken, &mut out);
        out.iter().any(|mv| mv.taken.len() > before)
    }

    /// The board as eight rows of text, Black's side on top: `w` and `b` men, `W` and `B`
    /// kings, `.` an empty dark square, a space a light one.
    pub fn ascii(&self) -> String {
        let mut out = String::new();
        for rank in (0..8).rev() {
            out.push_str(&format!("{} ", rank + 1));
            for file in 0..8 {
                let sq = Square::new(file, rank);
                out.push(match (sq.is_dark(), self.at(sq)) {
                    (false, _) => ' ',
                    (true, None) => '.',
                    (true, Some(p)) => match (p.side, p.king) {
                        (Side::White, false) => 'w',
                        (Side::White, true) => 'W',
                        (Side::Black, false) => 'b',
                        (Side::Black, true) => 'B',
                    },
                });
                out.push(' ');
            }
            out.push('\n');
        }
        out.push_str("  a b c d e f g h\n");
        out
    }
}

/// Whether a man landing on `land` reaches its last row.
fn crowned_on(piece: Piece, land: Square) -> bool {
    !piece.king && land.rank() == piece.side.last_rank()
}

/// Whether a finished capture ends with the piece crowned: a man that ends on its last row.
/// (A man crowned earlier on its way is marked by the caller.)
fn finish(piece: Piece, _start: Square, mv: &Move) -> bool {
    crowned_on(piece, mv.to())
}
