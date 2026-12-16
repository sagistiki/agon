//! SGF (Smart Game Format, FF[4]), the file every Go program opens: written from a game, and
//! read back (the main line only) to check a record or replay it.

use crate::{Board, Game, Move, Outcome, Point, Stone};

/// A property value with `]` and `\` escaped.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace(']', "\\]")
}

/// The game as one SGF tree: the setup, every move, the result, and, once counted, each
/// side's area (`TB`, `TW`: its empty and dead-stone points).
pub fn write(game: &Game, black: &str, white: &str, date: &str) -> String {
    let n = game.n();
    let mut out = format!(
        "(;FF[4]GM[1]CA[UTF-8]AP[Agon]RU[Chinese]SZ[{n}]KM[{}]PB[{}]PW[{}]DT[{}]",
        game.komi(),
        escape(black),
        escape(white),
        escape(date)
    );
    if game.handicap() > 0 {
        out.push_str(&format!("HA[{}]", game.handicap()));
    }
    if game.outcome().is_some() {
        out.push_str(&format!("RE[{}]", game.result()));
    }
    let setup: Vec<Point> = crate::handicap_points(n, game.handicap());
    if !setup.is_empty() {
        out.push_str("AB");
        for p in &setup {
            out.push_str(&format!("[{}]", p.sgf(n)));
        }
        out.push_str("PL[W]");
    }
    for played in game.moves() {
        let at = match played.mv {
            Move::Play(p) => p.sgf(n),
            Move::Pass => String::new(),
        };
        out.push_str(&format!(";{}[{at}]", played.colour.short()));
    }
    if matches!(game.outcome(), Some(Outcome::Counted { .. })) {
        let score = game.score();
        for colour in [Stone::Black, Stone::White] {
            let area: Vec<String> = game
                .board()
                .points()
                .filter(|p| score.owner(*p) == Some(colour) && game.stone(*p) != Some(colour))
                .map(|p| format!("[{}]", p.sgf(n)))
                .collect();
            if !area.is_empty() {
                out.push_str(if colour == Stone::Black { "TB" } else { "TW" });
                out.push_str(&area.concat());
            }
        }
    }
    out.push(')');
    out
}

/// What a record holds: the board's size, the stones set up first, the moves, the result.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub size: u8,
    pub komi: Option<f32>,
    pub setup: Vec<(Stone, Point)>,
    /// Each move: who, and the point (None for a pass).
    pub moves: Vec<(Stone, Option<Point>)>,
    pub result: Option<String>,
}

impl Record {
    /// The board the moves leave, captures taken.
    pub fn replay(&self) -> Result<Board, String> {
        let mut board = Board::new(self.size);
        for (colour, p) in &self.setup {
            board.set(*p, Some(*colour));
        }
        for (i, (colour, at)) in self.moves.iter().enumerate() {
            if let Some(p) = at {
                board.place(*colour, *p).map_err(|e| format!("move {}: {e}", i + 1))?;
            }
        }
        Ok(board)
    }
}

/// One point in SGF on a board of `n`; an empty value (or `tt`) is a pass.
fn point(value: &str, n: u8) -> Result<Option<Point>, String> {
    let b = value.as_bytes();
    if b.is_empty() || (value == "tt" && n <= 19) {
        return Ok(None);
    }
    if b.len() != 2 || !b[0].is_ascii_lowercase() || !b[1].is_ascii_lowercase() || b[0] - b'a' >= n || b[1] - b'a' >= n {
        return Err(format!("'{value}' is not a point on a board of {n}"));
    }
    Ok(Some(Point { col: b[0] - b'a', row: n - 1 - (b[1] - b'a') }))
}

/// Reads the main line of an SGF tree; Err for anything malformed.
pub fn read(text: &str) -> Result<Record, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let skip = |i: &mut usize| {
        while *i < chars.len() && chars[*i].is_whitespace() {
            *i += 1;
        }
    };
    skip(&mut i);
    if chars.get(i) != Some(&'(') {
        return Err("an SGF tree starts with '('".to_owned());
    }
    i += 1;
    // Every property in order: (name, values).
    let mut properties: Vec<(String, Vec<String>, usize)> = Vec::new();
    let mut node = 0usize;
    let mut closed = false;
    while i < chars.len() {
        skip(&mut i);
        match chars.get(i) {
            Some(';') => {
                node += 1;
                i += 1;
            }
            Some(')') => {
                closed = true;
                i += 1;
                break;
            }
            Some('(') => return Err("variations are not read: only the main line".to_owned()),
            Some(c) if c.is_ascii_uppercase() => {
                let mut name = String::new();
                while i < chars.len() && chars[i].is_ascii_uppercase() {
                    name.push(chars[i]);
                    i += 1;
                }
                let mut values = Vec::new();
                loop {
                    skip(&mut i);
                    if chars.get(i) != Some(&'[') {
                        break;
                    }
                    i += 1;
                    let mut value = String::new();
                    loop {
                        match chars.get(i) {
                            None => return Err(format!("the value of {name} is not closed")),
                            Some('\\') => {
                                if let Some(c) = chars.get(i + 1) {
                                    value.push(*c);
                                }
                                i += 2;
                            }
                            Some(']') => {
                                i += 1;
                                break;
                            }
                            Some(c) => {
                                value.push(*c);
                                i += 1;
                            }
                        }
                    }
                    values.push(value);
                }
                if values.is_empty() {
                    return Err(format!("{name} has no value"));
                }
                if node == 0 {
                    return Err("a property before the first node".to_owned());
                }
                properties.push((name, values, node));
            }
            Some(c) => return Err(format!("'{c}' does not belong there")),
            None => break,
        }
    }
    if !closed {
        return Err("the SGF tree is not closed with ')'".to_owned());
    }
    skip(&mut i);
    if i < chars.len() {
        return Err("text after the tree".to_owned());
    }
    let size: u8 = properties
        .iter()
        .find(|(name, _, _)| name == "SZ")
        .map_or(Ok(19), |(_, v, _)| v[0].trim().parse::<u8>().map_err(|_| format!("SZ[{}] is not a size", v[0])))?;
    if !(2..=25).contains(&size) {
        return Err(format!("SZ[{size}] is not a size"));
    }
    let mut record = Record { size, komi: None, setup: Vec::new(), moves: Vec::new(), result: None };
    for (name, values, _) in &properties {
        match name.as_str() {
            "AB" | "AW" => {
                let colour = if name == "AB" { Stone::Black } else { Stone::White };
                for v in values {
                    let p = point(v, size)?.ok_or("a setup stone cannot be a pass")?;
                    record.setup.push((colour, p));
                }
            }
            "B" | "W" => {
                let colour = if name == "B" { Stone::Black } else { Stone::White };
                record.moves.push((colour, point(&values[0], size)?));
            }
            "KM" => record.komi = values[0].trim().parse().ok(),
            "RE" => record.result = Some(values[0].clone()),
            _ => {}
        }
    }
    Ok(record)
}
