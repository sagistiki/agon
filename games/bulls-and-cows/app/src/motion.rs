//! How the page moves: a guess is written digit by digit, as by pen, then its marks are drawn
//! one by one; a win is circled. Played a moment behind the game, in order, so the model's quick
//! guesses are still seen being written.

use bulls_core::{Answer, Outcome};
use game_motion::{Line, slow};

use crate::session::{Event, State};

/// Seconds to write one digit, one mark, and the circle.
pub const DIGIT: f32 = 0.09;
pub const MARK: f32 = 0.08;
pub const CIRCLE: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// `quiet`: the person's own guess, already heard as they typed it.
    Write { index: usize, digits: usize, quiet: bool },
    Marks { index: usize, marks: usize },
    Circle,
}

/// A sound to make as the page moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Digit,
    Mark,
    End,
}

/// The marks an answer draws: one per bull and cow, or the dash of "no bulls, no cows".
pub fn marks(answer: Answer) -> usize {
    usize::from(answer.bulls + answer.cows).max(1)
}

#[derive(Default)]
pub struct Shown {
    line: Line<Act>,
    /// Every guess below this index is written whole.
    whole: usize,
    circled: bool,
    /// How much of the playing act has sounded already.
    sounded: usize,
}

impl Shown {
    /// Everything as it stands, at once (the first look, or a new game).
    pub fn catch_up(&mut self, state: &State) {
        self.line.clear();
        self.whole = state.game.guesses().len();
        self.circled = state.game.outcome().is_some_and(|o| !matches!(o, Outcome::Resigned(_)));
        self.sounded = 0;
    }

    pub fn hear(&mut self, event: &Event, state: &State, reduced: bool) {
        let pace = |s: f32| if reduced { 0.0 } else { s * slow() };
        match event {
            Event::Started => {
                self.line.clear();
                self.whole = 0;
                self.circled = false;
                self.sounded = 0;
            }
            Event::Guessed { index } => {
                let Some(guess) = state.game.guesses().get(*index) else { return };
                let digits = guess.code.len();
                let marks = marks(guess.answer);
                let quiet = guess.side == bulls_core::Side::Person;
                self.line.push(Act::Write { index: *index, digits, quiet }, pace(DIGIT * digits as f32));
                self.line.push(Act::Marks { index: *index, marks }, pace(MARK * marks as f32 + 0.04));
            }
            Event::Ended(Outcome::Won(_) | Outcome::Draw) => self.line.push(Act::Circle, pace(CIRCLE)),
            _ => {}
        }
    }

    /// Moves on to `now`; the sounds to make.
    pub fn advance(&mut self, now: f64) -> Vec<Cue> {
        let mut cues = Vec::new();
        loop {
            // What the playing act has drawn so far, sounded once each.
            if let Some((act, t)) = self.line.playing(now) {
                let (count, cue) = match *act {
                    Act::Write { quiet: true, .. } => (0, Cue::Digit),
                    Act::Write { digits, .. } => (digits, Cue::Digit),
                    Act::Marks { marks, .. } => (marks, Cue::Mark),
                    Act::Circle => (1, Cue::End),
                };
                let drawn = ((t * count as f32).ceil() as usize).min(count);
                for _ in self.sounded..drawn {
                    cues.push(cue);
                }
                self.sounded = self.sounded.max(drawn);
            }
            let stepped = self.line.step(now, 1.0);
            for act in stepped.ended {
                match act {
                    Act::Marks { index, .. } => self.whole = self.whole.max(index + 1),
                    Act::Circle => self.circled = true,
                    Act::Write { .. } => {}
                }
            }
            if stepped.began {
                self.sounded = 0;
                // A thing of no length is over at once: go on to the next.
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

    /// How much of guess `index` shows now: (digits, marks). `None` while it waits its turn.
    pub fn written(&self, index: usize, n: usize, answer: Answer, now: f64) -> Option<(usize, usize)> {
        if index < self.whole {
            return Some((n, marks(answer)));
        }
        match self.line.playing(now) {
            Some((Act::Write { index: i, digits, .. }, t)) if *i == index => Some((((t * *digits as f32).ceil() as usize).min(*digits), 0)),
            Some((Act::Marks { index: i, marks }, t)) if *i == index => Some((n, ((t * *marks as f32).ceil() as usize).min(*marks))),
            _ => None,
        }
    }

    /// How much of the circle round the cracking guess is drawn, 0 to 1.
    pub fn circle(&self, now: f64) -> f32 {
        if self.circled {
            return 1.0;
        }
        match self.line.playing(now) {
            Some((Act::Circle, t)) => t,
            _ => 0.0,
        }
    }
}
