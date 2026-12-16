//! Backgammon, from scratch: the board, the dice, the moves a roll allows, bearing off, and
//! how a game ends.
//!
//! Points are numbered as each player counts them, 24 down to 1: a player moves from high
//! numbers to low ones and bears off from points 6 to 1. A move is written "24/18", entering
//! from the bar "bar/20", bearing off "6/off".
//!
//! ```
//! use backgammon_core::{Game, Side};
//! let mut game = Game::with_rolls(Side::White, &[(3, 1)]);
//! game.play_text("8/5 6/5").unwrap();
//! assert_eq!(game.turn(), Side::Black);
//! ```

mod board;
mod game;

pub use board::{Board, Place, Side, Step};
pub use game::{Dice, Ending, Game, Happening, MoveError, Outcome, Turn};
