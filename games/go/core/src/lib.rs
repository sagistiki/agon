//! Go: the rules, as Agon plays them (Chinese rules). Black and White take turns placing a
//! stone on an empty point of a 9, 13 or 19 line board; a chain of stones joined along the
//! lines is taken off when it has no liberty left. A move may not leave its own chain without
//! a liberty unless it captures (no suicide), and may not bring back any earlier whole-board
//! position (positional superko). Two passes in a row end play and open the count: the stones
//! both sides agree are dead come off, and each side scores its stones plus the empty points
//! only it surrounds (area scoring), White adding the komi.
//!
//! Points are named as on every Go board and in GTP: a column letter, A to T without I, and a
//! row number from 1 at the bottom: `D4`, `Q16`. Moves are a point or `pass`.

/// The ownership estimate from playouts and the count's proposal.
pub mod estimate;
/// Benson's unconditional life.
pub mod life;
/// The game in SGF, written and read back.
pub mod sgf;

use std::collections::BTreeSet;
use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

/// The column letters, A to T without I.
pub const LETTERS: &[u8; 19] = b"ABCDEFGHJKLMNOPQRST";

/// Komi without a handicap, and with one.
pub const KOMI: f32 = 7.5;
pub const KOMI_HANDICAP: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Stone {
    Black,
    White,
}

impl Stone {
    /// The other colour.
    pub fn other(self) -> Stone {
        match self {
            Stone::Black => Stone::White,
            Stone::White => Stone::Black,
        }
    }

    /// "black" or "white".
    pub fn name(self) -> &'static str {
        match self {
            Stone::Black => "black",
            Stone::White => "white",
        }
    }

    /// "Black" or "White".
    pub fn title(self) -> &'static str {
        match self {
            Stone::Black => "Black",
            Stone::White => "White",
        }
    }

    /// 0 for Black, 1 for White.
    pub fn index(self) -> usize {
        match self {
            Stone::Black => 0,
            Stone::White => 1,
        }
    }

    /// `X` or `O`, as the board is written in words.
    pub fn letter(self) -> char {
        match self {
            Stone::Black => 'X',
            Stone::White => 'O',
        }
    }

    /// `B` or `W`, as in SGF and in a result.
    pub fn short(self) -> char {
        match self {
            Stone::Black => 'B',
            Stone::White => 'W',
        }
    }
}

/// A point: column 0 is `A`, row 0 is `1` (the bottom row).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Point {
    pub col: u8,
    pub row: u8,
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let letter = LETTERS.get(usize::from(self.col)).map_or('?', |l| *l as char);
        write!(f, "{letter}{}", self.row + 1)
    }
}

impl Point {
    /// A point as written, on a board of `n`: capitals and spaces are forgiven (`d 4`).
    pub fn parse(text: &str, n: u8) -> Result<Point, String> {
        let t: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
        let size = usize::from(n.clamp(1, 19));
        let last = LETTERS[size - 1] as char;
        let how = format!("a point is a column A to {last} (there is no I) and a row 1 to {n}, like D4");
        let mut chars = t.chars();
        let Some(letter) = chars.next() else {
            return Err(how);
        };
        if letter == 'I' {
            return Err(format!("there is no column I on a Go board: the columns run A to H and then J to {last}, so {how}"));
        }
        let Some(col) = LETTERS[..size].iter().position(|l| *l as char == letter) else {
            return Err(format!("'{}' is not a point: {how}", text.trim()));
        };
        let row: u8 = chars.as_str().parse().map_err(|_| format!("'{}' is not a point: {how}", text.trim()))?;
        if row == 0 || row > n {
            return Err(format!("'{}' is not a point: {how}", text.trim()));
        }
        Ok(Point { col: col as u8, row: row - 1 })
    }

    /// The points joined to this one along the lines, on a board of `n`.
    pub fn neighbours(self, n: u8) -> Vec<Point> {
        let (c, r) = (i16::from(self.col), i16::from(self.row));
        [(c - 1, r), (c + 1, r), (c, r - 1), (c, r + 1)]
            .into_iter()
            .filter(|(c, r)| (0..i16::from(n)).contains(c) && (0..i16::from(n)).contains(r))
            .map(|(c, r)| Point { col: c as u8, row: r as u8 })
            .collect()
    }

