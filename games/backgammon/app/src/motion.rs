//! What the backgammon board shows: the game a moment behind, so that everything that
//! happens is seen happening. A step is a checker carried through the air to its place, a
//! hit sends the other checker to the bar, a roll is two dice thrown in from the roller's
//! side. Whatever the game did in one instant (a model's whole turn, the next roll) waits
//! in a line and is played in order.
//!
//! Nothing here draws: the flat board and the 3D set both read the same places and times.

use backgammon_core::{Board, Dice, Game, Place, Side, Step};
use game_3d::{Vec3, vec3};
use game_motion::{Line, between, carry, hop, smooth, thrown};

use crate::layout::{Lying, checkers, die_rest, tray_slot};
use crate::set3d::{THICK, tray_place, world};

/// Something to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// A roll of the dice by a side.
    Roll(Side, Dice),
    /// A step, or a step taken back.
    Step { side: Side, step: Step, back: bool },
    /// A pause on a roll that allowed nothing, before the next one.
    Wait,
}

/// A place a checker can rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// On a point or on the bar.
    Lying(Lying),
    /// In the tray: the `k`th checker a side bore off.
    Off { side: Side, k: u8 },
}

impl Spot {
    /// Its middle on the flat board, in the field's measures.
    pub fn flat(&self, below: Side) -> (f32, f32) {
        match *self {
            Spot::Lying(c) => (c.x, c.y),
            Spot::Off { side, k } => tray_slot(below, side, k),
        }
    }

    /// Where it rests in the 3D set.
    pub fn solid(&self, below: Side) -> Vec3 {
        match *self {
            Spot::Lying(c) => {
                let base = if c.point == 0 { 0.1 } else { 0.0 };
                world(c.x, c.y) + vec3(0.0, base + f32::from(c.layer) * THICK, 0.0)
            }
            Spot::Off { side, k } => tray_place(below, side, k),
        }
    }

    pub fn is_off(&self) -> bool {
        matches!(self, Spot::Off { .. })
    }
}

/// A checker on its way from one place to another during the act now showing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub side: Side,
    pub from: Spot,
    pub to: Spot,
    /// When within the act it leaves and arrives, 0 to 1.
    pub leaves: f32,
    pub arrives: f32,
}

/// A checker in the air at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flying {
    pub side: Side,
    pub from: Spot,
    pub to: Spot,
    /// How far along its way, 0 to 1 (not yet eased).
    pub t: f32,
}

impl Flying {
    /// Its middle on the flat board and how high it is in its arc (0 down, 1 at the top).
    /// Off at once and set down crisply; the arc follows the way, not the clock.
    pub fn flat(&self, below: Side) -> (f32, f32, f32) {
        let (a, b) = (self.from.flat(below), self.to.flat(below));
        let s = carry(self.t);
        (between(a.0, b.0, s), between(a.1, b.1, s), hop(s))
    }

    /// Where it is in the 3D set: carried in an arc that clears the rim and the stacks.
    pub fn solid(&self, below: Side) -> Vec3 {
        let (a, b) = (self.from.solid(below), self.to.solid(below));
        let s = carry(self.t);
        let far = (b - a).length();
        vec3(
            between(a.x, b.x, s),
            between(a.y, b.y, s) + (0.55 + 0.025 * far) * hop(s),
            between(a.z, b.z, s),
        )
    }

    /// How much of its lying-flat look it has, 1 flat on the board, 0 on edge in the tray
    /// (the flat board shows a checker turning onto its edge as it goes off).
    pub fn flatness(&self) -> f32 {
        let turn = |t: f32| smooth(((t - 0.45) / 0.55).clamp(0.0, 1.0));
        let s = carry(self.t);
        match (self.from.is_off(), self.to.is_off()) {
            (false, true) => 1.0 - turn(s),
            (true, false) => 1.0 - turn(1.0 - s),
            (true, true) => 0.0,
            (false, false) => 1.0,
        }
    }
}

/// The checkers the resting board leaves out, because they are drawn in the air.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hidden {
    pub lying: Vec<Lying>,
    /// How many of each side's last borne-off checkers.
    pub off: [u8; 2],
}

/// A die as it is to be drawn now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DieShow {
    /// Its middle, in the field's measures.
    pub x: f32,
    pub y: f32,
    /// How high it is in its bounce (0 lying).
    pub height: f32,
    /// How it is turned, in radians.
    pub turn: f32,
    pub face: u8,
    /// Already played: drawn faded.
    pub used: bool,
}

