//! Moves as people write them: standard algebraic notation (SAN) out and in, and the long
//! form engines use ("e2e4").

use std::fmt;

use crate::position::Position;
use crate::types::{Move, MoveKind, PieceKind, Square};

/// Why a written move was not played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveError {
    /// The text is not a move in any notation we read.
    Unreadable(String),
    /// It reads as a move, but no legal move here matches it.
    Illegal(String),
    /// More than one legal move matches (the SAN needs its file or rank).
    Ambiguous(String, Vec<String>),
    /// The game is over.
    GameOver,
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveError::Unreadable(text) => write!(
                f,
                "'{text}' is not a move I can read (use SAN like Nf3, exd5, O-O, e8=Q, or from-to like e2e4)"
            ),
            MoveError::Illegal(text) => write!(f, "'{text}' is not a legal move in this position"),
            MoveError::Ambiguous(text, options) => write!(
                f,
                "'{text}' could be more than one move: {}",
                options.join(", ")
            ),
            MoveError::GameOver => write!(f, "the game is over"),
        }
    }
}

impl std::error::Error for MoveError {}

/// A legal move of `position` in SAN, with `+` for check and `#` for mate.
pub fn san(position: &Position, mv: Move) -> String {
    let mut out = san_core(position, mv, &position.legal_moves());
    let mut next = position.clone();
    next.apply(mv);
    if next.in_check(next.turn) {
        out.push(if next.legal_moves().is_empty() {
            '#'
        } else {
            '+'
        });
    }
    out
}

fn san_core(position: &Position, mv: Move, legal: &[Move]) -> String {
    match mv.kind {
        MoveKind::CastleKingside => return "O-O".to_owned(),
        MoveKind::CastleQueenside => return "O-O-O".to_owned(),
        _ => {}
    }
    let piece = position
        .piece_at(mv.from)
        .expect("a move starts on a piece");
    let mut out = String::with_capacity(7);
    if piece.kind == PieceKind::Pawn {
        if mv.is_capture() {
            out.push(mv.from.file_char());
        }
    } else {
        out.push(piece.kind.letter());
        // Other pieces of the same kind that could go to the same square.
        let rivals: Vec<&Move> = legal
            .iter()
            .filter(|other| {
                other.to == mv.to
                    && other.from != mv.from
                    && position.piece_at(other.from) == Some(piece)
            })
            .collect();
        if !rivals.is_empty() {
            let same_file = rivals.iter().any(|o| o.from.file() == mv.from.file());
            let same_rank = rivals.iter().any(|o| o.from.rank() == mv.from.rank());
            if !same_file {
                out.push(mv.from.file_char());
            } else if !same_rank {
                out.push(mv.from.rank_char());
            } else {
                out.push(mv.from.file_char());
                out.push(mv.from.rank_char());
            }
        }
    }
    if mv.is_capture() {
        out.push('x');
    }
    out.push_str(&mv.to.to_string());
    if let Some(kind) = mv.promotion {
        out.push('=');
        out.push(kind.letter());
    }
    out
}

/// What a SAN string says, before looking at the board.
struct SanParts {
    piece: PieceKind,
    from_file: Option<u8>,
    from_rank: Option<u8>,
    to: Square,
    promotion: Option<PieceKind>,
}

fn parse_san_parts(text: &str) -> Option<SanParts> {
    let mut chars: Vec<char> = text.chars().collect();
    // A promotion at the end: "=Q", or a bare "Q" after the square ("e8Q").
    let mut promotion = None;
    if chars.len() >= 3 {
        let last = *chars.last()?;
        if let Some(kind) = PieceKind::from_letter(last)
            && last.is_ascii_alphabetic()
            && !matches!(kind, PieceKind::Pawn | PieceKind::King)
        {
            let before = chars[chars.len() - 2];
            if before == '=' {
                promotion = Some(kind);
                chars.truncate(chars.len() - 2);
            } else if before.is_ascii_digit() {
                promotion = Some(kind);
                chars.truncate(chars.len() - 1);
            }
        }
    }
    if chars.len() < 2 {
        return None;
    }
    let to: String = chars[chars.len() - 2..].iter().collect();
    let to = Square::parse(&to)?;
    let mut rest = &chars[..chars.len() - 2];
    let mut piece = PieceKind::Pawn;
    if let Some(&first) = rest.first()
        && first.is_ascii_uppercase()
    {
        piece = PieceKind::from_letter(first)?;
        rest = &rest[1..];
    }
    let mut from_file = None;
    let mut from_rank = None;
    for &c in rest {
        match c {
            'x' | 'X' | ':' | '-' => {}
            'a'..='h' if from_file.is_none() && from_rank.is_none() => {
                from_file = Some(c as u8 - b'a')
            }
            '1'..='8' if from_rank.is_none() => from_rank = Some(c as u8 - b'1'),
            _ => return None,
        }
    }
    Some(SanParts {
        piece,
        from_file,
        from_rank,
        to,
        promotion,
    })
}