    /// The point in SGF: column then row, each a letter from `a`, rows counted from the top.
    pub fn sgf(self, n: u8) -> String {
        format!("{}{}", (b'a' + self.col) as char, (b'a' + (n - 1 - self.row)) as char)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Move {
    Play(Point),
    Pass,
}

impl Move {
    /// A point as written, or `pass` (any case).
    pub fn parse(text: &str, n: u8) -> Result<Move, String> {
        if text.trim().eq_ignore_ascii_case("pass") {
            return Ok(Move::Pass);
        }
        Point::parse(text, n).map(Move::Play)
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Play(p) => p.fmt(f),
            Move::Pass => f.write_str("pass"),
        }
    }
}

/// The star points (hoshi) of a board of `n`: five on 9, nine on 13 and 19.
pub fn star_points(n: u8) -> Vec<Point> {
    let lines: &[u8] = match n {
        9 => &[2, 6],
        13 => &[3, 6, 9],
        19 => &[3, 9, 15],
        _ => &[],
    };
    let mut out: Vec<Point> = lines.iter().flat_map(|c| lines.iter().map(move |r| Point { col: *c, row: *r })).collect();
    if n == 9 {
        out.push(Point { col: 4, row: 4 });
    }
    out
}

/// Where `h` handicap stones stand (2 to 9), as GTP places them: the corners first, then the
/// middle for an odd number, then the sides.
pub fn handicap_points(n: u8, h: u8) -> Vec<Point> {
    let lo = if n < 13 { 2 } else { 3 };
    let (hi, mid) = (n - 1 - lo, (n - 1) / 2);
    let at = |col: u8, row: u8| Point { col, row };
    let mut out = Vec::new();
    if h >= 2 {
        out.extend([at(lo, lo), at(hi, hi)]);
    }
    if h >= 3 {
        out.push(at(lo, hi));
    }
    if h >= 4 {
        out.push(at(hi, lo));
    }
    if h >= 6 {
        out.extend([at(lo, mid), at(hi, mid)]);
    }
    if h >= 8 {
        out.extend([at(mid, lo), at(mid, hi)]);
    }
    if h >= 5 && h % 2 == 1 {
        out.push(at(mid, mid));
    }
    out
}

/// A chain: stones of one colour joined along the lines, and its liberties.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub colour: Stone,
    /// Its stones, from the bottom row up, left to right.
    pub stones: Vec<Point>,
    pub liberties: Vec<Point>,
}

/// The stones on the board.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    n: u8,
    cells: Vec<Option<Stone>>,
}

/// One random number for each point and colour, for hashing positions.
fn zobrist() -> &'static [u64; 722] {
    static TABLE: OnceLock<[u64; 722]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut table = [0u64; 722];
        for slot in table.iter_mut() {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            *slot = z ^ (z >> 31);
        }
        table
    })
}

impl Board {
    /// An empty board of `n` by `n`.
    pub fn new(n: u8) -> Board {
        Board { n, cells: vec![None; usize::from(n) * usize::from(n)] }
    }

    pub fn n(&self) -> u8 {
        self.n
    }

    fn slot(&self, p: Point) -> usize {
        usize::from(p.row) * usize::from(self.n) + usize::from(p.col)
    }

    /// Whether `p` lies on this board.
    pub fn contains(&self, p: Point) -> bool {
        p.col < self.n && p.row < self.n
    }

    /// The stone on `p`, if any.
    pub fn at(&self, p: Point) -> Option<Stone> {
        if self.contains(p) { self.cells[self.slot(p)] } else { None }
    }

    /// Puts a stone on `p` or clears it, with no rules applied.
    pub fn set(&mut self, p: Point, stone: Option<Stone>) {
        if self.contains(p) {
            let i = self.slot(p);
            self.cells[i] = stone;
        }
    }

    /// Every point, from the bottom row up, left to right.
    pub fn points(&self) -> impl Iterator<Item = Point> + use<> {
        let n = self.n;
        (0..n).flat_map(move |row| (0..n).map(move |col| Point { col, row }))
    }

