//! How the board moves: each move's stone is set down in turn, then the stones it took fade
//! off the board. Shown a moment behind the game.

use game_motion::Line;

use crate::session::{Event, State};

/// Seconds to set a stone down (the person's, the model's), and to take stones off.
pub const PLACE_OWN: f32 = 0.12;
pub const PLACE_OTHER: f32 = 0.2;
pub const TAKE: f32 = 0.32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Move `index`'s stone comes down (a pass passes at once).
    Place { index: usize, by_model: bool, stone: bool },
    /// The stones move `index` took fade off.
    Take { index: usize },
}

/// A sound to make as the board moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Stone { model: bool },
    Take { stones: usize },
}

#[derive(Default)]
pub struct Shown {
    line: Line<Act>,
    /// Moves below this index have their stone shown.
    placed: usize,
    /// Moves below this index have their captures gone too.
    done: usize,
}

impl Shown {
    pub fn catch_up(&mut self, moves: usize) {
        self.line.clear();
        self.placed = moves;
        self.done = moves;
    }

    pub fn hear(&mut self, event: &Event, state: &State, pace: f32) {
        if let Event::Played { index } = event {
            let by_model = state.notes.get(*index).is_some_and(|n| n.by_model);
            let Some(played) = state.game.moves().get(*index) else {
                return;
            };
            let stone = matches!(played.mv, go_core::Move::Play(_));
            let seconds = if stone { pace * if by_model { PLACE_OTHER } else { PLACE_OWN } } else { 0.0 };
            self.line.push(Act::Place { index: *index, by_model, stone }, seconds);
            if !played.captured.is_empty() {
                self.line.push(Act::Take { index: *index }, pace * TAKE);
            }
        }
    }

    pub fn advance(&mut self, now: f64, state: &State) -> Vec<Cue> {
        let mut cues = Vec::new();
        loop {
            let hurry = if self.line.waiting() > 4 { 2.5 } else { 1.0 };
            let stepped = self.line.step(now, hurry);
            for act in stepped.ended {
                match act {
                    Act::Place { index, .. } => {
                        self.placed = self.placed.max(index + 1);
                        let takes = state.game.moves().get(index).is_some_and(|m| !m.captured.is_empty());
                        if !takes {
                            self.done = self.done.max(index + 1);
                        }
                    }
                    Act::Take { index } => {
                        self.done = self.done.max(index + 1);
                    }
                }
            }
            if stepped.began {
                match self.line.playing(now) {
                    Some((Act::Place { by_model, stone: true, .. }, _)) => cues.push(Cue::Stone { model: *by_model }),
                    Some((Act::Take { index }, _)) => {
                        let stones = state.game.moves().get(*index).map_or(0, |m| m.captured.len());
                        cues.push(Cue::Take { stones });
                    }
                    _ => {}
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

    /// Moves below this index show their stone.
    pub fn placed(&self) -> usize {
        self.placed
    }

    /// Moves below this index have their captures gone.
    pub fn done(&self) -> usize {
        self.done
    }

    /// How far move `index`'s stone has come down, 0 to 1, while it does.
    pub fn placing(&self, index: usize, now: f64) -> Option<f32> {
        match self.line.playing(now) {
            Some((Act::Place { index: i, .. }, t)) if *i == index => Some(t),
            _ => None,
        }
    }

    /// How far move `index`'s captures have faded off, 0 to 1, while they do.
    pub fn taking(&self, index: usize, now: f64) -> Option<f32> {
        match self.line.playing(now) {
            Some((Act::Take { index: i }, t)) if *i == index => Some(t),
            _ => None,
        }
    }
}
