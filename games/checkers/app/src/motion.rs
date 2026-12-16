//! What the checkers board shows: the game a moment behind, so every move is seen
//! happening. A piece hops along each jump of its move, each piece it takes fades as it
//! passes over it, and a man reaching the far row takes its crown there. Moves made in one
//! instant wait in a line and are shown in order. Nothing here draws.

use checkers_core::{Board, Game, Piece, Side, Square};
use game_3d::{Vec3, vec3};
use game_motion::{Line, between, carry, hop, smooth};

use crate::layout::centre;
use crate::session::Moved;
use crate::set3d::on_square;

/// How long things take, in seconds: quick and crisp.
pub mod pace {
    /// One hop of a move made by hand.
    pub const OWN: f32 = 0.14;
    /// One hop of a move made by the other side: a touch longer, to be followed.
    pub const THEIRS: f32 = 0.2;
    /// A hop that takes a piece lasts this much longer.
    pub const TAKING: f32 = 1.25;
    pub const BACK: f32 = 0.16;
}

/// Something to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Move(Moved),
    /// A move taken back.
    Back(Moved),
}

/// How long an act lasts, before `AGON_SLOW` and reduced motion.
pub fn seconds(act: &Act, own: bool) -> f32 {
    match act {
        Act::Move(m) => {
            let hop = if own { pace::OWN } else { pace::THEIRS };
            let hop = if m.mv.is_capture() { hop * pace::TAKING } else { hop };
            hop * (m.mv.path.len() - 1) as f32
        }
        Act::Back(m) => pace::BACK * (m.mv.path.len() - 1).min(2) as f32,
    }
}

/// Something for the ear, as the motion reaches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A piece comes down, `after` seconds from now.
    Lands { took: bool, after: f32 },
    Crowned { after: f32 },
}

/// A piece in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flying {
    /// As it looks now: crowned once it has reached the far row.
    pub piece: Piece,
    /// Where it is on the flat board (field measures) and how high in its hop (0 to 1).
    pub x: f32,
    pub y: f32,
    pub height: f32,
    /// Where it is in the 3D set.
    pub solid: Vec3,
}

/// A piece leaving the board (taken) or coming back onto it (a take-back).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaving {
    pub piece: Piece,
    pub square: Square,
    /// How much of it shows, 0 to 1.
    pub shown: f32,
}

/// The board as it is shown.
pub struct Shown {
    /// The pieces at rest: the game's board once everything waiting is shown.
    pub board: Board,
    /// The last move's first and last squares.
    pub last: Option<(Square, Square)>,
    below: Side,
    line: Line<Act>,
    /// Goes up whenever what rests on the board changes.
    pub revision: u64,
}

impl Default for Shown {
    fn default() -> Self {
        Shown::new()
    }
}

/// The board before a move, from the board after it.
fn undo_on(board: &mut Board, m: &Moved) {
    board.put(m.mv.to(), None);
    board.put(m.mv.from(), Some(m.piece));
    for (sq, piece) in m.mv.taken.iter().zip(&m.took) {
        board.put(*sq, Some(*piece));
    }
}

/// The hop on which a man is crowned: the first landing on its far row.
fn crowned_on(m: &Moved) -> Option<usize> {
    if !m.mv.crowns {
        return None;
    }
    let last = m.side.last_rank();
    m.mv.path.iter().skip(1).position(|sq| sq.rank() == last)
}

impl Shown {
    pub fn new() -> Shown {
        Shown {
            board: Board::start(),
            last: None,
            below: Side::White,
            line: Line::new(),
            revision: 1,
        }
    }

    pub fn restart(&mut self, board: Board) {
        self.line.clear();
        self.board = board;
        self.last = None;
        self.revision += 1;
    }