    /// How many stones of `colour` stand on the board.
    pub fn count(&self, colour: Stone) -> usize {
        self.cells.iter().filter(|c| **c == Some(colour)).count()
    }

    /// The chain the stone on `p` belongs to; None on an empty point.
    pub fn chain(&self, p: Point) -> Option<Chain> {
        let colour = self.at(p)?;
        let mut seen = vec![false; self.cells.len()];
        let mut liberty = vec![false; self.cells.len()];
        let mut stones = Vec::new();
        let mut liberties = Vec::new();
        let mut stack = vec![p];
        seen[self.slot(p)] = true;
        while let Some(at) = stack.pop() {
            stones.push(at);
            for next in at.neighbours(self.n) {
                let i = self.slot(next);
                match self.cells[i] {
                    Some(c) if c == colour && !seen[i] => {
                        seen[i] = true;
                        stack.push(next);
                    }
                    None if !liberty[i] => {
                        liberty[i] = true;
                        liberties.push(next);
                    }
                    _ => {}
                }
            }
        }
        let order = |a: &Point| (a.row, a.col);
        stones.sort_by_key(order);
        liberties.sort_by_key(order);
        Some(Chain { colour, stones, liberties })
    }

    /// Every chain on the board, each once.
    pub fn chains(&self) -> Vec<Chain> {
        let mut done = vec![false; self.cells.len()];
        let mut out = Vec::new();
        for p in self.points() {
            if done[self.slot(p)] {
                continue;
            }
            if let Some(chain) = self.chain(p) {
                for s in &chain.stones {
                    done[self.slot(*s)] = true;
                }
                out.push(chain);
            }
        }
        out
    }

    /// The position's hash (Zobrist): equal positions hash alike.
    pub fn hash(&self) -> u64 {
        let table = zobrist();
        let mut h = 0u64;
        for p in self.points() {
            if let Some(s) = self.at(p) {
                h ^= table[(usize::from(p.row) * 19 + usize::from(p.col)) * 2 + s.index()];
            }
        }
        h
    }

    /// Places a stone of `colour` on `p` and takes off the chains it leaves without a liberty.
    /// Refuses a taken point and suicide, changing nothing; repetition is the game's to judge.
    pub fn place(&mut self, colour: Stone, p: Point) -> Result<Vec<Point>, String> {
        if !self.contains(p) {
            return Err(format!("{p} is not on the board"));
        }
        if self.at(p).is_some() {
            return Err(format!("{p} is taken: a stone stands there already"));
        }
        self.set(p, Some(colour));
        let mut captured: Vec<Point> = Vec::new();
        for next in p.neighbours(self.n) {
            if self.at(next) != Some(colour.other()) || captured.contains(&next) {
                continue;
            }
            if let Some(chain) = self.chain(next)
                && chain.liberties.is_empty()
            {
                for s in &chain.stones {
                    self.set(*s, None);
                }
                captured.extend(chain.stones);
            }
        }
        if self.chain(p).is_some_and(|c| c.liberties.is_empty()) {
            self.set(p, None);
            return Err(format!("{p} would leave your stones there with no liberty and takes nothing: suicide is not allowed"));
        }
        captured.sort_by_key(|a| (a.row, a.col));
        Ok(captured)
    }
}

/// A move as it was played: the stones it took off, if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Played {
    pub colour: Stone,
    pub mv: Move,
    pub captured: Vec<Point>,
}

/// The count after two passes: which stones are marked dead, and who has accepted the marking.
#[derive(Clone, Debug, PartialEq)]
pub struct Count {
    /// Every stone marked dead.
    pub dead: BTreeSet<Point>,
    /// What the program proposed when the count opened.
    pub proposed: BTreeSet<Point>,
    /// Stones of chains that live unconditionally (Benson): they cannot be marked dead.
    pub alive: BTreeSet<Point>,
    /// Whether Black, then White, accepted this marking.
    pub accepted: [bool; 2],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    /// Counted and agreed: the winner, and by how many points (always a half or more).
    Counted { winner: Stone, by: f32 },
    /// The colour named gave up.
    Resigned(Stone),
}

