//! A position: the board, whose turn it is, and what the rules remember (castling rights, the
//! en passant square, the two counters). Legal moves are made here.

use std::fmt;

use crate::types::{Color, Move, MoveKind, Piece, PieceKind, Square};

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Which castlings are still allowed by the moves made so far.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub struct Castling {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

impl Castling {
    pub fn kingside(&self, color: Color) -> bool {
        match color {
            Color::White => self.white_kingside,
            Color::Black => self.black_kingside,
        }
    }

    pub fn queenside(&self, color: Color) -> bool {
        match color {
            Color::White => self.white_queenside,
            Color::Black => self.black_queenside,
        }
    }

    fn clear(&mut self, color: Color) {
        match color {
            Color::White => {
                self.white_kingside = false;
                self.white_queenside = false;
            }
            Color::Black => {
                self.black_kingside = false;
                self.black_queenside = false;
            }
        }
    }

    /// A rook left its corner, or was taken there.
    fn touch_corner(&mut self, square: Square) {
        match square.0 {
            0 => self.white_queenside = false,
            7 => self.white_kingside = false,
            56 => self.black_queenside = false,
            63 => self.black_kingside = false,
            _ => {}
        }
    }

    fn any(&self) -> bool {
        self.white_kingside || self.white_queenside || self.black_kingside || self.black_queenside
    }
}

/// Why a FEN was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FenError(pub String);

impl fmt::Display for FenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bad FEN: {}", self.0)
    }
}

impl std::error::Error for FenError {}

fn bad<T>(why: impl Into<String>) -> Result<T, FenError> {
    Err(FenError(why.into()))
}

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Position {
    board: [Option<Piece>; 64],
    pub turn: Color,
    pub castling: Castling,
    /// The square a pawn just skipped with a double step.
    pub en_passant: Option<Square>,
    /// Half moves since a pawn moved or a piece was taken (the fifty-move rule).
    pub halfmove_clock: u32,
    pub fullmove_number: u32,
}

