//! The rules of sea battle, with no interface.
//!
//! Two sides each hide a fleet on their own waters, ten columns `a` to `j` by ten rows `1` to
//! `10`, and take turns shooting at one square of the other's waters. A shot is a miss, a hit,
//! or a hit that sinks a ship (every square of it hit), and the shooter is told which ship.
//! Sinking the whole fleet wins.
//!
//! Two fleets ([`Fleet`]):
//! - **Classic**: carrier 5, battleship 4, cruiser 3, submarine 3, destroyer 2. Ships may
//!   touch but not overlap. One shot a turn.
//! - **Ten ships**, as played on paper: one of 4, two of 3, three of 2, four of 1. Ships may
//!   not touch, not even at a corner. A hit earns another shot.
//!
//! ```
//! use sea_battle_core::{Fleet, Game, Side, Square};
//! let mut game = Game::new(Fleet::Classic, 7);
//! game.set_ready(Side::One);
//! game.set_ready(Side::Two);
//! let result = game.shoot(Side::One, Square::parse("e5").unwrap()).unwrap();
//! assert!(result.is_miss() || result.is_hit());
//! ```

mod game;
mod waters;

pub use game::{Game, Outcome, Shot, ShotError};
pub use waters::{Fleet, Mark, Result as ShotResult, Ship, ShipKind, Side, Square, Waters};