/// A margin as Go writes it: `6.5`.
pub fn fmt_margin(by: f32) -> String {
    format!("{by:.1}")
}

/// The board counted by area: each side's stones plus the empty points only it surrounds.
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    n: u8,
    area: [u32; 2],
    pub komi: f32,
    owner: Vec<Option<Stone>>,
}

impl Score {
    /// Counts `board` with the stones in `dead` taken off.
    pub fn of(board: &Board, dead: &BTreeSet<Point>, komi: f32) -> Score {
        let n = board.n();
        let size = usize::from(n) * usize::from(n);
        let slot = |p: Point| usize::from(p.row) * usize::from(n) + usize::from(p.col);
        let live = |p: Point| board.at(p).filter(|_| !dead.contains(&p));
        let mut owner: Vec<Option<Stone>> = vec![None; size];
        let mut seen = vec![false; size];
        for p in board.points() {
            if let Some(s) = live(p) {
                owner[slot(p)] = Some(s);
                continue;
            }
            if seen[slot(p)] {
                continue;
            }
            // A region of points without a living stone, and the colours along its border.
            let mut region = Vec::new();
            let mut stack = vec![p];
            seen[slot(p)] = true;
            let (mut black, mut white) = (false, false);
            while let Some(at) = stack.pop() {
                region.push(at);
                for next in at.neighbours(n) {
                    match live(next) {
                        Some(Stone::Black) => black = true,
                        Some(Stone::White) => white = true,
                        None if !seen[slot(next)] => {
                            seen[slot(next)] = true;
                            stack.push(next);
                        }
                        None => {}
                    }
                }
            }
            let to = match (black, white) {
                (true, false) => Some(Stone::Black),
                (false, true) => Some(Stone::White),
                _ => None,
            };
            for at in region {
                owner[slot(at)] = to;
            }
        }
        let area = [Stone::Black, Stone::White].map(|s| owner.iter().filter(|o| **o == Some(s)).count() as u32);
        Score { n, area, komi, owner }
    }

    /// A side's stones and surrounded points.
    pub fn area(&self, colour: Stone) -> u32 {
        self.area[colour.index()]
    }

    /// A side's points: its area, and the komi for White.
    pub fn total(&self, colour: Stone) -> f32 {
        self.area(colour) as f32 + if colour == Stone::White { self.komi } else { 0.0 }
    }

    /// Whose the point is: its living stone's, or the one side's that surrounds it; None for
    /// a point both sides border (dame, seki).
    pub fn owner(&self, p: Point) -> Option<Stone> {
        if p.col >= self.n || p.row >= self.n {
            return None;
        }
        self.owner[usize::from(p.row) * usize::from(self.n) + usize::from(p.col)]
    }

    /// The side with more points (komi included).
    pub fn winner(&self) -> Stone {
        if self.total(Stone::Black) > self.total(Stone::White) { Stone::Black } else { Stone::White }
    }

    /// By how many points the winner leads.
    pub fn margin(&self) -> f32 {
        (self.total(Stone::Black) - self.total(Stone::White)).abs()
    }

    /// `B+3.5` or `W+6.5`.
    pub fn result(&self) -> String {
        format!("{}+{}", self.winner().short(), fmt_margin(self.margin()))
    }
}

/// How many playouts the count's estimate runs on a board of `n`, and its time limit.
pub fn playouts(n: u8) -> u32 {
    match n {
        19 => 200,
        13 => 300,
        _ => 400,
    }
}

/// The longest the count's estimate may take.
pub const ESTIMATE_BUDGET: Duration = Duration::from_millis(1500);

#[derive(Clone, Debug)]
pub struct Game {
    n: u8,
    handicap: u8,
    komi: f32,
    first: Stone,
    board: Board,
    moves: Vec<Played>,
    /// Every position so far with its hash: the starting one, then one after each move.
    seen: Vec<(u64, Board)>,
    captures: [u32; 2],
    count: Option<Count>,
    /// How many moves had been played each time play resumed after a count.
    resumed: Vec<usize>,
    outcome: Option<Outcome>,
}