    pub fn push(&mut self, act: Act, seconds: f32) {
        self.line.push(act, seconds);
    }

    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    /// Moves the show on to `now`; returns what should be heard.
    pub fn advance(&mut self, now: f64, below: Side, game: &Game) -> Vec<Cue> {
        let mut cues = Vec::new();
        if below != self.below {
            self.below = below;
            self.revision += 1;
        }
        for _ in 0..256 {
            let hurry = match self.line.waiting() {
                0..=1 => 1.0,
                2..=3 => 1.6,
                _ => 2.6,
            };
            let stepped = self.line.step(now, hurry);
            if !stepped.ended.is_empty() {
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
            if self.board != *game.board() {
                self.board = game.board().clone();
                self.revision += 1;
            }
            let last = game.history().last().map(|p| (p.mv.from(), p.mv.to()));
            if self.last != last {
                self.last = last;
                self.revision += 1;
            }
        }
        cues
    }

    fn begin(&mut self, act: &Act, seconds: f32, cues: &mut Vec<Cue>) {
        match act {
            Act::Move(m) => {
                self.board.apply(&m.mv);
                self.last = Some((m.mv.from(), m.mv.to()));
                let hops = m.mv.path.len() - 1;
                for i in 0..hops {
                    cues.push(Cue::Lands {
                        took: m.mv.is_capture(),
                        after: seconds * (i as f32 + 0.86) / hops as f32,
                    });
                }
                if let Some(i) = crowned_on(m) {
                    cues.push(Cue::Crowned {
                        after: seconds * (i as f32 + 1.0) / hops as f32,
                    });
                }
            }
            Act::Back(m) => {
                undo_on(&mut self.board, m);
                self.last = None;
                cues.push(Cue::Lands {
                    took: false,
                    after: seconds * 0.86,
                });
            }
        }
        self.revision += 1;
    }

    /// The squares whose resting piece is not drawn: it is the one in the air.
    pub fn hidden(&self) -> Vec<Square> {
        match self.line.playing(0.0) {
            Some((Act::Move(m), _)) => vec![m.mv.to()],
            Some((Act::Back(m), _)) => {
                let mut out = vec![m.mv.from()];
                out.extend(m.mv.taken.iter().copied());
                out
            }
            None => Vec::new(),
        }
    }

    /// The piece in the air now, if any.
    pub fn flying(&self, now: f64) -> Option<Flying> {
        let below = self.below;
        let (act, t) = self.line.playing(now)?;
        let (m, path, t): (&Moved, Vec<Square>, f32) = match act {
            Act::Move(m) => (m, m.mv.path.clone(), t),
            Act::Back(m) => {
                // Back the way it came, straight from its last square to its first.
                (m, vec![m.mv.to(), m.mv.from()], t)
            }
        };
        let hops = path.len() - 1;
        let at = (t * hops as f32).min(hops as f32 - 1e-4);
        let (i, local) = (at as usize, at.fract());
        let s = carry(local);
        let (a, b) = (centre(path[i], below), centre(path[i + 1], below));
        let (x, y) = (between(a.0, b.0, s), between(a.1, b.1, s));
        let height = hop(s);
        let crowned = match act {
            Act::Move(m) => crowned_on(m).is_some_and(|c| i > c || (i == c && local > 0.85)),
            Act::Back(_) => m.piece.king,
        };
        let piece = Piece {
            side: m.side,
            king: m.piece.king || crowned,
        };
        let (sa, sb) = (on_square(path[i], below), on_square(path[i + 1], below));
        let far = (sb - sa).length();
        Some(Flying {
            piece,
            x,
            y,
            height,
            solid: vec3(
                between(sa.x, sb.x, s),
                (0.45 + 0.05 * far) * height,
                between(sa.z, sb.z, s),
            ),
        })
    }

    /// Pieces leaving or coming back now.
    pub fn leaving(&self, now: f64) -> Vec<Leaving> {
        let Some((act, t)) = self.line.playing(now) else {
            return Vec::new();
        };
        match act {
            Act::Move(m) => {
                let hops = (m.mv.path.len() - 1) as f32;
                m.mv
                    .taken
                    .iter()
                    .zip(&m.took)
                    .enumerate()
                    .map(|(k, (&square, &piece))| {
                        // It goes as the taker comes down past it.
                        let local = (t * hops - k as f32).clamp(0.0, 1.0);
                        Leaving {
                            piece,
                            square,
                            shown: 1.0 - smooth(((local - 0.5) / 0.5).clamp(0.0, 1.0)),
                        }
                    })
                    .collect()
            }
            Act::Back(m) => m
                .mv
                .taken
                .iter()
                .zip(&m.took)
                .map(|(&square, &piece)| Leaving {
                    piece,
                    square,
                    shown: smooth(((t - 0.3) / 0.7).clamp(0.0, 1.0)),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use checkers_core::{Rules, Square};

    fn sq(name: &str) -> Square {
        Square::parse(name).unwrap()
    }

    fn run(shown: &mut Shown, game: &Game, from: f64) -> (f64, Vec<Cue>) {
        let (mut now, mut cues) = (from, Vec::new());
        for _ in 0..5000 {
            cues.extend(shown.advance(now, Side::White, game));
            if shown.is_idle() {
                break;
            }
            now += 1.0 / 60.0;
        }
        assert!(shown.is_idle());
        (now, cues)
    }

    #[test]
    fn a_double_capture_hops_twice_and_its_pieces_fade_in_turn() {
        let mut board = Board::empty();
        board.put(sq("c3"), Some(Piece::man(Side::White)));
        board.put(sq("d4"), Some(Piece::man(Side::Black)));
        board.put(sq("f6"), Some(Piece::man(Side::Black)));
        board.put(sq("a7"), Some(Piece::man(Side::Black)));
        let mut game = Game::from_board(board, Side::White, Rules::Flying);
        let mut shown = Shown::new();
        run(&mut shown, &game, 0.0);
        game.play_text("c3xe5xg7").unwrap();
        let played = game.history().last().unwrap();
        let act = Act::Move(Moved::of(played, true));
        let secs = seconds(&act, false);
        shown.push(act, secs);
        let cues = shown.advance(1.0, Side::White, &game);
        assert_eq!(cues.iter().filter(|c| matches!(c, Cue::Lands { took: true, .. })).count(), 2);
        assert_eq!(shown.hidden(), [sq("g7")]);
        // A quarter in: on its first hop, the first piece still there, the second untouched.
        let quarter = 1.0 + f64::from(secs) * 0.25;
        let flying = shown.flying(quarter).unwrap();
        let (c3, e5) = (centre(sq("c3"), Side::White), centre(sq("e5"), Side::White));
        assert!(flying.x > c3.0 && flying.x < e5.0 && flying.height > 0.0);
        let leaving = shown.leaving(quarter);
        assert_eq!(leaving.len(), 2);
        assert!(leaving[0].shown > 0.99 && leaving[1].shown > 0.99);
        // Three quarters in: the first is gone, the second still there.
        let late = shown.leaving(1.0 + f64::from(secs) * 0.75);
        assert!(late[0].shown < 0.01 && late[1].shown > 0.99);
        run(&mut shown, &game, 1.0);
        assert_eq!(shown.board, *game.board());
        assert_eq!(shown.last, Some((sq("c3"), sq("g7"))));
    }

    #[test]
    fn a_crown_comes_on_the_far_row_and_a_take_back_returns_everything() {
        let mut board = Board::empty();
        board.put(sq("b6"), Some(Piece::man(Side::White)));
        board.put(sq("c7"), Some(Piece::man(Side::Black)));
        board.put(sq("e7"), Some(Piece::man(Side::Black)));
        board.put(sq("a1"), Some(Piece::man(Side::Black)));
        let mut game = Game::from_board(board.clone(), Side::White, Rules::Flying);
        let mut shown = Shown::new();
        run(&mut shown, &game, 0.0);
        game.play_text("b6xd8xg5").unwrap();
        let moved = Moved::of(game.history().last().unwrap(), false);
        let act = Act::Move(moved.clone());
        let secs = seconds(&act, true);
        shown.push(act, secs);
        let cues = shown.advance(1.0, Side::White, &game);
        assert!(cues.iter().any(|c| matches!(c, Cue::Crowned { .. })));
        assert!(!shown.flying(1.0 + f64::from(secs) * 0.2).unwrap().piece.king);
        assert!(shown.flying(1.0 + f64::from(secs) * 0.8).unwrap().piece.king);
        run(&mut shown, &game, 1.0);

        game.undo().unwrap();
        shown.push(Act::Back(moved), pace::BACK);
        shown.advance(5.0, Side::White, &game);
        assert_eq!(shown.board, board);
        assert_eq!(shown.leaving(5.0).len(), 2);
        assert_eq!(shown.flying(5.0).unwrap().piece, Piece::man(Side::White));
        run(&mut shown, &game, 5.0);
        assert_eq!(shown.board, *game.board());
    }
}
