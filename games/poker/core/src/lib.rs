//! Heads-up no-limit Texas hold'em, with no interface: the person and a model at one table,
//! the dealer being the program.
//!
//! A match starts with equal stacks. Each hand the dealer shuffles, the button posts the
//! small blind and the other the big one, two cards are dealt to each face down, and there
//! are four rounds of betting: before the flop (the button acts first), after the flop (three
//! cards face up), the turn and the river (one card each; the other acts first). A bet or
//! raise in a round is written as the total put in during that round. The best five of
//! seven cards wins at the showdown; a fold gives the pot away. The button passes each hand,
//! and the blinds double every so many hands. The match ends when one side has every chip.
//!
//! Cards are written rank then suit: `Ah`, `Td`, `7s` (ranks 2 to 9, T, J, Q, K, A; suits
//! c d h s).

mod cards;
mod ring;
mod table;

pub use cards::{Card, Category, Suit, Value, best, rank_char, rank_name, shuffled, value_of_five};
pub use ring::{PotWon, Ring, RingEnded, RingHand, RingHappening};
pub use table::{Action, ActError, Ended, Hand, Happening, Legal, Match, Settings, Side, Street};