/// As dice lie: each a little turned.
const TILT: [f32; 4] = [0.21, -0.33, 0.12, -0.18];

/// The dice of a roll lying still: `left` of them still to be played.
pub fn dice_at_rest(dice: (u8, u8), left: usize, on_right: bool) -> Vec<DieShow> {
    let faces: Vec<u8> = if dice.0 == dice.1 { vec![dice.0; 4] } else { vec![dice.0, dice.1] };
    let played = faces.len().saturating_sub(left);
    faces
        .iter()
        .enumerate()
        .map(|(i, &face)| {
            let (x, y) = die_rest(faces.len(), i, on_right);
            DieShow {
                x,
                y,
                height: 0.0,
                turn: TILT[i % 4],
                face,
                used: i < played,
            }
        })
        .collect()
}

/// Something for the ear, as the motion reaches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// The dice leave the hand.
    Thrown,
    /// A checker comes down, `after` seconds from now.
    Lands { hit: bool, after: f32 },
}

/// How long things take, in seconds: quick and crisp, just long enough for the eye to
/// follow where a checker went.
pub mod pace {
    /// A step made by hand: the person already knows where it goes.
    pub const OWN_STEP: f32 = 0.13;
    /// A step made by the other side: a touch longer, to be followed.
    pub const THEIR_STEP: f32 = 0.2;
    /// A step that hits takes this much longer (the hit checker's way to the bar).
    pub const HIT: f32 = 1.45;
    pub const BACK: f32 = 0.12;
    pub const ROLL: f32 = 0.36;
    /// A double: the throw, then the two dice become four.
    pub const DOUBLE: f32 = 0.46;
    /// A roll that allows nothing stays on the board this long, its dice showing, so the
    /// person sees why the turn passed before the next one starts.
    pub const NO_MOVE: f32 = 2.4;

    /// A step's time: longer the further it goes (a checker crosses half the board), so it
    /// slides there rather than jumps.
    pub fn step(own: bool, pips: u8) -> f32 {
        let pips = f32::from(pips.clamp(1, 6));
        if own { OWN_STEP + 0.016 * pips } else { THEIR_STEP + 0.024 * pips }
    }
}

/// The top checker of a side at a place (the place as that side counts).
fn top(board: &Board, below: Side, side: Side, place: Place) -> Option<Spot> {
    let seen = match place {
        Place::Point(n) if side == below => n,
        Place::Point(n) => 25 - n,
        Place::Bar => 0,
        Place::Off => {
            let off = board.off(side);
            return (off > 0).then(|| Spot::Off { side, k: off - 1 });
        }
    };
    checkers(board, below)
        .into_iter()
        .rfind(|c| c.point == seen && c.side == side)
        .map(Spot::Lying)
}

