//! A side's waters: its ships and the shots that fell on them.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    One = 0,
    Two = 1,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::One => Side::Two,
            Side::Two => Side::One,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::One => "first",
            Side::Two => "second",
        }
    }
}

/// A square of the waters: column `a` to `j`, row `1` to `10`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Square {
    pub col: u8,
    pub row: u8,
}

impl Square {
    pub const SIZE: u8 = 10;

    pub fn new(col: u8, row: u8) -> Square {
        debug_assert!(col < 10 && row < 10);
        Square { col, row }
    }

    /// Reads `e5`, `E5`, `j10`.
    pub fn parse(text: &str) -> Option<Square> {
        let text = text.trim();
        let mut chars = text.chars();
        let col = chars.next()?.to_ascii_lowercase();
        if !('a'..='j').contains(&col) {
            return None;
        }
        let row: u8 = chars.as_str().trim().parse().ok()?;
        (1..=10)
            .contains(&row)
            .then(|| Square::new(col as u8 - b'a', row - 1))
    }

    pub fn all() -> impl Iterator<Item = Square> {
        (0..10u8).flat_map(|row| (0..10u8).map(move |col| Square::new(col, row)))
    }

    /// The up to eight squares around it.
    pub fn around(self) -> impl Iterator<Item = Square> {
        let (c, r) = (self.col as i8, self.row as i8);
        (-1..=1i8)
            .flat_map(move |dr| (-1..=1i8).map(move |dc| (c + dc, r + dr)))
            .filter(move |&(x, y)| (x, y) != (c, r) && (0..10).contains(&x) && (0..10).contains(&y))
            .map(|(x, y)| Square::new(x as u8, y as u8))
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", (b'a' + self.col) as char, self.row + 1)
    }
}

/// The kinds of ship and their lengths.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ShipKind {
    Carrier,
    Battleship,
    Cruiser,
    Submarine,
    Destroyer,
    /// The ten-ship fleet's ships, by length.
    Four,
    Three,
    Two,
    One,
}

impl ShipKind {
    pub fn len(self) -> u8 {
        match self {
            ShipKind::Carrier => 5,
            ShipKind::Battleship | ShipKind::Four => 4,
            ShipKind::Cruiser | ShipKind::Submarine | ShipKind::Three => 3,
            ShipKind::Destroyer | ShipKind::Two => 2,
            ShipKind::One => 1,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ShipKind::Carrier => "carrier",
            ShipKind::Battleship => "battleship",
            ShipKind::Cruiser => "cruiser",
            ShipKind::Submarine => "submarine",
            ShipKind::Destroyer => "destroyer",
            ShipKind::Four => "four-square ship",
            ShipKind::Three => "three-square ship",
            ShipKind::Two => "two-square ship",
            ShipKind::One => "one-square ship",
        }
    }
}

/// Which fleet is played.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Fleet {
    /// Five ships that may touch; one shot a turn.
    Classic,
    /// Ten ships that may not touch; a hit earns another shot.
    Ten,
}

impl Fleet {
    pub fn kinds(self) -> &'static [ShipKind] {
        match self {
            Fleet::Classic => &[
                ShipKind::Carrier,
                ShipKind::Battleship,
                ShipKind::Cruiser,
                ShipKind::Submarine,
                ShipKind::Destroyer,
            ],
            Fleet::Ten => &[
                ShipKind::Four,
                ShipKind::Three,
                ShipKind::Three,
                ShipKind::Two,
                ShipKind::Two,
                ShipKind::Two,
                ShipKind::One,
                ShipKind::One,
                ShipKind::One,
                ShipKind::One,
            ],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Fleet::Classic => "classic",
            Fleet::Ten => "ten",
        }
    }

    pub fn parse(text: &str) -> Option<Fleet> {
        match text.trim().to_ascii_lowercase().as_str() {
            "classic" | "five" | "5" => Some(Fleet::Classic),
            "ten" | "10" | "paper" | "ten ships" => Some(Fleet::Ten),
            _ => None,
        }
    }

    /// Whether ships may touch (side or corner).
    pub fn may_touch(self) -> bool {
        self == Fleet::Classic
    }

    /// Whether a hit earns another shot.
    pub fn hit_shoots_again(self) -> bool {
        self == Fleet::Ten
    }
}

/// A ship: its kind, its first square (top or left end) and whether it lies down the rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Ship {
    pub kind: ShipKind,
    pub at: Square,
    pub down: bool,
}

impl Ship {
    /// Its squares, from its first.
    pub fn squares(&self) -> Vec<Square> {
        (0..self.kind.len())
            .map(|i| {
                if self.down {
                    Square::new(self.at.col, self.at.row + i)
                } else {
                    Square::new(self.at.col + i, self.at.row)
                }
            })
            .collect()
    }

    /// Whether it lies wholly on the waters.
    pub fn fits(&self) -> bool {
        let end = if self.down { self.at.row } else { self.at.col } + self.kind.len();
        end <= 10 && self.at.col < 10 && self.at.row < 10
    }

