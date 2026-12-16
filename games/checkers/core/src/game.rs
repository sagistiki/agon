//! A game: whose turn it is, the moves so far, taking back, and how it ends.

use std::fmt;

use crate::board::{Board, Move, Piece, Side, Square};

/// The way of playing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Rules {
    /// Kings fly along a whole diagonal and men take backward too, as most people play it in
    /// Israel. White moves first.
    Flying,
    /// English checkers: short kings, men take forward only. Black moves first.
    English,
}

impl Rules {
    pub fn name(self) -> &'static str {
        match self {
            Rules::Flying => "flying",
            Rules::English => "english",
        }
    }

    pub fn parse(text: &str) -> Option<Rules> {
        match text.trim().to_ascii_lowercase().as_str() {
            "flying" | "flying kings" | "israeli" | "russian" => Some(Rules::Flying),
            "english" | "american" | "checkers" | "draughts" => Some(Rules::English),
            _ => None,
        }
    }

    /// Who moves first.
    pub fn first(self) -> Side {
        match self {
            Rules::Flying => Side::White,
            Rules::English => Side::Black,
        }
    }
}

/// How a game ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    /// The loser had no move left: no pieces, or all of them blocked.
    NoMoves,
    Resignation,
    /// The same position with the same side to move for the third time.
    Repetition,
    /// Forty moves each with no capture and no man moved.
    QuietMoves,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outcome {
    /// None for a draw.
    pub winner: Option<Side>,
    pub ending: Ending,
}

impl Outcome {
    pub fn words(self) -> String {
        match (self.winner, self.ending) {
            (Some(w), Ending::NoMoves) => format!("{} wins: {} has no move left", w.name(), w.other().name()),
            (Some(w), _) => format!("{} resigned, {} wins", w.other().name(), w.name()),
            (None, Ending::Repetition) => "draw: the same position a third time".to_owned(),
            (None, _) => "draw: forty moves each with no capture and no man moved".to_owned(),
        }
    }
}

/// A move as it was played.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Played {
    pub mv: Move,
    pub side: Side,
    /// The piece that moved, as it was before the move.
    pub piece: Piece,
    /// The pieces it took, as they were.
    pub took: Vec<Piece>,
    pub before: Board,
    /// How many moves it chose from.
    pub choices: usize,
    quiet_before: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MoveError {
    GameOver,
    Unreadable(String),
    /// Not a move the side may make now.
    Illegal(String),
    /// More than one capture fits what was written: the ones that do.
    Ambiguous(Vec<String>),
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveError::GameOver => write!(f, "the game is over"),
            MoveError::Unreadable(t) => write!(
                f,
                "'{t}' is not a move I can read: write squares joined by '-' for a move or 'x' for a capture, e.g. c3-d4 or c3xe5xg7"
            ),
            MoveError::Illegal(t) => write!(f, "'{t}' is not a move you may make now"),
            MoveError::Ambiguous(all) => write!(
                f,
                "that fits more than one capture; write every landing square: {}",
                all.join(", ")
            ),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    rules: Rules,
    board: Board,
    turn: Side,
    start: Board,
    first: Side,
    history: Vec<Played>,
    /// The positions so far with the side to move, for repetition.
    seen: Vec<(Board, Side)>,
    quiet: u32,
    outcome: Option<Outcome>,
}

impl Game {
    pub fn new(rules: Rules) -> Game {
        Game::from_board(Board::start(), rules.first(), rules)
    }

    /// From any position, `turn` to move.
    pub fn from_board(board: Board, turn: Side, rules: Rules) -> Game {
        let mut game = Game {
            rules,
            start: board.clone(),
            first: turn,
            seen: vec![(board.clone(), turn)],
            board,
            turn,
            history: Vec::new(),
            quiet: 0,
            outcome: None,
        };
        game.judge();
        game
    }

