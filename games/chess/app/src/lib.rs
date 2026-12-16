//! Chess against a model: the board, its pieces and sounds, and the MCP server inside it.

pub mod board;
pub mod live;
pub mod picture;
pub mod pieces;
pub mod session;
pub mod set3d;
/// The sounds, shared with the other games.
pub use game_sound as sound;
pub mod ui;
