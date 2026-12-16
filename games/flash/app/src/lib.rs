//! Flash mode for Agon: the person's own Flash games (.swf), played inside Agon's window.
//!
//! Ruffle runs the movie and draws it with Agon's own GPU device, so a frame never leaves the GPU
//! on its way to the screen.

pub mod audio;
pub mod keys;
pub mod live;
pub mod movie;
pub mod pilot;
pub mod runner;
pub mod saves;
pub mod script;
pub mod session;
pub mod ui;

pub use ruffle_render::quality::StageQuality;
