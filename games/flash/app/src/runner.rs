//! Flash on a thread of its own, beside the window. Ruffle runs here: it keeps time, plays the
//! model's moves and answers its looks whether the window draws or not (hidden behind other
//! windows, minimized), and draws each frame into a texture the window shows.
//!
//! The window sends what the person does (`Command`); it reads what to show (`Display`).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ruffle_core::PlayerEvent;
use ruffle_render_wgpu::descriptors::Descriptors;

use crate::movie::{Movie, Setup, Viewport};
use crate::pilot::Pilot;
use crate::session::Session;

/// What the window asks of the Flash thread.
pub enum Command {
    Open { path: PathBuf, viewport: Viewport, sound: Option<rodio::mixer::Mixer>, saves: Option<PathBuf> },
    Close,
    Viewport(Viewport),
    Events(Vec<PlayerEvent>),
    Playing(bool),
    Volume(f32),
}

/// What the window shows, as the Flash thread last left it.
#[derive(Default)]
pub struct Display {
    pub texture: Option<wgpu::Texture>,
    /// Changes whenever `texture` is another one (another game, another size).
    pub generation: u64,
    pub name: Option<String>,
    pub path: Option<PathBuf>,
    pub stage: (u32, u32),
    pub playing: bool,
    /// How long until the game wants its next frame.
    pub next_frame: Duration,
    /// A move of the model's is playing.
    pub busy: bool,
    /// What went wrong, for the window to say: a title and a line.
    pub problems: Vec<(String, String)>,
}

pub struct Runner {
    commands: Sender<Command>,
    display: Arc<Mutex<Display>>,
}

/// One frame, about.
const FRAME: Duration = Duration::from_micros(16_667);
/// With nothing playing, the thread still looks for the model's asks this often.
const IDLE: Duration = Duration::from_millis(25);

impl Runner {
    /// Starts the thread. `gpu` makes Ruffle's view of the window's device (again after a crash);
    /// `repaint` asks the window to draw.
    pub fn start(
        gpu: impl Fn() -> Arc<Descriptors> + Send + 'static,
        session: Session,
        repaint: impl Fn() + Send + Sync + 'static,
    ) -> Runner {
        let (commands, rx) = channel();
        let display = Arc::new(Mutex::new(Display::default()));
        let shared = display.clone();
        std::thread::Builder::new()
            .name("agon-flash".into())
            .spawn(move || run(gpu, session, rx, shared, repaint))
            .expect("the Flash thread starts");
        Runner { commands, display }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn display(&self) -> MutexGuard<'_, Display> {
        self.display.lock().unwrap_or_else(|e| e.into_inner())
    }
}

struct Thread {
    descriptors: Arc<Descriptors>,
    movie: Option<Movie>,
    pilot: Pilot,
    volume: f32,
    generation: u64,
    problems: Vec<(String, String)>,
}

impl Thread {
    fn handle(&mut self, command: Command) {
        match command {
            Command::Open { path, viewport, sound, saves } => {
                // The old game goes first, and its sound with it.
                self.movie = None;
                self.generation += 1;
                let setup = Setup { sound, saves, ..Setup::default() };
                match Movie::open_with(&self.descriptors, &path, viewport, setup) {
                    Ok(mut movie) => {
                        movie.set_volume(self.volume);
                        self.movie = Some(movie);
                    }
                    Err(error) => {
                        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.problems.push((format!("{name} did not open"), error));
                    }
                }
            }
            Command::Close => {
                self.movie = None;
                self.generation += 1;
            }
            Command::Viewport(viewport) => {
                if let Some(movie) = self.movie.as_mut()
                    && movie.set_viewport(viewport)
                {
                    self.generation += 1;
                }
            }
            Command::Events(events) => {
                if let Some(movie) = self.movie.as_mut() {
                    for event in events {
                        movie.event(event);
                    }
                }
            }
            Command::Playing(on) => {
                if let Some(movie) = self.movie.as_mut() {
                    movie.set_playing(on);
                }
            }
            Command::Volume(volume) => {
                self.volume = volume;
                if let Some(movie) = self.movie.as_mut() {
                    movie.set_volume(volume);
                }
            }
        }
    }

    /// One frame: the model's asks and moves, time, the picture. True when it drew.
    fn step(&mut self, session: &Session, dt: Duration) -> bool {
        self.pilot.serve(session, self.movie.as_mut(), dt);
        let Some(movie) = self.movie.as_mut() else { return false };
        if movie.playing() {
            movie.tick(dt);
        }
        movie.render()
    }

    fn publish(&self, display: &Mutex<Display>) {
        let mut d = display.lock().unwrap_or_else(|e| e.into_inner());
        if d.generation != self.generation {
            d.texture = self.movie.as_ref().and_then(Movie::texture);
            d.generation = self.generation;
        }
        match &self.movie {
            Some(movie) => {
                d.name = Some(movie.name());
                d.path = Some(movie.path.clone());
                d.stage = movie.stage;
                d.playing = movie.playing();
                d.next_frame = movie.next_frame_in();
            }
            None => {
                d.name = None;
                d.path = None;
                d.playing = false;
            }
        }
        d.busy = self.pilot.busy();
        d.problems.extend(self.problems.iter().cloned());
    }
}

fn run(
    gpu: impl Fn() -> Arc<Descriptors>,
    session: Session,
    rx: Receiver<Command>,
    display: Arc<Mutex<Display>>,
    repaint: impl Fn(),
) {
    let mut t = Thread { descriptors: gpu(), movie: None, pilot: Pilot::default(), volume: 1.0, generation: 0, problems: Vec::new() };
    let mut last = Instant::now();
    loop {
        let active = t.movie.as_ref().is_some_and(Movie::playing) || t.pilot.busy();
        let wait = if active { FRAME.saturating_sub(last.elapsed()) } else { IDLE };
        let mut commands = Vec::new();
        match rx.recv_timeout(wait) {
            Ok(command) => commands.push(command),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        commands.extend(rx.try_iter());
        let had_commands = !commands.is_empty();
        let mut changed = false;
        if !commands.is_empty() {
            let handled = catch_unwind(AssertUnwindSafe(|| {
                for command in commands {
                    t.handle(command);
                }
            }));
            changed = true;
            if handled.is_err() {
                stopped(&mut t, &gpu);
            }
        }
        // Commands may come between frames; a frame comes when it is due.
        if active && had_commands && last.elapsed() < FRAME {
            t.publish(&display);
            t.problems.clear();
            repaint();
            continue;
        }
        let now = Instant::now();
        let dt = (now - last).min(Duration::from_millis(100));
        last = now;
        match catch_unwind(AssertUnwindSafe(|| t.step(&session, dt))) {
            Ok(drew) => changed |= drew,
            Err(_) => {
                stopped(&mut t, &gpu);
                changed = true;
            }
        }
        if changed || t.pilot.busy() {
            t.publish(&display);
            t.problems.clear();
            repaint();
        }
    }
}

/// The game stopped Ruffle: it is closed, Ruffle's shared state is made anew (it may be left
/// locked), and the window says so.
fn stopped(t: &mut Thread, gpu: &impl Fn() -> Arc<Descriptors>) {
    let name = t.movie.as_ref().map(Movie::name).unwrap_or_else(|| "The game".to_owned());
    t.movie = None;
    t.pilot = Pilot::default();
    t.generation += 1;
    t.descriptors = gpu();
    t.problems.push((format!("{name} stopped"), "Ruffle could not go on with this game.".to_owned()));
}