impl Game {
    /// A board of `n` (9, 13 or 19) with `handicap` black stones on the star points (0, or 2
    /// to 9). Black moves first, or White when there is a handicap; komi 7.5, or 0.5.
    pub fn new(n: u8, handicap: u8) -> Result<Game, String> {
        if ![9, 13, 19].contains(&n) {
            return Err(format!("a board is 9, 13 or 19 lines a side, not {n}"));
        }
        if handicap == 1 || handicap > 9 {
            return Err(format!("a handicap is 2 to 9 stones (or none), not {handicap}"));
        }
        let mut board = Board::new(n);
        for p in handicap_points(n, handicap) {
            board.set(p, Some(Stone::Black));
        }
        let (first, komi) = if handicap >= 2 { (Stone::White, KOMI_HANDICAP) } else { (Stone::Black, KOMI) };
        Ok(Game::start(n, handicap, komi, first, board))
    }

    fn start(n: u8, handicap: u8, komi: f32, first: Stone, board: Board) -> Game {
        Game {
            n,
            handicap,
            komi,
            first,
            seen: vec![(board.hash(), board.clone())],
            board,
            moves: Vec::new(),
            captures: [0, 0],
            count: None,
            resumed: Vec::new(),
            outcome: None,
        }
    }

    /// A position drawn as rows of `X` (Black), `O` (White) and `.` or `+` (empty), the top
    /// row first; `to_move` moves next, komi 7.5. For tests and set positions.
    pub fn from_rows(rows: &[&str], to_move: Stone) -> Result<Game, String> {
        let n = rows.len();
        if ![9, 13, 19].contains(&n) {
            return Err(format!("a board is 9, 13 or 19 rows, not {n}"));
        }
        let mut board = Board::new(n as u8);
        for (i, line) in rows.iter().enumerate() {
            let cells: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
            if cells.len() != n {
                return Err(format!("row {} has {} points, not {n}", n - i, cells.len()));
            }
            for (col, c) in cells.into_iter().enumerate() {
                let p = Point { col: col as u8, row: (n - 1 - i) as u8 };
                board.set(
                    p,
                    match c {
                        'X' | 'x' | 'B' => Some(Stone::Black),
                        'O' | 'o' | 'W' => Some(Stone::White),
                        '.' | '+' => None,
                        other => return Err(format!("'{other}' is not a stone")),
                    },
                );
            }
        }
        if board.chains().iter().any(|c| c.liberties.is_empty()) {
            return Err("a chain on that board has no liberty".to_owned());
        }
        Ok(Game::start(n as u8, 0, KOMI, to_move, board))
    }

    pub fn n(&self) -> u8 {
        self.n
    }

    /// How many handicap stones Black began with (0 for none).
    pub fn handicap(&self) -> u8 {
        self.handicap
    }

    /// The points White adds: 7.5, or 0.5 with a handicap.
    pub fn komi(&self) -> f32 {
        self.komi
    }

    /// Who moved first: Black, or White after a handicap.
    pub fn first(&self) -> Stone {
        self.first
    }

    /// The stones as they stand.
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// The stone on `p`, if any.
    pub fn stone(&self, p: Point) -> Option<Stone> {
        self.board.at(p)
    }

    /// Every move so far, passes included.
    pub fn moves(&self) -> &[Played] {
        &self.moves
    }

    /// How many stones `colour` has taken.
    pub fn captures(&self, colour: Stone) -> u32 {
        self.captures[colour.index()]
    }

    /// Whose move it would be in play, whatever the phase.
    pub fn to_move(&self) -> Stone {
        if self.moves.len().is_multiple_of(2) { self.first } else { self.first.other() }
    }

    /// Whose move it is; None during the count and once the game is over.
    pub fn turn(&self) -> Option<Stone> {
        (self.outcome.is_none() && self.count.is_none()).then(|| self.to_move())
    }

    /// The last stone placed, when the last move placed one.
    pub fn last(&self) -> Option<Point> {
        match self.moves.last()?.mv {
            Move::Play(p) => Some(p),
            Move::Pass => None,
        }
    }

