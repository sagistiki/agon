//! What the cases show: the game a moment behind, so every shot is seen landing. A shot is
//! aimed (a ring tightens on the square), its peg drops into the hole, and a ripple spreads,
//! white for a miss and red for a hit; a ship that goes down sinks in its own case, or comes
//! up rusted in theirs. Shots made in one instant wait in a line and are shown in order.
//! Nothing here draws.

use game_motion::{Line, settle};
use sea_battle_core::{Game, ShotResult, Side, Square, Waters};

/// How long the parts of a shot take, in seconds: quick and crisp.
pub mod pace {
    /// The aim before the peg drops: short for the person's own shot, longer for the other
    /// side's, to be followed.
    pub const OWN_AIM: f32 = 0.05;
    pub const THEIR_AIM: f32 = 0.24;
    pub const DROP: f32 = 0.17;
    pub const RIPPLE: f32 = 0.2;
    /// A ship going down.
    pub const SINK: f32 = 0.42;
}

/// A shot to show: its place in the game's shots, and how its time is shared.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub index: usize,
    pub side: Side,
    pub at: Square,
    pub result: ShotResult,
    aim: f32,
    drop: f32,
    after: f32,
}

impl Act {
    pub fn new(index: usize, side: Side, at: Square, result: ShotResult, own: bool) -> Act {
        let sinks = matches!(result, ShotResult::Sunk(_));
        Act {
            index,
            side,
            at,
            result,
            aim: if own { pace::OWN_AIM } else { pace::THEIR_AIM },
            drop: pace::DROP,
            after: pace::RIPPLE + if sinks { pace::SINK } else { 0.0 },
        }
    }

    pub fn seconds(&self) -> f32 {
        self.aim + self.drop + self.after
    }

    fn landing(&self) -> f32 {
        (self.aim + self.drop) / self.seconds()
    }
}

/// Something for the ear, as the motion reaches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A peg goes in, `after` seconds from now.
    Peg { hit: bool, after: f32 },
    Sunk { after: f32 },
}

/// A shot at one moment of its showing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// Whose waters it falls on: true for the person's view of the other side's waters.
    pub side: Side,
    pub at: Square,
    pub red: bool,
    /// How strong the aim is (0 to 1), while it shows.
    pub aim: Option<f32>,
    /// How high the falling peg is (1 at the top, 0 in the hole), while it falls.
    pub falling: Option<f32>,
    /// How far the ripple has spread (0 to 1), once the peg is in.
    pub ripple: Option<f32>,
    /// The ship going down and how far, once the peg is in.
    pub sinking: Option<(usize, f32)>,
}

pub struct Shown {
    /// How many of the game's shots are shown in full.
    pub done: usize,
    line: Line<Act>,
    /// The shot under way has landed (its peg belongs to the board drawn under it).
    landed: bool,
    /// Goes up whenever what rests on the cases changes.
    pub revision: u64,
}

impl Default for Shown {
    fn default() -> Self {
        Shown::new()
    }
}

impl Shown {
    pub fn new() -> Shown {
        Shown {
            done: 0,
            line: Line::new(),
            landed: false,
            revision: 1,
        }
    }

    /// Shows the game as it is now, with nothing to play.
    pub fn restart(&mut self, done: usize) {
        self.line.clear();
        self.done = done;
        self.landed = false;
        self.revision += 1;
    }

    pub fn push(&mut self, act: Act, scale: f32) {
        let seconds = act.seconds() * scale;
        self.line.push(act, seconds);
    }

    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    /// Moves the show on to `now`; returns what should be heard.
    pub fn advance(&mut self, now: f64, game: &Game) -> Vec<Cue> {
        let mut cues = Vec::new();
        for _ in 0..256 {
            let hurry = match self.line.waiting() {
                0..=1 => 1.0,
                2..=3 => 1.7,
                _ => 3.0,
            };
            let stepped = self.line.step(now, hurry);
            for act in &stepped.ended {
                self.done = self.done.max(act.index + 1);
                self.landed = false;
                self.revision += 1;
            }
            if !stepped.began {
                break;
            }
            let seconds = self.line.playing_seconds().unwrap_or(0.0);
            if let Some((act, _)) = self.line.playing(now) {
                let landing = seconds * act.landing();
                cues.push(Cue::Peg {
                    hit: act.result.is_hit(),
                    after: (landing - 0.02).max(0.0),
                });
                if matches!(act.result, ShotResult::Sunk(_)) {
                    cues.push(Cue::Sunk {
                        after: landing + seconds * 0.15,
                    });
                }
            }
            if seconds > 0.0 {
                break;
            }
        }
        if let Some((act, t)) = self.line.playing(now)
            && t >= act.landing()
            && !self.landed
        {
            self.landed = true;
            self.revision += 1;
        }
        if self.line.is_idle() && self.done != game.shots().len() {
            self.done = game.shots().len();
            self.revision += 1;
        }
        cues
    }

    /// How many shots the resting cases show: those done, and the one under way once its
    /// peg is in.
    pub fn resting(&self) -> usize {
        match self.line.playing(0.0) {
            Some((act, _)) if self.landed => act.index + 1,
            Some((act, _)) => act.index,
            None => self.done,
        }
    }