/// The board as it is shown.
pub struct Shown {
    /// The checkers as drawn: the game's board once everything waiting has been played.
    pub board: Board,
    /// The roll on the table and who threw it.
    pub dice: Option<(Dice, Side)>,
    /// How many steps of this roll have been shown.
    pub played: usize,
    below: Side,
    line: Line<Act>,
    flights: Vec<Flight>,
    /// Goes up whenever what rests on the board changes: the flat picture is drawn again.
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
            board: Board::start(),
            dice: None,
            played: 0,
            below: Side::White,
            line: Line::new(),
            flights: Vec::new(),
            revision: 1,
        }
    }

    /// A new game: whatever was still to be shown of the old one is dropped.
    pub fn restart(&mut self, board: Board) {
        self.line.clear();
        self.flights.clear();
        self.board = board;
        self.dice = None;
        self.played = 0;
        self.revision += 1;
    }

    /// Adds something to show, for `seconds`, after all that waits.
    pub fn push(&mut self, act: Act, seconds: f32) {
        self.line.push(act, seconds);
    }

    /// Nothing moving and nothing waiting: the board shown is the game's.
    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    /// Moves the show on to `now`. Returns what should be heard.
    pub fn advance(&mut self, now: f64, below: Side, game: &Game, finished: bool) -> Vec<Cue> {
        let mut cues = Vec::new();
        if below != self.below {
            self.below = below;
            self.revision += 1;
        }
        // Several things of no length (motion turned off) may begin and end in one go.
        for _ in 0..512 {
            // A long line is played faster: the show never falls far behind the game.
            let hurry = match self.line.waiting() {
                0..=1 => 1.0,
                2..=4 => 1.5,
                _ => 2.5,
            };
            let stepped = self.line.step(now, hurry);
            if !stepped.ended.is_empty() {
                self.flights.clear();
                self.revision += 1;
            }
            if !stepped.began {
                break;
            }
            let seconds = self.line.playing_seconds().unwrap_or(0.0);
            if let Some((act, _)) = self.line.playing(now) {
                let act = act.clone();
                self.begin(&act, seconds, &mut cues);
            }
            if seconds > 0.0 {
                break;
            }
        }
        if self.line.is_idle() {
            // At rest the shown board is the game's own, whatever was or was not played.
            if self.board != *game.board() {
                self.board = game.board().clone();
                self.revision += 1;
            }
            self.dice = (!finished).then(|| (game.dice(), game.turn()));
            self.played = game.steps_this_turn().len();
        }
        cues
    }

    fn begin(&mut self, act: &Act, seconds: f32, cues: &mut Vec<Cue>) {
        let below = self.below;
        self.flights.clear();
        match *act {
            Act::Wait => {}
            Act::Roll(side, dice) => {
                self.dice = Some((dice, side));
                self.played = 0;
                cues.push(Cue::Thrown);
            }
            Act::Step { side, step, back: false } => {
                let other = side.other();
                let from = top(&self.board, below, side, step.from);
                let victim_from = match step.to {
                    Place::Point(n) if step.hit => top(&self.board, below, other, Place::Point(25 - n)),
                    _ => None,
                };
                self.board.apply(side, step);
                self.played += 1;
                let to = top(&self.board, below, side, step.to);
                let arrives = if step.hit { 0.68 } else { 1.0 };
                if let (Some(from), Some(to)) = (from, to) {
                    self.flights.push(Flight {
                        side,
                        from,
                        to,
                        leaves: 0.0,
                        arrives,
                    });
                }
                // The checker that was hit leaves for the bar as the hitter comes down.
                if let (Some(from), Some(to)) = (victim_from, top(&self.board, below, other, Place::Bar)) {
                    self.flights.push(Flight {
                        side: other,
                        from,
                        to,
                        leaves: 0.5,
                        arrives: 1.0,
                    });
                }
                cues.push(Cue::Lands {
                    hit: step.hit,
                    after: seconds * arrives * 0.86,
                });
            }
            Act::Step { side, step, back: true } => {
                let other = side.other();
                let from = top(&self.board, below, side, step.to);
                let victim_from = step.hit.then(|| top(&self.board, below, other, Place::Bar)).flatten();
                self.board.unapply(side, step);
                self.played = self.played.saturating_sub(1);
                if let (Some(from), Some(to)) = (from, top(&self.board, below, side, step.from)) {
                    self.flights.push(Flight {
                        side,
                        from,
                        to,
                        leaves: 0.0,
                        arrives: 1.0,
                    });
                }
                let victim_to = match step.to {
                    Place::Point(n) if step.hit => top(&self.board, below, other, Place::Point(25 - n)),
                    _ => None,
                };
                if let (Some(from), Some(to)) = (victim_from, victim_to) {
                    self.flights.push(Flight {
                        side: other,
                        from,
                        to,
                        leaves: 0.0,
                        arrives: 1.0,
                    });
                }
                cues.push(Cue::Lands {
                    hit: false,
                    after: seconds * 0.86,
                });
            }
        }
        self.revision += 1;
    }

    /// The checkers in the air now.
    pub fn flying(&self, now: f64) -> Vec<Flying> {
        let Some((_, t)) = self.line.playing(now) else {
            return Vec::new();
        };
        self.flights
            .iter()
            .map(|f| Flying {
                side: f.side,
                from: f.from,
                to: f.to,
                t: ((t - f.leaves) / (f.arrives - f.leaves).max(0.001)).clamp(0.0, 1.0),
            })
            .collect()
    }

    /// The checkers the resting board leaves out while they fly: the places they land on.
    pub fn hidden(&self) -> Hidden {
        let mut hidden = Hidden::default();
        for flight in &self.flights {
            match flight.to {
                Spot::Lying(c) => hidden.lying.push(c),
                Spot::Off { side, .. } => hidden.off[side as usize] += 1,
            }
        }
        hidden
    }

    /// The dice now: lying, or in the middle of their throw.
    pub fn dice_now(&self, now: f64) -> Vec<DieShow> {
        let Some((dice, roller)) = self.dice else {
            return Vec::new();
        };
        let on_right = roller == self.below;
        let double = dice.0 == dice.1;
        let n = if double { 4 } else { 2 };
        let t = match self.line.playing(now) {
            Some((Act::Roll(..), t)) => t,
            _ => return dice_at_rest((dice.0, dice.1), n - self.played.min(n), on_right),
        };
        // A double is thrown as two dice, which then part into four.
        let (roll, part) = if double {
            ((t / 0.8).min(1.0), ((t - 0.8) / 0.2).clamp(0.0, 1.0))
        } else {
            (t, 0.0)
        };
        let from_side = if on_right { 1.0 } else { -1.0 };
        let mut out = Vec::with_capacity(n);
        for which in 0..2 {
            let face = if which == 0 { dice.0 } else { dice.1 };
            let throw = thrown(roll, which, face);
            let (rx, ry) = die_rest(2, which, on_right);
            if part > 0.0 {
                for half in 0..2 {
                    let slot = which * 2 + half;
                    let (fx, fy) = die_rest(4, slot, on_right);
                    out.push(DieShow {
                        x: between(rx, fx, smooth(part)),
                        y: fy,
                        height: 0.0,
                        turn: between(TILT[which], TILT[slot], part),
                        face,
                        used: false,
                    });
                }
            } else {
                out.push(DieShow {
                    x: rx + from_side * throw.away * 3.0,
                    y: ry + throw.away * if which == 0 { -0.9 } else { 0.7 },
                    height: throw.height,
                    turn: TILT[which] + throw.turn,
                    face: throw.face,
                    used: false,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use backgammon_core::Game;

    /// Plays everything waiting to its end, a frame at a time.
    fn run(shown: &mut Shown, game: &Game, from: f64) -> (f64, Vec<Cue>) {
        let (mut now, mut cues) = (from, Vec::new());
        for _ in 0..4000 {
            cues.extend(shown.advance(now, Side::White, game, game.is_over()));
            if shown.is_idle() {
                break;
            }
            now += 1.0 / 60.0;
        }
        assert!(shown.is_idle(), "the line never emptied");
        (now, cues)
    }

    #[test]
    fn a_step_carries_the_top_checker_to_its_place() {
        let mut game = Game::with_rolls(Side::White, &[(6, 1), (3, 1)]);
        let mut shown = Shown::new();
        run(&mut shown, &game, 0.0);
        assert_eq!(shown.board, *game.board());
        assert_eq!(shown.dice, Some((Dice(6, 1), Side::White)));

        let step = game.find_step(Place::Point(13), Place::Point(7)).unwrap();
        game.step(step).unwrap();
        shown.push(
            Act::Step {
                side: Side::White,
                step,
                back: false,
            },
            pace::OWN_STEP,
        );
        let cues = shown.advance(1.0, Side::White, &game, false);
        assert_eq!(cues.len(), 1);
        assert!(matches!(cues[0], Cue::Lands { hit: false, .. }));
        // In the air: from the fifth checker of the 13-point to the first place on the 7.
        let flying = shown.flying(1.0 + f64::from(pace::OWN_STEP) / 2.0);
        assert_eq!(flying.len(), 1);
        let (x, y, height) = flying[0].flat(Side::White);
        let (from, to) = (flying[0].from.flat(Side::White), flying[0].to.flat(Side::White));
        // Halfway through the time it is most of the way there, coming down.
        let along = (x - from.0) / (to.0 - from.0);
        assert!(along > 0.85 && along < 1.0, "{along}");
        assert!((y - between(from.1, to.1, along)).abs() < 0.01);
        assert!(height > 0.1 && height < 0.5, "{height}");
        assert_eq!(to, (crate::layout::point_place(7).0, crate::layout::HEIGHT - 0.5));
        // The resting board already has it on the 7, and leaves that one out.
        assert_eq!(shown.board, *game.board());
        assert_eq!(shown.hidden().lying.len(), 1);
        assert_eq!(shown.played, 1);
        let (_, _) = run(&mut shown, &game, 1.0);
        assert!(shown.hidden().lying.is_empty() && shown.flying(9.0).is_empty());
    }

    #[test]
    fn a_hit_sends_the_other_checker_to_the_bar_and_a_take_back_returns_both() {
        // White's 24 hits a lone black checker on White's 20 with the 4.
        let mut board = Board::start();
        board.set(Side::Black, 6, 4);
        board.set(Side::Black, 5, 1);
        let mut game = Game::from_board(board, Side::White, &[(4, 2), (3, 1)]);
        let mut shown = Shown::new();
        run(&mut shown, &game, 0.0);
        let before = shown.board.clone();

        let step = game.find_step(Place::Point(24), Place::Point(20)).unwrap();
        assert!(step.hit);
        game.step(step).unwrap();
        shown.push(Act::Step { side: Side::White, step, back: false }, pace::THEIR_STEP * pace::HIT);
        let cues = shown.advance(2.0, Side::White, &game, false);
        assert!(matches!(cues[0], Cue::Lands { hit: true, .. }));
        let flying = shown.flying(2.0);
        assert_eq!(flying.len(), 2);
        assert_eq!((flying[0].side, flying[1].side), (Side::White, Side::Black));
        // The black checker ends on the bar.
        assert!(matches!(flying[1].to, Spot::Lying(c) if c.point == 0 && c.side == Side::Black));
        assert_eq!(shown.hidden().lying.len(), 2);
        run(&mut shown, &game, 2.0);
        assert_eq!(shown.board, *game.board());

        assert!(game.undo_step());
        shown.push(Act::Step { side: Side::White, step, back: true }, pace::BACK);
        shown.advance(5.0, Side::White, &game, false);
        assert_eq!(shown.flying(5.0).len(), 2);
        assert_eq!(shown.board, before);
        assert_eq!(shown.played, 0);
        run(&mut shown, &game, 5.0);
        assert_eq!(shown.board, *game.board());
    }

    #[test]
    fn a_whole_game_is_shown_step_by_step_and_ends_on_the_games_board() {
        let mut game = Game::new(7);
        let mut shown = Shown::new();
        let (mut now, _) = run(&mut shown, &game, 0.0);
        let mut landed = 0;
        let mut steps = 0;
        while !game.is_over() {
            let side = game.turn();
            let step = game.legal_steps()[0];
            for happened in game.step(step).unwrap() {
                match happened {
                    backgammon_core::Happening::Moved(side, step) => {
                        steps += 1;
                        shown.push(Act::Step { side, step, back: false }, pace::OWN_STEP);
                    }
                    backgammon_core::Happening::Rolled(side, dice) => {
                        shown.push(Act::Roll(side, dice), pace::ROLL);
                    }
                    backgammon_core::Happening::NoMove(..) => shown.push(Act::Wait, pace::NO_MOVE),
                    backgammon_core::Happening::Ended(_) => {}
                }
            }
            let _ = side;
            // Some turns are watched to the end, others pile up behind the show.
            if steps % 7 == 0 {
                let (later, cues) = run(&mut shown, &game, now);
                now = later;
                landed += cues.iter().filter(|c| matches!(c, Cue::Lands { .. })).count();
                assert_eq!(shown.board, *game.board());
            }
        }
        let (_, cues) = run(&mut shown, &game, now);
        landed += cues.iter().filter(|c| matches!(c, Cue::Lands { .. })).count();
        assert_eq!(landed, steps, "every step was shown and heard once");
        assert_eq!(shown.board, *game.board());
        assert_eq!(shown.dice, None);
    }

    #[test]
    fn dice_are_thrown_in_and_a_double_parts_into_four() {
        let game = Game::with_rolls(Side::White, &[(5, 5), (3, 1)]);
        let mut shown = Shown::new();
        shown.push(Act::Roll(Side::White, Dice(5, 5)), pace::DOUBLE);
        assert_eq!(shown.advance(0.0, Side::White, &game, false), [Cue::Thrown]);
        // Let go from the roller's side: two dice, far to the right, turning.
        let start = shown.dice_now(0.0);
        assert_eq!(start.len(), 2);
        assert!(start[0].x > die_rest(2, 0, true).0 + 2.5);
        let late = shown.dice_now(f64::from(pace::DOUBLE) * 0.9);
        assert_eq!(late.len(), 4);
        assert!(late.iter().all(|d| d.face == 5 && d.height == 0.0));
        run(&mut shown, &game, 0.0);
        let rest = shown.dice_now(9.0);
        assert_eq!(rest, dice_at_rest((5, 5), 4, true));
        assert!(rest.iter().all(|d| !d.used));
    }
}