/// Reads a move written by a person or a model: SAN ("Nf3", "exd5", "O-O", "e8=Q", with or
/// without `+`, `#`, `!`, `?`), or from-to ("e2e4", "e2-e4", "e7e8q").
pub fn parse_move(position: &Position, text: &str) -> Result<Move, MoveError> {
    let first = parse_once(position, text);
    // A piece written in lower case ("nf3"): read it as the piece when that makes a move.
    if matches!(first, Err(MoveError::Unreadable(_) | MoveError::Illegal(_)))
        && let Some(letter) = text.trim().chars().next()
        && matches!(letter, 'n' | 'r' | 'q' | 'k')
    {
        let trimmed = text.trim();
        let upper = format!("{}{}", letter.to_ascii_uppercase(), &trimmed[1..]);
        if let Ok(mv) = parse_once(position, &upper) {
            return Ok(mv);
        }
    }
    first
}

fn parse_once(position: &Position, text: &str) -> Result<Move, MoveError> {
    let raw = text.trim();
    let cleaned: String = raw
        .trim_end_matches(['+', '#', '!', '?'])
        .trim_end_matches("e.p.")
        .trim()
        .to_owned();
    if cleaned.is_empty() {
        return Err(MoveError::Unreadable(raw.to_owned()));
    }
    let legal = position.legal_moves();

    // Castling, with the letter O or a zero.
    let castle = cleaned.replace('0', "O").to_ascii_uppercase();
    let wanted = match castle.as_str() {
        "O-O" | "OO" => Some(MoveKind::CastleKingside),
        "O-O-O" | "OOO" => Some(MoveKind::CastleQueenside),
        _ => None,
    };
    if let Some(kind) = wanted {
        return legal
            .iter()
            .copied()
            .find(|mv| mv.kind == kind)
            .ok_or_else(|| MoveError::Illegal(raw.to_owned()));
    }

    // From-to: "e2e4", "e2-e4", "e7e8q", "e7e8=Q".
    let compact: String = cleaned
        .chars()
        .filter(|c| !matches!(c, '-' | '=' | 'x' | ' '))
        .collect();
    if (compact.len() == 4 || compact.len() == 5)
        && compact.is_ascii()
        // "B1c3" is a bishop on the first rank; "b1c3" and "B1C3" are from b1 to c3.
        && (compact.as_bytes()[0].is_ascii_lowercase() || compact.as_bytes()[2].is_ascii_uppercase())
        && let (Some(from), Some(to)) = (Square::parse(&compact[..2]), Square::parse(&compact[2..4]))
    {
        let promotion = match compact[4..].chars().next() {
            Some(letter) => match PieceKind::from_letter(letter) {
                Some(kind) if !matches!(kind, PieceKind::Pawn | PieceKind::King) => Some(kind),
                _ => return Err(MoveError::Unreadable(raw.to_owned())),
            },
            None => None,
        };
        let matches: Vec<Move> = legal
            .iter()
            .copied()
            .filter(|mv| mv.from == from && mv.to == to)
            .collect();
        return match matches.iter().find(|mv| mv.promotion == promotion) {
            Some(&mv) => Ok(mv),
            // A promotion written without its piece.
            None if !matches.is_empty() && promotion.is_none() => Err(MoveError::Ambiguous(
                raw.to_owned(),
                matches.iter().map(|mv| san(position, *mv)).collect(),
            )),
            None => Err(MoveError::Illegal(raw.to_owned())),
        };
    }

    let Some(parts) = parse_san_parts(&cleaned) else {
        return Err(MoveError::Unreadable(raw.to_owned()));
    };
    let matches: Vec<Move> = legal
        .iter()
        .copied()
        .filter(|mv| {
            mv.to == parts.to
                && position.piece_at(mv.from).map(|p| p.kind) == Some(parts.piece)
                && parts.from_file.is_none_or(|f| mv.from.file() == f)
                && parts.from_rank.is_none_or(|r| mv.from.rank() == r)
                && !mv.is_castle()
        })
        .collect();
    let exact: Vec<Move> = matches
        .iter()
        .copied()
        .filter(|mv| mv.promotion == parts.promotion)
        .collect();
    match (exact.len(), matches.len()) {
        (1, _) => Ok(exact[0]),
        (0, 0) => Err(MoveError::Illegal(raw.to_owned())),
        // A promotion without its piece, or a piece named where none is made.
        (0, _) if parts.promotion.is_none() => Err(MoveError::Ambiguous(
            raw.to_owned(),
            matches.iter().map(|mv| san(position, *mv)).collect(),
        )),
        (0, _) => Err(MoveError::Illegal(raw.to_owned())),
        _ => Err(MoveError::Ambiguous(
            raw.to_owned(),
            exact.iter().map(|mv| san(position, *mv)).collect(),
        )),
    }
}