    /// Passes in a row at the end, since play last resumed.
    pub fn passes(&self) -> usize {
        let since = self.resumed.last().copied().unwrap_or(0).min(self.moves.len());
        self.moves[since..].iter().rev().take_while(|m| m.mv == Move::Pass).count()
    }

    /// The board `colour` would leave by playing on `p`, and the stones it would take; Err
    /// says why the move is not allowed.
    fn try_play(&self, colour: Stone, p: Point) -> Result<(Board, Vec<Point>), String> {
        let mut board = self.board.clone();
        let captured = board.place(colour, p)?;
        let hash = board.hash();
        if let Some(i) = self.seen.iter().position(|(h, b)| *h == hash && *b == board) {
            let at_once = i + 2 == self.seen.len();
            return Err(if at_once {
                format!("{p} would take the ko straight back and repeat the position: play elsewhere first")
            } else {
                format!("{p} would repeat an earlier position of the whole board, which positional superko forbids")
            });
        }
        Ok((board, captured))
    }

    /// Whether `colour` may play on `p` now (in play, on its turn or not); Err says why not.
    pub fn legal(&self, colour: Stone, p: Point) -> Result<(), String> {
        self.try_play(colour, p).map(|_| ())
    }

    /// Every point `colour` may play on now.
    pub fn legal_points(&self, colour: Stone) -> Vec<Point> {
        self.board.points().filter(|p| self.board.at(*p).is_none() && self.try_play(colour, *p).is_ok()).collect()
    }

    /// The point the side to move may not take back at once (a ko just taken), if any.
    pub fn ko(&self) -> Option<Point> {
        let last = self.moves.last()?;
        if self.turn().is_none() || !matches!(last.mv, Move::Play(_)) || last.captured.len() != 1 {
            return None;
        }
        let at = last.captured[0];
        self.try_play(self.to_move(), at).is_err().then_some(at)
    }

    /// The chains with a single liberty, Black's first.
    pub fn atari(&self) -> Vec<Chain> {
        let mut out: Vec<Chain> = self.board.chains().into_iter().filter(|c| c.liberties.len() == 1).collect();
        out.sort_by_key(|c| c.colour);
        out
    }

    /// Plays `mv` for `colour`. A second pass in a row opens the count.
    pub fn play(&mut self, colour: Stone, mv: Move) -> Result<(), String> {
        if self.outcome.is_some() {
            return Err("the game is over".to_owned());
        }
        if self.count.is_some() {
            return Err("play has stopped for the count: mark stones dead or alive, accept the count, or resume to play on".to_owned());
        }
        if colour != self.to_move() {
            return Err("it is not your turn".to_owned());
        }
        match mv {
            Move::Pass => {
                self.moves.push(Played { colour, mv, captured: Vec::new() });
                self.seen.push((self.board.hash(), self.board.clone()));
                if self.passes() >= 2 {
                    self.open_count();
                }
            }
            Move::Play(p) => {
                let (board, captured) = self.try_play(colour, p)?;
                self.board = board;
                self.captures[colour.index()] += captured.len() as u32;
                self.moves.push(Played { colour, mv, captured });
                self.seen.push((self.board.hash(), self.board.clone()));
            }
        }
        Ok(())
    }

    /// Opens the count with the program's proposal: chains the playouts mostly give to the
    /// other side are marked dead, never one that lives unconditionally.
    fn open_count(&mut self) {
        let own = estimate::estimate(&self.board, self.to_move(), None, playouts(self.n), self.board.hash(), ESTIMATE_BUDGET);
        let proposed = estimate::propose(&self.board, &own);
        let mut alive = life::pass_alive(&self.board, Stone::Black);
        alive.extend(life::pass_alive(&self.board, Stone::White));
        self.count = Some(Count { dead: proposed.clone(), proposed, alive, accepted: [false, false] });
    }

    /// The count while it is open.
    pub fn counting(&self) -> Option<&Count> {
        self.count.as_ref().filter(|_| self.outcome.is_none())
    }

    /// The count, open or agreed.
    pub fn count(&self) -> Option<&Count> {
        self.count.as_ref()
    }

