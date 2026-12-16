//! A whole game: the moves made so far, how it ended, taking moves back.

use crate::notation::{self, MoveError};
use crate::position::{Castling, FenError, Position};
use crate::types::{Color, Move, Piece, PieceKind, Square};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DrawReason {
    Stalemate,
    /// The same position, with the same side to move and the same rights, three times.
    ThreefoldRepetition,
    /// Fifty moves by each side with no pawn moved and nothing taken.
    FiftyMoveRule,
    InsufficientMaterial,
    Agreement,
}

impl DrawReason {
    pub fn words(self) -> &'static str {
        match self {
            DrawReason::Stalemate => "stalemate",
            DrawReason::ThreefoldRepetition => "threefold repetition",
            DrawReason::FiftyMoveRule => "fifty-move rule",
            DrawReason::InsufficientMaterial => "insufficient material",
            DrawReason::Agreement => "agreement",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Checkmate { winner: Color },
    Resignation { winner: Color },
    Draw(DrawReason),
}

impl Outcome {
    pub fn winner(self) -> Option<Color> {
        match self {
            Outcome::Checkmate { winner } | Outcome::Resignation { winner } => Some(winner),
            Outcome::Draw(_) => None,
        }
    }

    /// The PGN result: "1-0", "0-1" or "1/2-1/2".
    pub fn pgn(self) -> &'static str {
        match self.winner() {
            Some(Color::White) => "1-0",
            Some(Color::Black) => "0-1",
            None => "1/2-1/2",
        }
    }

    /// The outcome in a sentence.
    pub fn words(self) -> String {
        match self {
            Outcome::Checkmate { winner } => format!("checkmate, {} wins", winner.name()),
            Outcome::Resignation { winner } => {
                format!("{} resigned, {} wins", winner.other().name(), winner.name())
            }
            Outcome::Draw(reason) => format!("draw by {}", reason.words()),
        }
    }
}

/// What makes two positions "the same" for the repetition rule.
#[derive(Clone, PartialEq, Eq, Debug)]
struct RepetitionKey {
    board: [Option<Piece>; 64],
    turn: Color,
    castling: Castling,
    en_passant: Option<Square>,
}

impl RepetitionKey {
    fn of(position: &Position) -> RepetitionKey {
        let mut board = [None; 64];
        for (sq, piece) in position.pieces() {
            board[sq.index()] = Some(piece);
        }
        RepetitionKey {
            board,
            turn: position.turn,
            castling: position.castling,
            en_passant: position
                .en_passant
                .filter(|_| position.en_passant_possible()),
        }
    }
}

/// One move of the game, as it was made.
#[derive(Clone, Debug)]
pub struct Played {
    pub mv: Move,
    pub san: String,
    pub by: Color,
    pub piece: PieceKind,
    pub captured: Option<Piece>,
    /// Whether it put the other king in check.
    pub check: bool,
    /// The position it was played from.
    before: Position,
}

impl Played {
    pub fn before(&self) -> &Position {
        &self.before
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    start: Position,
    position: Position,
    history: Vec<Played>,
    /// One key for the start and one after each move.
    keys: Vec<RepetitionKey>,
    outcome: Option<Outcome>,
}

impl Default for Game {
    fn default() -> Self {
        Game::new()
    }
}

impl Game {
    pub fn new() -> Game {
        Game::from_position(Position::start())
    }

    pub fn from_fen(fen: &str) -> Result<Game, FenError> {
        Ok(Game::from_position(Position::from_fen(fen)?))
    }