    pub fn rules(&self) -> Rules {
        self.rules
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn start(&self) -> (&Board, Side) {
        (&self.start, self.first)
    }

    pub fn turn(&self) -> Side {
        self.turn
    }

    pub fn history(&self) -> &[Played] {
        &self.history
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// Moves without a capture or a man moved, in a row (a draw at 80).
    pub fn quiet(&self) -> u32 {
        self.quiet
    }

    /// The moves the side to move may make now (none once the game is over).
    pub fn legal_moves(&self) -> Vec<Move> {
        if self.is_over() {
            return Vec::new();
        }
        self.board.moves(self.turn, self.rules)
    }

    /// Plays a move; it must be one of `legal_moves()`.
    pub fn play(&mut self, mv: &Move) -> Result<(), MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        let legal = self.legal_moves();
        if !legal.contains(mv) {
            return Err(MoveError::Illegal(mv.to_string()));
        }
        let piece = self.board.at(mv.from()).expect("a legal move starts on a piece");
        let took = mv.taken.iter().filter_map(|&sq| self.board.at(sq)).collect();
        let before = self.board.clone();
        self.board.apply(mv);
        self.history.push(Played {
            mv: mv.clone(),
            side: self.turn,
            piece,
            took,
            before,
            choices: legal.len(),
            quiet_before: self.quiet,
        });
        self.quiet = if mv.is_capture() || !piece.king { 0 } else { self.quiet + 1 };
        self.turn = self.turn.other();
        self.seen.push((self.board.clone(), self.turn));
        self.judge();
        Ok(())
    }

    /// Reads a move as written (`c3-d4`, `c3xe5xg7`, `c3xg7` when only one capture fits,
    /// `C3 D4`) and plays it.
    pub fn play_text(&mut self, text: &str) -> Result<Move, MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        let mv = self.read(text)?;
        self.play(&mv)?;
        Ok(mv)
    }

    /// The legal move a text means.
    pub fn read(&self, text: &str) -> Result<Move, MoveError> {
        let squares: Option<Vec<Square>> = text
            .split(|c: char| matches!(c, 'x' | 'X' | ':' | '-' | '–' | '×' | '*') || c.is_whitespace() || c == ',')
            .filter(|part| !part.is_empty())
            .map(Square::parse)
            .collect();
        let squares = match squares {
            Some(sq) if sq.len() >= 2 => sq,
            _ => return Err(MoveError::Unreadable(text.trim().to_owned())),
        };
        let fits: Vec<Move> = self
            .legal_moves()
            .into_iter()
            .filter(|mv| {
                mv.from() == squares[0]
                    && mv.to() == *squares.last().expect("two or more")
                    && (squares.len() == 2 || mv.path == squares)
            })
            .collect();
        match fits.len() {
            0 => Err(MoveError::Illegal(text.trim().to_owned())),
            1 => Ok(fits.into_iter().next().expect("one")),
            _ => {
                let mut all: Vec<String> = fits.iter().map(Move::to_string).collect();
                all.sort();
                all.dedup();
                // The same squares by different pieces taken cannot happen; the same path twice can't either.
                Err(MoveError::Ambiguous(all))
            }
        }
    }

    /// Takes back the last move.
    pub fn undo(&mut self) -> Option<Played> {
        let played = self.history.pop()?;
        self.seen.pop();
        self.board = played.before.clone();
        self.turn = played.side;
        self.quiet = played.quiet_before;
        self.outcome = None;
        Some(played)
    }

    /// The side gives up; the other wins.
    pub fn resign(&mut self, side: Side) -> bool {
        if self.is_over() {
            return false;
        }
        self.outcome = Some(Outcome {
            winner: Some(side.other()),
            ending: Ending::Resignation,
        });
        true
    }

    fn judge(&mut self) {
        if self.board.moves(self.turn, self.rules).is_empty() {
            self.outcome = Some(Outcome {
                winner: Some(self.turn.other()),
                ending: Ending::NoMoves,
            });
        } else if self.seen.iter().filter(|s| s.0 == self.board && s.1 == self.turn).count() >= 3 {
            self.outcome = Some(Outcome {
                winner: None,
                ending: Ending::Repetition,
            });
        } else if self.quiet >= 80 {
            self.outcome = Some(Outcome {
                winner: None,
                ending: Ending::QuietMoves,
            });
        }
    }
}
