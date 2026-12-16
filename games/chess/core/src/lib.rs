//! Chess, from scratch: the board, the legal moves, how a game ends, and the notations
//! people and programs use for it (FEN, SAN, PGN).
//!
//! ```
//! use chess_core::Game;
//! let mut game = Game::new();
//! for mv in ["f3", "e5", "g4", "Qh4#"] {
//!     game.play_text(mv).unwrap();
//! }
//! assert_eq!(game.outcome().unwrap().pgn(), "0-1");
//! ```

mod game;
mod notation;
pub mod pgn;
mod position;
mod types;

pub use game::{DrawReason, Game, Outcome, Played};
pub use notation::{MoveError, parse_move, san};
pub use position::{Castling, FenError, Position, START_FEN};
pub use types::{Color, Move, MoveKind, Piece, PieceKind, Square};