const KNIGHT_STEPS: [(i8, i8); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];
const KING_STEPS: [(i8, i8); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
const ROOK_RAYS: [(i8, i8); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const BISHOP_RAYS: [(i8, i8); 4] = [(1, 1), (-1, 1), (-1, -1), (1, -1)];

impl Position {
    /// The first position of a game.
    pub fn start() -> Position {
        Position::from_fen(START_FEN).expect("the start position is a good FEN")
    }

    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        self.board[square.index()]
    }

    /// Every piece on the board with its square, from a1 to h8.
    pub fn pieces(&self) -> impl Iterator<Item = (Square, Piece)> + '_ {
        Square::all().filter_map(|sq| self.piece_at(sq).map(|p| (sq, p)))
    }

    pub fn king_square(&self, color: Color) -> Option<Square> {
        let king = Piece::new(color, PieceKind::King);
        Square::all().find(|&sq| self.piece_at(sq) == Some(king))
    }

    // ---- FEN ----

    /// Reads a position from Forsyth-Edwards Notation. The last two fields (the counters) may
    /// be left out. A position the game could not go on from (no king, a pawn on the last
    /// rank, the side not to move already in check) is refused.
    pub fn from_fen(fen: &str) -> Result<Position, FenError> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() < 4 || fields.len() > 6 {
            return bad("expected 4 to 6 fields");
        }
        let mut board = [None; 64];
        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 {
            return bad("the board needs 8 ranks");
        }
        for (i, row) in ranks.iter().enumerate() {
            let rank = 7 - i as u8;
            let mut file = 0u8;
            for c in row.chars() {
                if let Some(skip) = c.to_digit(10) {
                    if skip == 0 || skip > 8 {
                        return bad(format!("bad count '{c}' in rank {}", rank + 1));
                    }
                    file += skip as u8;
                } else if let Some(piece) = Piece::from_fen_char(c) {
                    if file >= 8 {
                        return bad(format!("rank {} is too long", rank + 1));
                    }
                    board[Square::new(file, rank).index()] = Some(piece);
                    file += 1;
                } else {
                    return bad(format!("unknown piece '{c}'"));
                }
                if file > 8 {
                    return bad(format!("rank {} is too long", rank + 1));
                }
            }
            if file != 8 {
                return bad(format!("rank {} is too short", rank + 1));
            }
        }
        let turn = match fields[1] {
            "w" | "W" => Color::White,
            "b" | "B" => Color::Black,
            other => return bad(format!("side to move '{other}'")),
        };
        let mut castling = Castling::default();
        if fields[2] != "-" {
            for c in fields[2].chars() {
                match c {
                    'K' => castling.white_kingside = true,
                    'Q' => castling.white_queenside = true,
                    'k' => castling.black_kingside = true,
                    'q' => castling.black_queenside = true,
                    other => return bad(format!("castling right '{other}'")),
                }
            }
        }
        let en_passant = match fields[3] {
            "-" => None,
            name => match Square::parse(name) {
                Some(sq) => Some(sq),
                None => return bad(format!("en passant square '{name}'")),
            },
        };
        let halfmove_clock = match fields.get(4) {
            Some(text) => text
                .parse()
                .map_err(|_| FenError(format!("halfmove clock '{text}'")))?,
            None => 0,
        };
        let fullmove_number = match fields.get(5) {
            Some(text) => text
                .parse::<u32>()
                .map_err(|_| FenError(format!("move number '{text}'")))?
                .max(1),
            None => 1,
        };
        let mut position = Position {
            board,
            turn,
            castling,
            en_passant,
            halfmove_clock,
            fullmove_number,
        };
        position.check_sane()?;
        Ok(position)
    }

    /// What a FEN may claim that the board does not hold is dropped; what no game can hold is refused.
    fn check_sane(&mut self) -> Result<(), FenError> {
        for color in [Color::White, Color::Black] {
            let kings = self
                .pieces()
                .filter(|(_, p)| *p == Piece::new(color, PieceKind::King))
                .count();
            if kings != 1 {
                return bad(format!("{} must have one king, has {kings}", color.name()));
            }
        }
        if self
            .pieces()
            .any(|(sq, p)| p.kind == PieceKind::Pawn && (sq.rank() == 0 || sq.rank() == 7))
        {
            return bad("a pawn stands on the first or last rank");
        }
        if self.in_check(self.turn.other()) {
            return bad("the side that just moved is in check");
        }
        // Castling rights hold only with the king and rook at home.
        let home = |color: Color, file: u8, kind: PieceKind| {
            self.piece_at(Square::new(file, color.home_rank())) == Some(Piece::new(color, kind))
        };
        let c = Castling {
            white_kingside: self.castling.white_kingside
                && home(Color::White, 4, PieceKind::King)
                && home(Color::White, 7, PieceKind::Rook),
            white_queenside: self.castling.white_queenside
                && home(Color::White, 4, PieceKind::King)
                && home(Color::White, 0, PieceKind::Rook),
            black_kingside: self.castling.black_kingside
                && home(Color::Black, 4, PieceKind::King)
                && home(Color::Black, 7, PieceKind::Rook),
            black_queenside: self.castling.black_queenside
                && home(Color::Black, 4, PieceKind::King)
                && home(Color::Black, 0, PieceKind::Rook),
        };
        self.castling = c;
        // An en passant square holds only behind a pawn that could just have stepped two.
        if let Some(sq) = self.en_passant {
            let mover = self.turn.other();
            let expected_rank = if mover == Color::White { 2 } else { 5 };
            let pawn_square = sq.offset(0, mover.forward());
            let behind = sq.offset(0, -mover.forward());
            let good = sq.rank() == expected_rank
                && self.piece_at(sq).is_none()
                && pawn_square.and_then(|s| self.piece_at(s))
                    == Some(Piece::new(mover, PieceKind::Pawn))
                && behind.is_some_and(|s| self.piece_at(s).is_none());
            if !good {
                self.en_passant = None;
            }
        }
        Ok(())
    }

    pub fn to_fen(&self) -> String {
        let mut out = String::with_capacity(90);
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                match self.piece_at(Square::new(file, rank)) {
                    Some(piece) => {
                        if empty > 0 {
                            out.push(char::from_digit(empty, 10).unwrap());
                            empty = 0;
                        }
                        out.push(piece.fen_char());
                    }
                    None => empty += 1,
                }
            }
            if empty > 0 {
                out.push(char::from_digit(empty, 10).unwrap());
            }
            if rank > 0 {
                out.push('/');
            }
        }
        out.push(' ');
        out.push(if self.turn == Color::White { 'w' } else { 'b' });
        out.push(' ');
        if self.castling.any() {
            for (on, c) in [
                (self.castling.white_kingside, 'K'),
                (self.castling.white_queenside, 'Q'),
                (self.castling.black_kingside, 'k'),
                (self.castling.black_queenside, 'q'),
            ] {
                if on {
                    out.push(c);
                }
            }
        } else {
            out.push('-');
        }
        out.push(' ');
        match self.en_passant {
            Some(sq) => out.push_str(&sq.to_string()),
            None => out.push('-'),
        }
        out.push_str(&format!(
            " {} {}",
            self.halfmove_clock, self.fullmove_number
        ));
        out
    }

    /// The board as eight lines of text, the eighth rank on top, with coordinates.
    pub fn ascii(&self) -> String {
        let mut out = String::new();
        for rank in (0..8).rev() {
            out.push((b'1' + rank) as char);
            out.push(' ');
            for file in 0..8 {
                out.push(' ');
                out.push(match self.piece_at(Square::new(file, rank)) {
                    Some(piece) => piece.fen_char(),
                    None => '.',
                });
            }
            out.push('\n');
        }
        out.push_str("   a b c d e f g h");
        out
    }

    // ---- attacks ----

    /// Whether a piece of `by` attacks the square.
    pub fn is_attacked(&self, square: Square, by: Color) -> bool {
        let is = |sq: Option<Square>, kind: PieceKind| {
            sq.and_then(|s| self.piece_at(s)) == Some(Piece::new(by, kind))
        };
        // A pawn of `by` attacks from the rank behind the square, as that pawn walks.
        let back = -by.forward();
        if is(square.offset(-1, back), PieceKind::Pawn)
            || is(square.offset(1, back), PieceKind::Pawn)
        {
            return true;
        }
        if KNIGHT_STEPS
            .iter()
            .any(|&(f, r)| is(square.offset(f, r), PieceKind::Knight))
        {
            return true;
        }
        if KING_STEPS
            .iter()
            .any(|&(f, r)| is(square.offset(f, r), PieceKind::King))
        {
            return true;
        }
        let ray_hits = |rays: &[(i8, i8); 4], straight: PieceKind| {
            rays.iter().any(|&(f, r)| {
                let mut at = square.offset(f, r);
                while let Some(sq) = at {
                    if let Some(piece) = self.piece_at(sq) {
                        return piece.color == by
                            && (piece.kind == straight || piece.kind == PieceKind::Queen);
                    }
                    at = sq.offset(f, r);
                }
                false
            })
        };
        ray_hits(&ROOK_RAYS, PieceKind::Rook) || ray_hits(&BISHOP_RAYS, PieceKind::Bishop)
    }

    /// Whether that colour's king is attacked.
    pub fn in_check(&self, color: Color) -> bool {
        self.king_square(color)
            .is_some_and(|sq| self.is_attacked(sq, color.other()))
    }

    // ---- moves ----

    /// Moves that follow how the pieces move, before asking whether the king is left in check.
    fn pseudo_legal_moves(&self, out: &mut Vec<Move>) {
        let us = self.turn;
        for (from, piece) in self.pieces() {
            if piece.color != us {
                continue;
            }
            match piece.kind {
                PieceKind::Pawn => self.pawn_moves(from, out),
                PieceKind::Knight => self.step_moves(from, &KNIGHT_STEPS, out),
                PieceKind::King => {
                    self.step_moves(from, &KING_STEPS, out);
                    self.castle_moves(from, out);
                }
                PieceKind::Bishop => self.ray_moves(from, &BISHOP_RAYS, out),
                PieceKind::Rook => self.ray_moves(from, &ROOK_RAYS, out),
                PieceKind::Queen => {
                    self.ray_moves(from, &BISHOP_RAYS, out);
                    self.ray_moves(from, &ROOK_RAYS, out);
                }
            }
        }
    }

    fn push_to(&self, from: Square, to: Square, out: &mut Vec<Move>) -> bool {
        match self.piece_at(to) {
            None => {
                out.push(Move {
                    from,
                    to,
                    promotion: None,
                    kind: MoveKind::Quiet,
                });
                true
            }
            Some(piece) => {
                if piece.color != self.turn {
                    out.push(Move {
                        from,
                        to,
                        promotion: None,
                        kind: MoveKind::Capture,
                    });
                }
                false
            }
        }
    }

    fn step_moves(&self, from: Square, steps: &[(i8, i8); 8], out: &mut Vec<Move>) {
        for &(f, r) in steps {
            if let Some(to) = from.offset(f, r) {
                self.push_to(from, to, out);
            }
        }
    }

    fn ray_moves(&self, from: Square, rays: &[(i8, i8); 4], out: &mut Vec<Move>) {
        for &(f, r) in rays {
            let mut at = from.offset(f, r);
            while let Some(to) = at {
                if !self.push_to(from, to, out) {
                    break;
                }
                at = to.offset(f, r);
            }
        }
    }

    fn pawn_moves(&self, from: Square, out: &mut Vec<Move>) {
        let us = self.turn;
        let forward = us.forward();
        let last_rank = us.other().home_rank();
        let push = |to: Square, kind: MoveKind, out: &mut Vec<Move>| {
            if to.rank() == last_rank {
                for promotion in PieceKind::PROMOTIONS {
                    out.push(Move {
                        from,
                        to,
                        promotion: Some(promotion),
                        kind,
                    });
                }
            } else {
                out.push(Move {
                    from,
                    to,
                    promotion: None,
                    kind,
                });
            }
        };
        if let Some(one) = from.offset(0, forward)
            && self.piece_at(one).is_none()
        {
            push(one, MoveKind::Quiet, out);
            let start_rank = if us == Color::White { 1 } else { 6 };
            if from.rank() == start_rank
                && let Some(two) = one.offset(0, forward)
                && self.piece_at(two).is_none()
            {
                push(two, MoveKind::DoublePush, out);
            }
        }
        for side in [-1, 1] {
            let Some(to) = from.offset(side, forward) else {
                continue;
            };
            match self.piece_at(to) {
                Some(piece) if piece.color != us => push(to, MoveKind::Capture, out),
                None if self.en_passant == Some(to) => push(to, MoveKind::EnPassant, out),
                _ => {}
            }
        }
    }

    fn castle_moves(&self, from: Square, out: &mut Vec<Move>) {
        let us = self.turn;
        let rank = us.home_rank();
        if from != Square::new(4, rank) {
            return;
        }
        let them = us.other();
        let empty = |file: u8| self.piece_at(Square::new(file, rank)).is_none();
        let safe = |file: u8| !self.is_attacked(Square::new(file, rank), them);
        let rook_home =
            |file: u8| self.piece_at(Square::new(file, rank)) == Some(Piece::new(us, PieceKind::Rook));
        if self.castling.kingside(us)
            && rook_home(7)
            && empty(5)
            && empty(6)
            && safe(4)
            && safe(5)
            && safe(6)
        {
            out.push(Move {
                from,
                to: Square::new(6, rank),
                promotion: None,
                kind: MoveKind::CastleKingside,
            });
        }
        if self.castling.queenside(us)
            && rook_home(0)
            && empty(1)
            && empty(2)
            && empty(3)
            && safe(4)
            && safe(3)
            && safe(2)
        {
            out.push(Move {
                from,
                to: Square::new(2, rank),
                promotion: None,
                kind: MoveKind::CastleQueenside,
            });
        }
    }

    /// Every move the side to move may make.
    pub fn legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::with_capacity(48);
        self.pseudo_legal_moves(&mut moves);
        let us = self.turn;
        moves.retain(|&mv| {
            let mut next = self.clone();
            next.apply(mv);
            !next.in_check(us)
        });
        moves
    }

    /// The legal moves of the piece on one square.
    pub fn legal_moves_from(&self, from: Square) -> Vec<Move> {
        self.legal_moves()
            .into_iter()
            .filter(|mv| mv.from == from)
            .collect()
    }

    /// Finds the legal move between two squares (a promotion needs its piece).
    pub fn find_move(
        &self,
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    ) -> Option<Move> {
        self.legal_moves()
            .into_iter()
            .find(|mv| mv.from == from && mv.to == to && mv.promotion == promotion)
    }

    /// The position after a legal move, or `None` when the move is not legal here.
    pub fn play(&self, mv: Move) -> Option<Position> {
        self.legal_moves().contains(&mv).then(|| {
            let mut next = self.clone();
            next.apply(mv);
            next
        })
    }

    /// Makes a move the generator produced. The move is trusted: use `play` for one that is not.
    pub(crate) fn apply(&mut self, mv: Move) {
        let us = self.turn;
        let piece = self.board[mv.from.index()]
            .take()
            .expect("a move starts on a piece");
        let mut resets_clock = piece.kind == PieceKind::Pawn;
        match mv.kind {
            MoveKind::EnPassant => {
                // The pawn taken stands beside the start square, on the target's file.
                let taken = Square::new(mv.to.file(), mv.from.rank());
                self.board[taken.index()] = None;
                resets_clock = true;
            }
            MoveKind::CastleKingside => {
                let rank = us.home_rank();
                let rook = self.board[Square::new(7, rank).index()].take();
                self.board[Square::new(5, rank).index()] = rook;
            }
            MoveKind::CastleQueenside => {
                let rank = us.home_rank();
                let rook = self.board[Square::new(0, rank).index()].take();
                self.board[Square::new(3, rank).index()] = rook;
            }
            _ => {}
        }
        if self.board[mv.to.index()].is_some() {
            resets_clock = true;
            self.castling.touch_corner(mv.to);
        }
        self.board[mv.to.index()] = Some(match mv.promotion {
            Some(kind) => Piece::new(us, kind),
            None => piece,
        });
        if piece.kind == PieceKind::King {
            self.castling.clear(us);
        }
        self.castling.touch_corner(mv.from);
        self.en_passant = (mv.kind == MoveKind::DoublePush)
            .then(|| Square::new(mv.from.file(), (mv.from.rank() + mv.to.rank()) / 2));
        self.halfmove_clock = if resets_clock {
            0
        } else {
            self.halfmove_clock + 1
        };
        if us == Color::Black {
            self.fullmove_number += 1;
        }
        self.turn = us.other();
    }

    /// Whether an en passant capture is really there to be made (for counting repetitions:
    /// two positions differ only if the capture is possible in one of them).
    pub fn en_passant_possible(&self) -> bool {
        self.en_passant.is_some()
            && self
                .legal_moves()
                .iter()
                .any(|mv| mv.kind == MoveKind::EnPassant)
    }

    /// Neither side has the pieces to give mate: bare kings, a lone knight or bishop, or
    /// bishops that all stand on squares of one colour.
    pub fn insufficient_material(&self) -> bool {
        let mut knights = 0;
        let mut light_bishops = 0;
        let mut dark_bishops = 0;
        for (sq, piece) in self.pieces() {
            match piece.kind {
                PieceKind::King => {}
                PieceKind::Knight => knights += 1,
                PieceKind::Bishop => {
                    if sq.is_light() {
                        light_bishops += 1;
                    } else {
                        dark_bishops += 1;
                    }
                }
                _ => return false,
            }
        }
        let bishops = light_bishops + dark_bishops;
        match (knights, bishops) {
            (0, 0) | (1, 0) => true,
            (0, _) => light_bishops == 0 || dark_bishops == 0,
            _ => false,
        }
    }

    /// Counts the leaves of the move tree to a depth: the standard test of a move generator.
    pub fn perft(&self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = self.legal_moves();
        if depth == 1 {
            return moves.len() as u64;
        }
        moves
            .into_iter()
            .map(|mv| {
                let mut next = self.clone();
                next.apply(mv);
                next.perft(depth - 1)
            })
            .sum()
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_fen())
    }
}
