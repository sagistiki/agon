//! How the board moves: each move's tile takes its glaze in turn (a swap clears the first tile
//! and glazes its mirror); at the end the winning chain lights tile by tile from one side to the
//! other. Shown a moment behind the game.

use game_motion::Line;
use hex_core::Outcome;

use crate::session::{Event, State};

/// Seconds to glaze a tile (the person's, the model's), and to light the chain.
pub const GLAZE_OWN: f32 = 0.13;
pub const GLAZE_OTHER: f32 = 0.2;
pub const CHAIN: f32 = 1.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Glaze { index: usize, by_model: bool },
    Chain,
}

/// A sound to make as the board moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Glaze { model: bool },
    Chain,
}

#[derive(Default)]
pub struct Shown {
    line: Line<Act>,
    /// Moves below this index are shown glazed.
    glazed: usize,
}

impl Shown {
    pub fn catch_up(&mut self, moves: usize) {
        self.line.clear();
        self.glazed = moves;
    }

    pub fn hear(&mut self, event: &Event, state: &State, pace: f32) {
        match event {
            Event::Played { index } => {
                let by_model = state.notes.get(*index).is_some_and(|n| n.by_model);
                self.line.push(Act::Glaze { index: *index, by_model }, pace * if by_model { GLAZE_OTHER } else { GLAZE_OWN });
            }
            Event::Ended(Outcome::Won(_)) => self.line.push(Act::Chain, pace * CHAIN),
            _ => {}
        }
    }

    pub fn advance(&mut self, now: f64) -> Vec<Cue> {
        let mut cues = Vec::new();
        loop {
            let hurry = if self.line.waiting() > 4 { 2.5 } else { 1.0 };
            let stepped = self.line.step(now, hurry);
            for act in stepped.ended {
                if let Act::Glaze { index, .. } = act {
                    self.glazed = self.glazed.max(index + 1);
                }
            }
            if stepped.began {
                match self.line.playing(now) {
                    Some((Act::Glaze { by_model, .. }, _)) => cues.push(Cue::Glaze { model: *by_model }),
                    Some((Act::Chain, _)) => cues.push(Cue::Chain),
                    None => {}
                }
                if self.line.playing(now).is_some_and(|(_, t)| t >= 1.0) {
                    continue;
                }
            }
            break;
        }
        cues
    }

    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    /// How far move `index`'s glaze has come, 0 to 1; None while it waits.
    pub fn glaze(&self, index: usize, now: f64) -> Option<f32> {
        if index < self.glazed {
            return Some(1.0);
        }
        match self.line.playing(now) {
            Some((Act::Glaze { index: i, .. }, t)) if *i == index => Some(t),
            _ => None,
        }
    }

    /// How far the chain has lit, 0 to 1, while it does.
    pub fn chain(&self, now: f64) -> Option<f32> {
        match self.line.playing(now) {
            Some((Act::Chain, t)) => Some(t),
            _ => None,
        }
    }
}
