//! The model's hands at the game. Once a frame (on Flash's own thread) it answers the model's
//! looks, plays its move part by part, and keeps the game still while the model thinks: a model
//! is slow next to a game, so the game waits for it (the plan's default; real time comes later as
//! a choice).

use std::collections::VecDeque;
use std::hash::Hasher;
use std::io::Cursor;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use ruffle_core::PlayerEvent;
use ruffle_core::events::MouseButton;

use crate::movie::Movie;
use crate::script::{At, Part, Touch};
use crate::session::{Ask, Session, Shown};

/// After the last press the game runs this much longer, so the move lands before it stops.
const SETTLE: Duration = Duration::from_millis(100);
/// While settling, the screen is looked at this often; two looks alike, and it has settled.
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// The longest side of the picture the model gets.
const PICTURE: u32 = 1024;

struct Running {
    parts: VecDeque<Part>,
    /// Time into the current part.
    into: Duration,
    /// The next touch of the current timed part.
    next: usize,
    /// While settling: when the screen was last looked at, and how it looked.
    looked: Option<(Duration, u64)>,
    /// Settles that ran out of time before the screen stood still.
    restless: u32,
    total: Duration,
    tail: Duration,
    words: Vec<String>,
    reply: Sender<Result<String, String>>,
}

#[derive(Default)]
pub struct Pilot {
    running: Option<Running>,
    /// The game was stopped for the model: it is let go when the model leaves.
    froze: bool,
    /// Where the model's pointer is, on the stage: drawn into its pictures.
    pointer: Option<At>,
}

const NONE_OPEN: &str = "No Flash game is open at the window. The person picks one there (game_state lists the files they have).";

impl Pilot {
    /// A move is being played.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Once a frame, before the movie's time passes by `dt`. True while a move plays.
    pub fn serve(&mut self, session: &Session, movie: Option<&mut Movie>, dt: Duration) -> bool {
        let mut state = session.lock();
        let mut told = false;
        let shown = movie.as_ref().map(|m| Shown { name: m.name(), stage: m.stage, as3: m.as3, playing: m.playing() });
        if state.movie != shown {
            if state.movie.as_ref().map(|m| &m.name) != shown.as_ref().map(|m| &m.name) {
                self.pointer = None;
            }
            state.movie = shown;
            state.version += 1;
        }
        let seated = state.seated();
        let Some(movie) = movie else {
            for ask in state.asks.drain(..) {
                match ask {
                    Ask::Look(tx) => drop(tx.send(Err(NONE_OPEN.into()))),
                    Ask::Act(_, tx) => drop(tx.send(Err(NONE_OPEN.into()))),
                }
            }
            if let Some(run) = self.running.take() {
                let _ = run.reply.send(Err("The person closed the game while your move played.".into()));
                state.doing = None;
            }
            self.froze = false;
            return false;
        };

        // A model sat down: the game waits for it. It left: the game runs on.
        if seated && self.running.is_none() && !self.froze {
            movie.set_playing(false);
            self.froze = true;
        } else if !seated && self.froze {
            if self.running.is_none() {
                movie.set_playing(true);
            }
            self.froze = false;
        }
        playing_now(&mut state, movie);

        if self.running.is_some() {
            drop(state);
            let finished = self.advance(movie, dt);
            state = session.lock();
            if finished {
                let run = self.running.take().expect("running");
                if seated {
                    movie.set_playing(false);
                    self.froze = true;
                }
                playing_now(&mut state, movie);
                state.doing = None;
                state.done = Some((run.words.clone(), Instant::now()));
                state.moves += 1;
                state.version += 1;
                told = true;
                let restless = if run.restless > 0 { "; the screen was still moving when settle ran out" } else { "" };
                // The hub says "Played <this>." and adds the state and the frame.
                let _ = run.reply.send(Ok(format!("{} ({:.2} s{restless})", run.words.join("; "), run.total.as_secs_f64())));
            }
        } else {
            while let Some(ask) = state.asks.pop_front() {
                match ask {
                    Ask::Look(tx) => {
                        let _ = tx.send(picture(movie, self.pointer));
                    }
                    Ask::Act(script, tx) => {
                        movie.set_playing(true);
                        playing_now(&mut state, movie);
                        state.doing = Some(script.words.clone());
                        state.version += 1;
                        told = true;
                        self.running = Some(Running {
                            parts: script.parts.into(),
                            into: Duration::ZERO,
                            next: 0,
                            looked: None,
                            restless: 0,
                            total: Duration::ZERO,
                            tail: Duration::ZERO,
                            words: script.words,
                            reply: tx,
                        });
                        // What happens at once happens now.
                        drop(state);
                        self.advance(movie, Duration::ZERO);
                        state = session.lock();
                        break;
                    }
                }
            }
        }
        drop(state);
        if told {
            session.changed();
        }
        self.running.is_some()
    }

