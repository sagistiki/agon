//! Portable Game Notation: a game written out with its headers, and read back.

use std::fmt;

use crate::game::Game;
use crate::notation::MoveError;
use crate::position::{FenError, START_FEN};
use crate::types::Color;

/// The headers of a game. The seven every PGN has, in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tags {
    pub event: String,
    pub site: String,
    /// "2026.12.14", or "????.??.??" when not known.
    pub date: String,
    pub round: String,
    pub white: String,
    pub black: String,
}

impl Default for Tags {
    fn default() -> Self {
        Tags {
            event: "Casual game".to_owned(),
            site: "?".to_owned(),
            date: "????.??.??".to_owned(),
            round: "-".to_owned(),
            white: "White".to_owned(),
            black: "Black".to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PgnError {
    Fen(FenError),
    /// A move that could not be played, with its place in the game ("12... Nf6").
    Move { at: String, error: MoveError },
}

impl fmt::Display for PgnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PgnError::Fen(error) => write!(f, "{error}"),
            PgnError::Move { at, error } => write!(f, "at {at}: {error}"),
        }
    }
}

impl std::error::Error for PgnError {}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Writes the game as PGN: headers, then the moves in lines of at most 80 characters.
pub fn write(game: &Game, tags: &Tags) -> String {
    let result = game.outcome().map_or("*", |outcome| outcome.pgn());
    let mut out = String::new();
    for (key, value) in [
        ("Event", tags.event.as_str()),
        ("Site", tags.site.as_str()),
        ("Date", tags.date.as_str()),
        ("Round", tags.round.as_str()),
        ("White", tags.white.as_str()),
        ("Black", tags.black.as_str()),
        ("Result", result),
    ] {
        out.push_str(&format!("[{key} \"{}\"]\n", escape(value)));
    }
    let start_fen = game.start_position().to_fen();
    if start_fen != START_FEN {
        out.push_str("[SetUp \"1\"]\n");
        out.push_str(&format!("[FEN \"{start_fen}\"]\n"));
    }
    out.push('\n');

    let mut tokens: Vec<String> = Vec::new();
    let mut number = game.start_position().fullmove_number;
    for (i, played) in game.history().iter().enumerate() {
        match played.by {
            Color::White => tokens.push(format!("{number}.")),
            Color::Black if i == 0 => tokens.push(format!("{number}...")),
            Color::Black => {}
        }
        tokens.push(played.san.clone());
        if played.by == Color::Black {
            number += 1;
        }
    }
    tokens.push(result.to_owned());
    let mut line = String::new();
    for token in tokens {
        if !line.is_empty() && line.len() + 1 + token.len() > 80 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&token);
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// Reads one game from PGN: its headers and its main line. Comments, variations and
/// annotation marks are skipped. A result in the headers or after the moves that the board
/// does not show by itself (a resignation, an agreed draw) is kept.
pub fn read(text: &str) -> Result<(Game, Tags), PgnError> {
    let mut tags = Tags::default();
    let mut fen: Option<String> = None;
    let mut result: Option<String> = None;
    let mut movetext = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && movetext.trim().is_empty() {
            let inner = &trimmed[1..trimmed.len() - 1];
            let Some((key, rest)) = inner.split_once(char::is_whitespace) else {
                continue;
            };
            let rest = rest.trim();
            let rest = rest.strip_prefix('"').unwrap_or(rest);
            let rest = rest.strip_suffix('"').unwrap_or(rest);
            let value = rest
                .replace("\\\"", "\"")
                .replace("\\\\", "\\");
            match key {
                "Event" => tags.event = value,
                "Site" => tags.site = value,
                "Date" => tags.date = value,
                "Round" => tags.round = value,
                "White" => tags.white = value,
                "Black" => tags.black = value,
                "Result" => result = Some(value),
                "FEN" => fen = Some(value),
                _ => {}
            }
        } else if !trimmed.starts_with('%') {
            // A semicolon starts a comment to the end of the line.
            let line = line.split(';').next().unwrap_or("");
            movetext.push_str(line);
            movetext.push('\n');
        }
    }

    let mut game = match fen {
        Some(fen) => Game::from_fen(&fen).map_err(PgnError::Fen)?,
        None => Game::new(),
    };

    // Drop {comments} and (variations, nested), keep the rest as tokens.
    let mut clean = String::with_capacity(movetext.len());
    let mut brace = false;
    let mut depth = 0u32;
    for c in movetext.chars() {
        match c {
            '{' if !brace => brace = true,
            '}' if brace => brace = false,
            _ if brace => {}
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            _ => clean.push(c),
        }
    }

    for token in clean.split_whitespace() {
        if token.starts_with('$') {
            continue;
        }
        if matches!(token, "1-0" | "0-1" | "1/2-1/2" | "*") {
            result = Some(token.to_owned());
            break;
        }
        // "12." and "12..." stand alone or are glued to the move ("12.Nf3").
        let san = if token.starts_with("0-0") {
            token
        } else {
            token.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
        };
        if san.is_empty() {
            continue;
        }
        let number = game.position().fullmove_number;
        let at = match game.turn() {
            Color::White => format!("{number}. {san}"),
            Color::Black => format!("{number}... {san}"),
        };
        game.play_text(san)
            .map_err(|error| PgnError::Move { at, error })?;
    }

    // What the board does not say by itself.
    if !game.is_over() {
        match result.as_deref() {
            Some("1-0") => {
                game.resign(Color::Black);
            }
            Some("0-1") => {
                game.resign(Color::White);
            }
            Some("1/2-1/2") => {
                game.agree_draw();
            }
            _ => {}
        }
    }
    Ok((game, tags))
}
