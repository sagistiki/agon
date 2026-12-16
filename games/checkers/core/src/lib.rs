//! The rules of checkers on an 8x8 board, with no interface.
//!
//! Two ways of playing ([`Rules`]):
//! - **Flying kings**, as most people play it in Israel: men move one square diagonally
//!   forward and take forward and backward; a king moves and takes along a whole diagonal;
//!   a man that reaches the last row during a capture becomes a king at once and goes on
//!   taking as one. White moves first.
//! - **English checkers**: men move and take forward only; a king moves and takes one square
//!   in any direction; a man that reaches the last row is crowned and its move ends there.
//!   Black moves first.
//!
//! In both, taking is compulsory, any capture may be chosen (not necessarily the longest), a
//! capture goes on while it can, and a piece may not be jumped twice in one move; the
//! pieces taken leave the board when the move is over. A side with no move loses.
//!
//! Squares are written as in chess, a1 to h8; White starts on rows 1 to 3, Black on 6 to 8,
//! on the dark squares (a1 is dark). A move is written `c3-d4`, a capture `c3xe5`, and a
//! capture of several pieces with every landing square: `c3xe5xg7`.
//!
//! ```
//! use checkers_core::{Game, Rules};
//! let mut game = Game::new(Rules::Flying);
//! game.play_text("c3-d4").unwrap();
//! assert_eq!(game.history().len(), 1);
//! ```

mod board;
mod game;

pub use board::{Board, Move, Piece, Side, Square};
pub use game::{Ending, Game, MoveError, Outcome, Played, Rules};
