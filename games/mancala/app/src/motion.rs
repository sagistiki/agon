//! What the board shows: the game a moment behind, stone by stone. A sowing lifts the
//! stones from their pit, then drops them one at a time into the places after it; a capture
//! slides the two pits into the store; the end sweeps every row into its store. Each stone
//! keeps its own identity (and colour), so the window can move it from where it was to where
//! it lands. Nothing here draws.

use std::collections::HashMap;

use game_motion::Line;
use mancala_core::{Board, Outcome, Side, Sown, Spot};

use crate::picture::spots;

/// The board as it is shown: which stones lie where, and the ones in the air.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub at: HashMap<Spot, Vec<usize>>,
    /// The stones lifted from a pit and not yet dropped, and that pit.
    pub hand: Vec<usize>,
    pub from: Option<Spot>,
    /// The pit sown from last, and where its last stone fell.
    pub last: Option<(Spot, Spot)>,
    pub result: Option<String>,
    pub over: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Lift { from: Spot },
    Drop { to: Spot, last: bool },
    Capture { landed: Spot, across: Spot, store: Spot },
    Sweep,
    Over { words: String },
}

impl Act {
    pub fn seconds(&self) -> f32 {
        match self {
            Act::Lift { .. } => 0.16,
            Act::Drop { .. } => 0.085,
            Act::Capture { .. } => 0.4,
            Act::Sweep => 0.55,
            Act::Over { .. } => 0.1,
        }
    }
}

/// Something for the ear: a stone landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Lift,
    Stone,
    Gather,
}

pub struct Shown {
    pub view: View,
    line: Line<Act>,
    pub revision: u64,
}

impl Default for Shown {
    fn default() -> Self {
        Shown::new()
    }
}

impl Shown {
    pub fn new() -> Shown {
        Shown { view: View::default(), line: Line::new(), revision: 1 }
    }

    /// The board as it stands, with nothing to play; the stones numbered spot by spot.
    pub fn catch_up(&mut self, board: &Board, last: Option<&Sown>) {
        self.line.clear();
        let mut at = HashMap::new();
        let mut id = 0;
        for spot in spots() {
            let n = board.at(spot) as usize;
            at.insert(spot, (id..id + n).collect());
            id += n;
        }
        self.view = View {
            at,
            hand: Vec::new(),
            from: None,
            last: last.and_then(|s| s.path.last().map(|l| (Spot::Pit(s.side, s.pit), *l))),
            result: None,
            over: false,
        };
        self.revision += 1;
    }

    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    fn push(&mut self, act: Act, scale: f32) {
        let seconds = act.seconds() * scale;
        self.line.push(act, seconds);
    }

    pub fn hear(&mut self, sown: &Sown, scale: f32) {
        self.push(Act::Lift { from: Spot::Pit(sown.side, sown.pit) }, scale);
        let n = sown.path.len();
        for (i, to) in sown.path.iter().enumerate() {
            self.push(Act::Drop { to: *to, last: i + 1 == n }, scale);
        }
        if let Some((landed, across, _)) = sown.capture {
            self.push(Act::Capture { landed, across, store: Spot::Store(sown.side) }, scale);
        }
        if sown.swept.is_some() {
            self.push(Act::Sweep, scale);
        }
    }

    pub fn ended(&mut self, outcome: &Outcome, viewer: Side, names: [&str; 2], scale: f32) {
        let words = match outcome {
            Outcome::Stores { winner, first, second } => {
                let lead = match winner {
                    Some(w) => format!("{} win{}", names[*w as usize], if names[*w as usize] == "You" { "" } else { "s" }),
                    None => "A draw".to_owned(),
                };
                let (a, b) = if viewer == Side::First { (first, second) } else { (second, first) };
                format!("{lead}, {a} to {b}")
            }
            Outcome::Resigned(s) => format!("{} resigned", names[*s as usize]),
        };
        self.push(Act::Over { words }, scale);
    }

    /// Moves the show on; returns what should be heard.
    pub fn advance(&mut self, now: f64) -> Vec<Cue> {
        let mut cues = Vec::new();
        for _ in 0..512 {
            let hurry = match self.line.waiting() {
                0..=6 => 1.0,
                7..=20 => 1.6,
                _ => 3.0,
            };
            let stepped = self.line.step(now, hurry);
            if !stepped.began {
                break;
            }
            let seconds = self.line.playing_seconds().unwrap_or(0.0);
            if let Some((act, _)) = self.line.playing(now) {
                let act = act.clone();
                self.begin(&act, &mut cues);
                self.revision += 1;
            }
            if seconds > 0.0 {
                break;
            }
        }
        cues
    }

    fn begin(&mut self, act: &Act, cues: &mut Vec<Cue>) {
        let v = &mut self.view;
        match act {
            Act::Lift { from } => {
                v.hand = std::mem::take(v.at.entry(*from).or_default());
                v.from = Some(*from);
                cues.push(Cue::Lift);
            }
            Act::Drop { to, last } => {
                if let Some(id) = v.hand.pop() {
                    v.at.entry(*to).or_default().push(id);
                }
                if *last {
                    if let Some(from) = v.from.take() {
                        v.last = Some((from, *to));
                    }
                    v.hand.clear();
                }
                cues.push(Cue::Stone);
            }
            Act::Capture { landed, across, store } => {
                let mut taken = std::mem::take(v.at.entry(*landed).or_default());
                taken.append(v.at.entry(*across).or_default());
                v.at.entry(*store).or_default().append(&mut taken);
                cues.push(Cue::Gather);
            }
            Act::Sweep => {
                for side in [Side::First, Side::Second] {
                    let mut taken = Vec::new();
                    for i in 0..mancala_core::PITS as u8 {
                        taken.append(v.at.entry(Spot::Pit(side, i)).or_default());
                    }
                    v.at.entry(Spot::Store(side)).or_default().append(&mut taken);
                }
                cues.push(Cue::Gather);
            }
            Act::Over { words } => {
                v.over = true;
                v.result = Some(words.clone());
            }
        }
    }

    /// How many stones the view shows in a spot.
    pub fn count(&self, spot: Spot) -> usize {
        self.view.at.get(&spot).map_or(0, Vec::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mancala_core::Game;

    #[test]
    fn a_whole_game_is_shown_and_ends_where_the_game_does() {
        let mut game = Game::new(4);
        let mut shown = Shown::new();
        shown.catch_up(game.board(), None);
        let mut now = 0.0;
        let mut x = 7u64;
        while !game.is_over() {
            let legal = game.legal();
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let sown = game.play(legal[x as usize % legal.len()]).unwrap();
            shown.hear(&sown, 1.0);
            for _ in 0..3 {
                shown.advance(now);
                now += 1.0 / 30.0;
            }
        }
        for _ in 0..20000 {
            shown.advance(now);
            now += 1.0 / 30.0;
            if shown.is_idle() {
                break;
            }
        }
        for spot in spots() {
            assert_eq!(shown.count(spot), game.board().at(spot) as usize, "{spot}");
        }
        let all: usize = spots().iter().map(|s| shown.count(*s)).sum();
        assert_eq!(all, 48);
    }
}