    pub fn covers(&self, sq: Square) -> bool {
        self.fits() && self.squares().contains(&sq)
    }
}

/// What a square of someone's waters looks like to the side shooting at it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Unknown,
    Miss,
    Hit,
    /// A square of a ship that has been sunk.
    Sunk,
}

/// What a shot did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Result {
    Miss,
    Hit,
    /// The ship (by its index in the fleet) went down with this shot.
    Sunk(usize),
}

impl Result {
    pub fn is_miss(self) -> bool {
        self == Result::Miss
    }

    pub fn is_hit(self) -> bool {
        !self.is_miss()
    }
}

/// A side's waters: its ships and the squares shot on them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Waters {
    pub fleet: Fleet,
    pub ships: Vec<Ship>,
    shot: [[bool; 10]; 10],
}

impl Waters {
    /// Waters with the given ships, if they make a whole fleet laid out by its rules.
    pub fn with(fleet: Fleet, ships: Vec<Ship>) -> Option<Waters> {
        let waters = Waters {
            fleet,
            ships,
            shot: [[false; 10]; 10],
        };
        waters.is_valid().then_some(waters)
    }

    /// A fleet as written: a span for each ship, its two end squares (`a1-a5`, `c3-f3`) or one
    /// square for a ship of one, apart by commas, semicolons or spaces. Ships of the same
    /// length take the fleet's kinds in the order written. Refused, with why, unless it makes
    /// the whole fleet laid out by its rules.
    pub fn read(fleet: Fleet, text: &str) -> std::result::Result<Waters, String> {
        let mut cleaned = text.trim().to_lowercase().replace(['–', '—'], "-");
        while cleaned.contains(" -") || cleaned.contains("- ") {
            cleaned = cleaned.replace(" -", "-").replace("- ", "-");
        }
        let words: Vec<&str> = cleaned
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .filter(|w| !w.is_empty())
            .collect();
        let kinds = fleet.kinds();
        let lengths = |mut v: Vec<u8>| {
            v.sort_unstable_by(|a, b| b.cmp(a));
            v.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")
        };
        let wanted = lengths(kinds.iter().map(|k| k.len()).collect());
        if words.len() != kinds.len() {
            return Err(format!(
                "the {} fleet has {} ships ({wanted} squares long), one span each; you wrote {}",
                fleet.name(),
                kinds.len(),
                words.len()
            ));
        }
        let mut spans: Vec<(String, Square, u8, bool)> = Vec::new();
        for word in &words {
            let (a, b) = word.split_once('-').unwrap_or((word, word));
            let square = |t: &str| {
                Square::parse(t).ok_or_else(|| {
                    format!("'{t}' in '{word}' is not a square: a column a to j and a row 1 to 10, like e5")
                })
            };
            let (a, b) = (square(a)?, square(b)?);
            if a.col != b.col && a.row != b.row {
                return Err(format!("'{word}' is not straight: a ship lies along one row or down one column"));
            }
            let len = a.col.abs_diff(b.col).max(a.row.abs_diff(b.row)) + 1;
            let at = Square::new(a.col.min(b.col), a.row.min(b.row));
            spans.push(((*word).to_owned(), at, len, a.col == b.col && len > 1));
        }
        let mut used = vec![false; kinds.len()];
        let mut ships: Vec<(usize, String, Ship)> = Vec::new();
        for (word, at, len, down) in spans {
            let Some(i) = (0..kinds.len()).find(|&i| !used[i] && kinds[i].len() == len) else {
                let yours = lengths(ships.iter().map(|s| s.2.kind.len()).chain([len]).collect());
                return Err(format!(
                    "the {} fleet's ships are {wanted} squares long; '{word}' is {len} long (so far you wrote {yours})",
                    fleet.name()
                ));
            };
            used[i] = true;
            ships.push((i, word, Ship { kind: kinds[i], at, down }));
        }
        ships.sort_by_key(|s| s.0);
        for (n, (_, word, ship)) in ships.iter().enumerate() {
            for (_, other_word, other) in &ships[n + 1..] {
                let theirs = other.squares();
                if let Some(sq) = ship.squares().into_iter().find(|s| theirs.contains(s)) {
                    return Err(format!("'{word}' and '{other_word}' overlap at {sq}"));
                }
                if !fleet.may_touch() && ship.squares().iter().any(|s| s.around().any(|n| theirs.contains(&n))) {
                    return Err(format!(
                        "'{word}' and '{other_word}' touch: in the {} fleet ships may not touch, not even at a corner",
                        fleet.name()
                    ));
                }
            }
        }
        Waters::with(fleet, ships.into_iter().map(|s| s.2).collect())
            .ok_or_else(|| "those ships do not make the fleet laid out by its rules".to_owned())
    }