    /// A side's waters as they are shown: the shots after those shown are taken back.
    pub fn view(&self, game: &Game, side: Side) -> Waters {
        let mut waters = game.waters(side).clone();
        for shot in game.shots().iter().skip(self.resting()) {
            if shot.side == side.other() {
                waters.untake_shot(shot.at);
            }
        }
        waters
    }

    /// The last shot shown on a side's waters.
    pub fn last_on(&self, game: &Game, side: Side) -> Option<Square> {
        game.shots()
            .iter()
            .take(self.resting())
            .rev()
            .find(|s| s.side == side.other())
            .map(|s| s.at)
    }

    /// The shot under way, at `now`.
    pub fn moment(&self, now: f64) -> Option<Moment> {
        let (act, t) = self.line.playing(now)?;
        let s = t * act.seconds();
        let (aim_end, land) = (act.aim, act.aim + act.drop);
        let aim = (s < land).then(|| {
            if s < aim_end {
                settle(s / act.aim.max(0.001))
            } else {
                1.0 - (s - aim_end) / act.drop
            }
        });
        let falling = (s >= aim_end && s < land).then(|| {
            let u = (s - aim_end) / act.drop;
            1.0 - u * u
        });
        let ripple = (s >= land).then(|| ((s - land) / pace::RIPPLE).min(1.0));
        let sinking = match act.result {
            ShotResult::Sunk(i) if s >= land => Some((i, settle((s - land) / (act.after).max(0.001)))),
            _ => None,
        };
        Some(Moment {
            side: act.side.other(),
            at: act.at,
            red: act.result.is_hit(),
            aim,
            falling,
            ripple,
            sinking,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_battle_core::{Fleet, Mark};

    fn run(shown: &mut Shown, game: &Game, from: f64) -> (f64, Vec<Cue>) {
        let (mut now, mut cues) = (from, Vec::new());
        for _ in 0..5000 {
            cues.extend(shown.advance(now, game));
            if shown.is_idle() {
                break;
            }
            now += 1.0 / 60.0;
        }
        (now, cues)
    }

    #[test]
    fn a_shot_is_aimed_dropped_and_rippled_then_rests_on_the_board() {
        let mut game = Game::new(Fleet::Classic, 4);
        game.set_ready(Side::One);
        game.set_ready(Side::Two);
        let mut shown = Shown::new();
        let at = game.waters(Side::Two).ships[0].at;
        let result = game.shoot(Side::One, at).unwrap();
        let act = Act::new(0, Side::One, at, result, false);
        let total = f64::from(act.seconds());
        shown.push(act, 1.0);
        let cues = shown.advance(1.0, &game);
        assert!(matches!(cues[0], Cue::Peg { hit: true, .. }));
        // Aiming: the peg not yet on the board.
        let m = shown.moment(1.0 + total * 0.1).unwrap();
        assert!(m.aim.is_some() && m.falling.is_none() && m.side == Side::Two && m.red);
        assert_eq!(shown.view(&game, Side::Two).mark(at), Mark::Unknown);
        // Falling, then in.
        assert!(shown.moment(1.0 + total * 0.6).unwrap().falling.is_some());
        shown.advance(1.0 + total * 0.9, &game);
        assert!(shown.moment(1.0 + total * 0.9).unwrap().ripple.is_some());
        assert_eq!(shown.view(&game, Side::Two).mark(at), Mark::Hit);
        run(&mut shown, &game, 1.0 + total * 0.9);
        assert_eq!(shown.done, 1);
        assert_eq!(shown.last_on(&game, Side::Two), Some(at));
        assert_eq!(shown.last_on(&game, Side::One), None);
    }

    #[test]
    fn a_whole_game_of_shots_is_shown_in_order() {
        let mut game = Game::new(Fleet::Ten, 8);
        game.set_ready(Side::One);
        game.set_ready(Side::Two);
        let mut shown = Shown::new();
        let (mut now, mut pegs, mut sunk) = (0.0, 0, 0);
        let mut i = 0usize;
        while !game.is_over() {
            let side = game.turn();
            let open = game.open_squares(side);
            let at = open[(i * 17) % open.len()];
            let result = game.shoot(side, at).unwrap();
            shown.push(Act::new(game.shots().len() - 1, side, at, result, side == Side::One), 1.0);
            i += 1;
            if i % 9 == 0 {
                let (later, cues) = run(&mut shown, &game, now);
                now = later;
                pegs += cues.iter().filter(|c| matches!(c, Cue::Peg { .. })).count();
                sunk += cues.iter().filter(|c| matches!(c, Cue::Sunk { .. })).count();
                assert_eq!(shown.view(&game, Side::One), *game.waters(Side::One));
            }
        }
        let (_, cues) = run(&mut shown, &game, now);
        pegs += cues.iter().filter(|c| matches!(c, Cue::Peg { .. })).count();
        sunk += cues.iter().filter(|c| matches!(c, Cue::Sunk { .. })).count();
        assert_eq!(pegs, game.shots().len());
        assert_eq!(sunk, game.shots().iter().filter(|s| matches!(s.result, ShotResult::Sunk(_))).count());
        assert_eq!(shown.view(&game, Side::Two), *game.waters(Side::Two));
    }
}