    /// Marks the chain on `p` dead or alive; a change asks both sides to accept again. The
    /// stones it marked.
    pub fn mark(&mut self, p: Point, dead: bool) -> Result<Vec<Point>, String> {
        if self.outcome.is_some() {
            return Err("the game is over".to_owned());
        }
        let Some(count) = self.count.as_mut() else {
            return Err("there is no count now: stones are marked dead or alive once both players pass".to_owned());
        };
        let Some(chain) = self.board.chain(p) else {
            return Err(format!("{p} has no stone on it: name a stone of the chain to mark"));
        };
        if dead && chain.stones.iter().any(|s| count.alive.contains(s)) {
            return Err(format!("the chain at {p} lives unconditionally (two eyes no one can fill), so it cannot be marked dead"));
        }
        let mut changed = false;
        for s in &chain.stones {
            changed |= if dead { count.dead.insert(*s) } else { count.dead.remove(s) };
        }
        if changed {
            count.accepted = [false, false];
        }
        Ok(chain.stones)
    }

    /// Marks the chain on `p` the other way; whether it is now dead.
    pub fn toggle(&mut self, p: Point) -> Result<bool, String> {
        let dead = !self.count.as_ref().is_some_and(|c| c.dead.contains(&p));
        self.mark(p, dead).map(|_| dead)
    }

    /// `colour` accepts the marking; true when both have, and the game is over.
    pub fn accept(&mut self, colour: Stone) -> Result<bool, String> {
        if self.outcome.is_some() {
            return Err("the game is over".to_owned());
        }
        let Some(count) = self.count.as_mut() else {
            return Err("there is no count to accept: it opens once both players pass".to_owned());
        };
        count.accepted[colour.index()] = true;
        if count.accepted == [true, true] {
            let score = self.score();
            self.outcome = Some(Outcome::Counted { winner: score.winner(), by: score.margin() });
            return Ok(true);
        }
        Ok(false)
    }

    /// Leaves the count and plays on: the side that did not pass last moves.
    pub fn resume(&mut self) -> Result<(), String> {
        if self.outcome.is_some() {
            return Err("the game is over".to_owned());
        }
        if self.count.take().is_none() {
            return Err("play has not stopped: there is nothing to resume".to_owned());
        }
        self.resumed.push(self.moves.len());
        Ok(())
    }

    /// How many moves had been played each time play resumed after a count.
    pub fn resumed(&self) -> &[usize] {
        &self.resumed
    }

    /// The board counted with the stones marked dead (none outside the count).
    pub fn score(&self) -> Score {
        let none = BTreeSet::new();
        Score::of(&self.board, self.count.as_ref().map_or(&none, |c| &c.dead), self.komi)
    }

    /// How the game ended, once it has.
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// The result as Go writes it: `B+3.5`, `W+R`; `*` while the game goes on.
    pub fn result(&self) -> String {
        match self.outcome {
            Some(Outcome::Counted { winner, by }) => format!("{}+{}", winner.short(), fmt_margin(by)),
            Some(Outcome::Resigned(c)) => format!("{}+R", c.other().short()),
            None => "*".to_owned(),
        }
    }

    /// Takes the last move back (and the count it opened, or the result).
    pub fn undo(&mut self) -> Option<(Stone, Move)> {
        let played = self.moves.pop()?;
        self.seen.pop();
        self.board = self.seen.last().map(|(_, b)| b.clone()).expect("the starting position");
        self.captures[played.colour.index()] -= played.captured.len() as u32;
        while self.resumed.last().is_some_and(|r| *r > self.moves.len()) {
            self.resumed.pop();
        }
        self.count = None;
        self.outcome = None;
        Some((played.colour, played.mv))
    }

    /// `colour` gives up: the other side wins.
    pub fn resign(&mut self, colour: Stone) {
        if self.outcome.is_none() {
            self.count = None;
            self.outcome = Some(Outcome::Resigned(colour));
        }
    }

    /// The game in SGF, the file format every Go program reads.
    pub fn sgf(&self, black: &str, white: &str, date: &str) -> String {
        sgf::write(self, black, white, date)
    }
}