    pub fn from_position(start: Position) -> Game {
        let mut game = Game {
            keys: vec![RepetitionKey::of(&start)],
            position: start.clone(),
            start,
            history: Vec::new(),
            outcome: None,
        };
        game.outcome = game.judge();
        game
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn start_position(&self) -> &Position {
        &self.start
    }

    pub fn turn(&self) -> Color {
        self.position.turn
    }

    pub fn history(&self) -> &[Played] {
        &self.history
    }

    pub fn last_move(&self) -> Option<&Played> {
        self.history.last()
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn in_check(&self) -> bool {
        self.position.in_check(self.position.turn)
    }

    /// The legal moves now; none once the game is over.
    pub fn legal_moves(&self) -> Vec<Move> {
        if self.is_over() {
            Vec::new()
        } else {
            self.position.legal_moves()
        }
    }

    pub fn legal_moves_from(&self, from: Square) -> Vec<Move> {
        self.legal_moves()
            .into_iter()
            .filter(|mv| mv.from == from)
            .collect()
    }

    /// The legal moves in SAN.
    pub fn legal_sans(&self) -> Vec<String> {
        self.legal_moves()
            .into_iter()
            .map(|mv| notation::san(&self.position, mv))
            .collect()
    }

    pub fn fen(&self) -> String {
        self.position.to_fen()
    }

    /// How many times the position on the board has stood there.
    pub fn repetitions(&self) -> usize {
        let now = self.keys.last().expect("there is always a key");
        self.keys.iter().filter(|key| *key == now).count()
    }

    /// The game's end, read off the board: mate, stalemate, or a draw by the rules.
    fn judge(&self) -> Option<Outcome> {
        let position = &self.position;
        if position.legal_moves().is_empty() {
            return Some(if position.in_check(position.turn) {
                Outcome::Checkmate {
                    winner: position.turn.other(),
                }
            } else {
                Outcome::Draw(DrawReason::Stalemate)
            });
        }
        if position.insufficient_material() {
            return Some(Outcome::Draw(DrawReason::InsufficientMaterial));
        }
        if self.repetitions() >= 3 {
            return Some(Outcome::Draw(DrawReason::ThreefoldRepetition));
        }
        if position.halfmove_clock >= 100 {
            return Some(Outcome::Draw(DrawReason::FiftyMoveRule));
        }
        None
    }

    /// Plays a move; it must be one of `legal_moves()`.
    pub fn play(&mut self, mv: Move) -> Result<&Played, MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        let Some(mv) = self
            .position
            .legal_moves()
            .into_iter()
            .find(|legal| legal.from == mv.from && legal.to == mv.to && legal.promotion == mv.promotion)
        else {
            return Err(MoveError::Illegal(mv.uci()));
        };
        let before = self.position.clone();
        let piece = before.piece_at(mv.from).expect("a legal move has a piece");
        let captured = if mv.kind == crate::types::MoveKind::EnPassant {
            Some(Piece::new(piece.color.other(), PieceKind::Pawn))
        } else {
            before.piece_at(mv.to)
        };
        let san = notation::san(&before, mv);
        self.position.apply(mv);
        self.keys.push(RepetitionKey::of(&self.position));
        self.history.push(Played {
            mv,
            san,
            by: piece.color,
            piece: piece.kind,
            captured,
            check: self.position.in_check(self.position.turn),
            before,
        });
        self.outcome = self.judge();
        Ok(self.history.last().expect("just pushed"))
    }

    /// Plays a move between two squares (a promotion needs its piece).
    pub fn play_squares(
        &mut self,
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    ) -> Result<&Played, MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        match self.position.find_move(from, to, promotion) {
            Some(mv) => self.play(mv),
            None => Err(MoveError::Illegal(format!("{from}{to}"))),
        }
    }

    /// Plays a move as written: SAN or from-to.
    pub fn play_text(&mut self, text: &str) -> Result<&Played, MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        let mv = notation::parse_move(&self.position, text)?;
        self.play(mv)
    }

    /// Takes the last move back (and whatever ended the game). `None` when there is none.
    pub fn undo(&mut self) -> Option<Played> {
        let played = self.history.pop()?;
        self.keys.pop();
        self.position = played.before.clone();
        self.outcome = None;
        Some(played)
    }

    /// The side given resigns; the other wins. Nothing once the game is over.
    pub fn resign(&mut self, color: Color) -> bool {
        if self.is_over() {
            return false;
        }
        self.outcome = Some(Outcome::Resignation {
            winner: color.other(),
        });
        true
    }

    /// Both sides agreed to a draw.
    pub fn agree_draw(&mut self) -> bool {
        if self.is_over() {
            return false;
        }
        self.outcome = Some(Outcome::Draw(DrawReason::Agreement));
        true
    }

    /// The pieces each side has lost, in the order of their worth: `captured(White)` are the
    /// white pieces taken by Black. Read off the board, so a promoted pawn counts as a pawn lost.
    pub fn captured(&self, color: Color) -> Vec<PieceKind> {
        let mut lost: Vec<PieceKind> = self
            .history
            .iter()
            .filter_map(|played| played.captured)
            .filter(|piece| piece.color == color)
            .map(|piece| piece.kind)
            .collect();
        lost.sort_by_key(|kind| std::cmp::Reverse(kind.value()));
        lost
    }

    /// White's material minus Black's, in pawns.
    pub fn material_balance(&self) -> i32 {
        self.position
            .pieces()
            .map(|(_, piece)| match piece.color {
                Color::White => piece.kind.value(),
                Color::Black => -piece.kind.value(),
            })
            .sum()
    }
}
