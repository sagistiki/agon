//! How things move in the games. Every change on a board is shown as a short, smooth
//! motion, never a jump: a piece glides to its place, a die is thrown and settles. This
//! crate holds what the games share for that: the easing, a line that plays moves one
//! after another, and the path of a thrown die. It draws nothing; the flat boards and the
//! 3D ones read the same numbers, so both views move alike.
//!
//! Time is in seconds, as the window counts it.

use std::collections::VecDeque;

/// Slow at both ends, quick in the middle: for a thing carried from one place to another.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Quick at first, settling at the end: for a thing thrown or let go.
pub fn settle(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Off at once and set down crisply: for a piece carried to its place. Most of the way is
/// covered in the first half of the time, the rest is the piece settling.
pub fn carry(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

/// Up and down again over the way: 0 at both ends, 1 in the middle.
pub fn hop(t: f32) -> f32 {
    (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin()
}

/// Between two numbers.
pub fn between(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// How much slower everything moves, for looking closely: `AGON_SLOW=8` makes a quarter
/// of a second last two. 1 when it is not set.
pub fn slow() -> f32 {
    static SLOW: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *SLOW.get_or_init(|| {
        std::env::var("AGON_SLOW")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0)
    })
}

/// A line of things to show, one after another, each for its own length of time. What
/// happens in a game is pushed as it happens; the screen plays it back in order, so a whole
/// turn made in one instant is still seen step by step.
#[derive(Debug)]
pub struct Line<T> {
    waiting: VecDeque<(T, f32)>,
    playing: Option<Playing<T>>,
}

#[derive(Debug)]
struct Playing<T> {
    item: T,
    started: f64,
    seconds: f32,
}

/// What moving a line on did.
#[derive(Debug, PartialEq)]
pub struct Stepped<T> {
    /// What finished since the last time, in order.
    pub ended: Vec<T>,
    /// Whether another thing began (ask `playing` for it).
    pub began: bool,
}

impl<T> Default for Line<T> {
    fn default() -> Self {
        Line {
            waiting: VecDeque::new(),
            playing: None,
        }
    }
}

impl<T> Line<T> {
    pub fn new() -> Line<T> {
        Line::default()
    }

    /// Adds a thing to show for `seconds` once everything before it is done.
    pub fn push(&mut self, item: T, seconds: f32) {
        self.waiting.push_back((item, seconds.max(0.0)));
    }

    /// Nothing showing and nothing waiting.
    pub fn is_idle(&self) -> bool {
        self.playing.is_none() && self.waiting.is_empty()
    }

    /// How many wait behind the one showing.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.waiting.clear();
        self.playing = None;
    }

    /// Moves on to `now`: ends what is over and begins at most one new thing. Call it
    /// again while `began` is set and the new thing should be skipped at once.
    /// `hurry` shortens what begins now (1 is its own length, 2 twice as fast).
    pub fn step(&mut self, now: f64, hurry: f32) -> Stepped<T> {
        let mut ended = Vec::new();
        if self
            .playing
            .as_ref()
            .is_some_and(|p| now - p.started >= f64::from(p.seconds))
            && let Some(done) = self.playing.take()
        {
            ended.push(done.item);
        }
        let mut began = false;
        if self.playing.is_none()
            && let Some((item, seconds)) = self.waiting.pop_front()
        {
            self.playing = Some(Playing {
                item,
                started: now,
                seconds: seconds / hurry.max(0.01),
            });
            began = true;
        }
        Stepped { ended, began }
    }

    /// The thing showing now and how far along it is, 0 to 1.
    pub fn playing(&self, now: f64) -> Option<(&T, f32)> {
        self.playing.as_ref().map(|p| {
            let t = if p.seconds <= 0.0 {
                1.0
            } else {
                ((now - p.started) / f64::from(p.seconds)).clamp(0.0, 1.0) as f32
            };
            (&p.item, t)
        })
    }

    /// How long the thing showing now lasts, in seconds.
    pub fn playing_seconds(&self) -> Option<f32> {
        self.playing.as_ref().map(|p| p.seconds)
    }
}

/// A thrown die at one moment of its throw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thrown {
    /// How far it still is from where it will lie, along the throw (1 at the hand, 0 at rest).
    pub away: f32,
    /// How high it is, in bounces that die down (0 lying).
    pub height: f32,
    /// How far it is turned from the way it will lie, in radians.
    pub turn: f32,
    /// The face that is up: any face while it rolls, the thrown one once it slows.
    pub face: u8,
}

/// The throw of die number `which` at `t` (0 let go, 1 lying), ending on `face`.
pub fn thrown(t: f32, which: usize, face: u8) -> Thrown {
    let t = t.clamp(0.0, 1.0);
    let rolling = t < 0.72;
    // Three bounces, each lower than the last.
    let bounce = (t * std::f32::consts::PI * 3.0).sin().abs() * (1.0 - t).powf(1.6);
    let spin = if which % 2 == 0 { 1.0 } else { -1.0 };
    Thrown {
        away: 1.0 - settle(t),
        height: bounce,
        turn: spin * (1.0 - settle(t)) * (7.0 + which as f32 * 1.3),
        face: if rolling {
            // A new face every few hundredths of a second, never the same twice running.
            (((t * 16.0) as usize * 5 + which * 2) % 6) as u8 + 1
        } else {
            face
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_starts_and_ends_where_it_should() {
        for ease in [smooth as fn(f32) -> f32, settle, carry] {
            assert!(ease(0.0).abs() < 1e-6 && (ease(1.0) - 1.0).abs() < 1e-6);
            // Never backwards.
            let mut last = 0.0;
            for i in 0..=100 {
                let v = ease(i as f32 / 100.0);
                assert!(v >= last - 1e-6);
                last = v;
            }
        }
        assert!(hop(0.0).abs() < 1e-6 && hop(1.0).abs() < 1e-5 && (hop(0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_line_plays_one_after_another() {
        let mut line = Line::new();
        assert!(line.is_idle());
        line.push("a", 0.2);
        line.push("b", 0.4);
        let first = line.step(10.0, 1.0);
        assert!(first.began && first.ended.is_empty());
        assert_eq!(line.playing(10.1), Some((&"a", 0.5)));
        // Not over yet: nothing new.
        assert_eq!(line.step(10.1, 1.0), Stepped { ended: vec![], began: false });
        // "a" ends and "b" begins in the same step, twice as fast when hurried.
        let next = line.step(10.25, 2.0);
        assert_eq!(next, Stepped { ended: vec!["a"], began: true });
        assert_eq!(line.playing_seconds(), Some(0.2));
        assert!(!line.is_idle());
        let last = line.step(10.5, 1.0);
        assert_eq!(last, Stepped { ended: vec!["b"], began: false });
        assert!(line.is_idle());
    }

    #[test]
    fn a_thing_of_no_length_ends_at_once() {
        let mut line = Line::new();
        line.push(1, 0.0);
        assert!(line.step(0.0, 1.0).began);
        assert_eq!(line.playing(0.0), Some((&1, 1.0)));
        assert_eq!(line.step(0.0, 1.0).ended, [1]);
    }

    #[test]
    fn a_die_lands_on_its_face_lying_still() {
        for which in 0..4 {
            for face in 1..=6 {
                let end = thrown(1.0, which, face);
                assert_eq!(end.face, face);
                assert!(end.away.abs() < 1e-6 && end.height.abs() < 1e-6 && end.turn.abs() < 1e-5);
                let start = thrown(0.0, which, face);
                assert!((start.away - 1.0).abs() < 1e-6);
                for i in 0..=50 {
                    let now = thrown(i as f32 / 50.0, which, face);
                    assert!((1..=6).contains(&now.face) && now.height >= 0.0);
                }
            }
        }
    }
}