    /// The fleet laid out at random by its rules, from a seed.
    pub fn random(fleet: Fleet, seed: u64) -> Waters {
        let mut luck = game_luck::Luck::from_seed(seed ^ 0xA076_1D64_78BD_642F);
        let mut next = move |below: u64| luck.below(below);
        loop {
            let mut ships: Vec<Ship> = Vec::new();
            let mut ok = true;
            for &kind in fleet.kinds() {
                let mut placed = false;
                for _ in 0..400 {
                    let down = next(2) == 1;
                    let span = 10 - u64::from(kind.len()) + 1;
                    let (col, row) = if down {
                        (next(10) as u8, next(span) as u8)
                    } else {
                        (next(span) as u8, next(10) as u8)
                    };
                    let ship = Ship {
                        kind,
                        at: Square::new(col, row),
                        down,
                    };
                    if Waters::allowed_among(fleet, &ships, &ship) {
                        ships.push(ship);
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    ok = false;
                    break;
                }
            }
            if ok {
                return Waters::with(fleet, ships).expect("laid out by its rules");
            }
        }
    }

    /// Whether `ship` may lie among `others`: on the waters, not on them, and (where the
    /// fleet forbids it) not touching them.
    pub fn allowed_among(fleet: Fleet, others: &[Ship], ship: &Ship) -> bool {
        if !ship.fits() {
            return false;
        }
        let mine = ship.squares();
        others.iter().all(|other| {
            let theirs = other.squares();
            if mine.iter().any(|s| theirs.contains(s)) {
                return false;
            }
            fleet.may_touch() || !mine.iter().any(|s| s.around().any(|n| theirs.contains(&n)))
        })
    }

    /// The ships match the fleet and lie by its rules.
    pub fn is_valid(&self) -> bool {
        let mut kinds: Vec<u8> = self.ships.iter().map(|s| s.kind.len()).collect();
        let mut wanted: Vec<u8> = self.fleet.kinds().iter().map(|k| k.len()).collect();
        kinds.sort_unstable();
        wanted.sort_unstable();
        kinds == wanted
            && self.ships.iter().enumerate().all(|(i, ship)| {
                let others: Vec<Ship> = self
                    .ships
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, s)| *s)
                    .collect();
                Waters::allowed_among(self.fleet, &others, ship)
            })
    }

    /// Puts ship `index` elsewhere, if it may lie there. Only before any shot.
    pub fn move_ship(&mut self, index: usize, to: Ship) -> bool {
        if self.shots() > 0 || index >= self.ships.len() || to.kind != self.ships[index].kind {
            return false;
        }
        let others: Vec<Ship> = self
            .ships
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != index)
            .map(|(_, s)| *s)
            .collect();
        if !Waters::allowed_among(self.fleet, &others, &to) {
            return false;
        }
        self.ships[index] = to;
        true
    }

    pub fn is_shot(&self, sq: Square) -> bool {
        self.shot[sq.row as usize][sq.col as usize]
    }

    pub fn shots(&self) -> usize {
        self.shot.iter().flatten().filter(|s| **s).count()
    }

    /// The ship on a square, by its index.
    pub fn ship_at(&self, sq: Square) -> Option<usize> {
        self.ships.iter().position(|s| s.covers(sq))
    }

    pub fn is_sunk(&self, index: usize) -> bool {
        self.ships[index].squares().iter().all(|&s| self.is_shot(s))
    }

    pub fn all_sunk(&self) -> bool {
        (0..self.ships.len()).all(|i| self.is_sunk(i))
    }

    /// A shot falls on a square not shot before.
    pub fn take_shot(&mut self, sq: Square) -> Result {
        self.shot[sq.row as usize][sq.col as usize] = true;
        match self.ship_at(sq) {
            None => Result::Miss,
            Some(i) if self.is_sunk(i) => Result::Sunk(i),
            Some(_) => Result::Hit,
        }
    }

    /// Takes a shot back.
    pub fn untake_shot(&mut self, sq: Square) {
        self.shot[sq.row as usize][sq.col as usize] = false;
    }

    /// How the square looks to the side shooting here.
    pub fn mark(&self, sq: Square) -> Mark {
        if !self.is_shot(sq) {
            return Mark::Unknown;
        }
        match self.ship_at(sq) {
            None => Mark::Miss,
            Some(i) if self.is_sunk(i) => Mark::Sunk,
            Some(_) => Mark::Hit,
        }
    }

    /// The waters as ten rows of text. `owner` shows the ships (`S`) as well as the shots:
    /// `.` not shot, `o` a miss, `X` a hit, `#` a square of a sunk ship.
    pub fn ascii(&self, owner: bool) -> String {
        let mut out = String::from("    a b c d e f g h i j\n");
        for row in 0..10u8 {
            out.push_str(&format!("{:>2}  ", row + 1));
            for col in 0..10u8 {
                let sq = Square::new(col, row);
                out.push(match self.mark(sq) {
                    Mark::Unknown if owner && self.ship_at(sq).is_some() => 'S',
                    Mark::Unknown => '.',
                    Mark::Miss => 'o',
                    Mark::Hit => 'X',
                    Mark::Sunk => '#',
                });
                if col < 9 {
                    out.push(' ');
                }
            }
            out.push('\n');
        }
        out
    }
}
