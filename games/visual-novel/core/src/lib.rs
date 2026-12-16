//! The visual novel's story, with no interface: what the person chose to start from, the
//! character the model made for them, the chapters (each a paragraph, a coloured ASCII picture
//! and three suggestions), the person's answers, and whose turn it is.

pub mod art;
pub mod moves;
pub mod setup;
pub mod story;

pub use art::{Art, Cell, Colour, Ink, MAX_COLUMNS, MAX_ROWS};
pub use moves::{Character, Move, parse};
pub use setup::{Energy, Length, Setup, World};
pub use story::{Answer, Kind, Page, Story, Turn};
