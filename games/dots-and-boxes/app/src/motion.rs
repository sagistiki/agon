//! How the board moves: each line's stick is laid down in turn, then the tiles of the boxes it
//! closed drop in; at the end the winner's tiles brighten in the order they were claimed. Shown
//! a moment behind the game, so a model's run of lines is seen one by one.

use dots_core::Outcome;
use game_motion::Line;

use crate::session::{Event, State};

/// Seconds to lay a stick (the person's, the model's), to drop a tile, to brighten the winner's.
pub const LAY_OWN: f32 = 0.13;
pub const LAY_OTHER: f32 = 0.2;
pub const FILL: f32 = 0.16;
pub const SHINE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Lay { index: usize },
    Fill { index: usize },
    Shine,
}

/// A sound to make as the board moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Stick,
    Tile,
    End,
}

#[derive(Default)]
pub struct Shown {
    line: Line<Act>,
    /// Lines below this index have their stick down.
    laid: usize,
    /// Lines below this index have their tiles in.
    filled: usize,
}

impl Shown {
    /// Everything as it stands, at once.
    pub fn catch_up(&mut self, lines: usize) {
        self.line.clear();
        self.laid = lines;
        self.filled = lines;
    }

    pub fn hear(&mut self, event: &Event, state: &State, pace: f32) {
        match event {
            Event::Drawn { index } => {
                let Some(drawn) = state.game.moves().get(*index) else { return };
                let by_model = state.notes.get(*index).is_some_and(|n| n.by_model);
                self.line.push(Act::Lay { index: *index }, pace * if by_model { LAY_OTHER } else { LAY_OWN });
                if !drawn.boxes.is_empty() {
                    self.line.push(Act::Fill { index: *index }, pace * FILL);
                }
            }
            Event::Ended(Outcome::Won(_) | Outcome::Draw) => self.line.push(Act::Shine, pace * SHINE),
            _ => {}
        }
    }

    /// Moves on to `now`; the sounds to make.
    pub fn advance(&mut self, now: f64) -> Vec<Cue> {
        let mut cues = Vec::new();
        loop {
            let hurry = if self.line.waiting() > 4 { 2.5 } else { 1.0 };
            let stepped = self.line.step(now, hurry);
            for act in stepped.ended {
                match act {
                    Act::Lay { index } => {
                        self.laid = self.laid.max(index + 1);
                        cues.push(Cue::Stick);
                    }
                    Act::Fill { index } => {
                        self.filled = self.filled.max(index + 1);
                        cues.push(Cue::Tile);
                    }
                    Act::Shine => {}
                }
            }
            if stepped.began {
                if matches!(self.line.playing(now), Some((Act::Shine, _))) {
                    cues.push(Cue::End);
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

    /// How far line `index`'s stick is down, 0 to 1; None while it waits its turn.
    pub fn stick(&self, index: usize, now: f64) -> Option<f32> {
        if index < self.laid {
            return Some(1.0);
        }
        match self.line.playing(now) {
            Some((Act::Lay { index: i }, t)) if *i == index => Some(t),
            _ => None,
        }
    }

    /// How far the tiles line `index` closed have dropped in, 0 to 1; None while they wait.
    pub fn tiles(&self, index: usize, now: f64) -> Option<f32> {
        if index < self.filled {
            return Some(1.0);
        }
        match self.line.playing(now) {
            Some((Act::Fill { index: i }, t)) if *i == index => Some(t),
            _ => None,
        }
    }

    /// The boxes `side` holds on the board as shown: only tiles that have come down.
    pub fn boxes(&self, state: &State, side: dots_core::Side, now: f64) -> u8 {
        let moves = state.game.moves();
        moves
            .iter()
            .enumerate()
            .filter(|(i, d)| d.side == side && self.tiles(*i, now) == Some(1.0))
            .map(|(_, d)| d.boxes.len() as u8)
            .sum()
    }

    /// How far the winner's tiles have brightened, 0 to 1, while they do.
    pub fn shine(&self, now: f64) -> Option<f32> {
        match self.line.playing(now) {
            Some((Act::Shine, t)) => Some(t),
            _ => None,
        }
    }
}