    /// Plays `dt` more of the move. True when it is over.
    fn advance(&mut self, movie: &mut Movie, dt: Duration) -> bool {
        let Some(run) = self.running.as_mut() else { return false };
        run.total += dt;
        let mut left = dt;
        loop {
            match run.parts.front() {
                Some(Part::Timed { touches, length }) => {
                    run.into += std::mem::take(&mut left);
                    while run.next < touches.len() && touches[run.next].0 <= run.into {
                        let touch = touches[run.next].1.clone();
                        run.next += 1;
                        if let Some(at) = pointer_of(&touch) {
                            self.pointer = Some(at);
                        }
                        touch_movie(movie, &touch);
                    }
                    if run.into < *length || run.next < touches.len() {
                        return false;
                    }
                    left = run.into - *length;
                    run.parts.pop_front();
                    run.into = Duration::ZERO;
                    run.next = 0;
                }
                Some(Part::Settle(most)) => {
                    let most = *most;
                    run.into += left;
                    left = Duration::ZERO;
                    let due = run.looked.is_none_or(|(at, _)| run.into >= at + LOOK_EVERY);
                    let mut still = false;
                    if due && let Some(frame) = movie.capture() {
                        let mut hasher = std::collections::hash_map::DefaultHasher::new();
                        hasher.write(frame.as_raw());
                        let look = hasher.finish();
                        still = run.looked.is_some_and(|(_, before)| before == look);
                        run.looked = Some((run.into, look));
                    }
                    if still || run.into >= most {
                        if !still {
                            run.restless += 1;
                        }
                        run.parts.pop_front();
                        run.into = Duration::ZERO;
                        run.looked = None;
                        continue;
                    }
                    return false;
                }
                None => {
                    run.tail += left;
                    return run.tail >= SETTLE;
                }
            }
        }
    }
}

/// The shared state says whether the game runs, as it does now (before any answer goes out).
fn playing_now(state: &mut crate::session::State, movie: &Movie) {
    if let Some(shown) = state.movie.as_mut() {
        let playing = movie.playing();
        if shown.playing != playing {
            shown.playing = playing;
            state.version += 1;
        }
    }
}

fn pointer_of(touch: &Touch) -> Option<At> {
    match touch {
        Touch::MouseMove(at) | Touch::MouseDown(at, _) | Touch::MouseUp(at, _) => Some(*at),
        _ => None,
    }
}

/// A point of the stage in the movie's viewport pixels.
fn on_viewport(movie: &Movie, at: At) -> (f64, f64) {
    let v = movie.viewport();
    let (sw, sh) = (movie.stage.0.max(1) as f64, movie.stage.1.max(1) as f64);
    (at.x * v.width as f64 / sw, at.y * v.height as f64 / sh)
}

fn touch_movie(movie: &mut Movie, touch: &Touch) {
    let button = |right: bool| if right { MouseButton::Right } else { MouseButton::Left };
    match touch {
        Touch::KeyDown(k) => {
            if let Some(key) = crate::keys::descriptor(*k, false) {
                movie.event(PlayerEvent::KeyDown { key });
            }
        }
        Touch::KeyUp(k) => {
            if let Some(key) = crate::keys::descriptor(*k, false) {
                movie.event(PlayerEvent::KeyUp { key });
            }
        }
        Touch::MouseMove(at) => {
            let (x, y) = on_viewport(movie, *at);
            movie.event(PlayerEvent::MouseMove { x, y });
        }
        Touch::MouseDown(at, right) => {
            let (x, y) = on_viewport(movie, *at);
            movie.event(PlayerEvent::MouseDown { x, y, button: button(*right), index: None });
        }
        Touch::MouseUp(at, right) => {
            let (x, y) = on_viewport(movie, *at);
            movie.event(PlayerEvent::MouseUp { x, y, button: button(*right) });
        }
        Touch::Text(text) => {
            for codepoint in text.chars() {
                movie.event(PlayerEvent::TextInput { codepoint });
            }
        }
    }
}

/// The pointer as a hand on the screen sees it: a white arrow edged in black, its tip at `at`.
fn draw_pointer(image: &mut image::RgbaImage, at: (f64, f64)) {
    const ARROW: [(f64, f64); 7] = [(0.0, 0.0), (0.0, 16.0), (4.0, 12.5), (7.0, 19.0), (9.5, 18.0), (6.5, 11.5), (11.5, 11.5)];
    let inside = |x: f64, y: f64| {
        let mut c = false;
        let mut j = ARROW.len() - 1;
        for i in 0..ARROW.len() {
            let (xi, yi) = ARROW[i];
            let (xj, yj) = ARROW[j];
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                c = !c;
            }
            j = i;
        }
        c
    };
    let (w, h) = (image.width() as i64, image.height() as i64);
    for dy in -2i64..22 {
        for dx in -2i64..15 {
            let (px, py) = (at.0.round() as i64 + dx, at.1.round() as i64 + dy);
            if px < 0 || py < 0 || px >= w || py >= h {
                continue;
            }
            let (x, y) = (dx as f64 + 0.5, dy as f64 + 0.5);
            let colour = if inside(x, y) {
                [255, 255, 255, 255]
            } else if [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)]
                .iter()
                .any(|(ox, oy)| inside(x + ox, y + oy))
            {
                [0, 0, 0, 255]
            } else {
                continue;
            };
            image.put_pixel(px as u32, py as u32, image::Rgba(colour));
        }
    }
}

/// The frame as the model sees it: the stage at its own size (a large one scaled to fit), with
/// the model's pointer drawn where it is, as PNG.
pub fn picture(movie: &Movie, pointer: Option<At>) -> Result<Vec<u8>, String> {
    let frame = movie.capture().ok_or("The frame could not be read from the GPU.")?;
    let (sw, sh) = movie.stage;
    let k = (PICTURE as f64 / sw.max(sh).max(1) as f64).min(1.0);
    let (w, h) = (((sw as f64 * k).round() as u32).max(1), ((sh as f64 * k).round() as u32).max(1));
    let mut frame = image::imageops::resize(&frame, w, h, image::imageops::FilterType::Triangle);
    if let Some(at) = pointer {
        draw_pointer(&mut frame, (at.x * k, at.y * k));
    }
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(frame)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png)
}
