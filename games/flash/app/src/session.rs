//! What the model and the window share about Flash: who sits at it, which movie is open, and
//! the model's asks. Ruffle runs on the window's thread only, so a look or a move is put here
//! and the window answers it there, frame by frame.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::script::Script;

pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

/// The movie at the window, as the window last told.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub name: String,
    pub stage: (u32, u32),
    pub as3: bool,
    pub playing: bool,
}

/// What the model asked the window for.
pub enum Ask {
    /// A picture of the frame now, as PNG.
    Look(Sender<Result<Vec<u8>, String>>),
    /// A move to play in time; the answer comes when it has played.
    Act(Script, Sender<Result<String, String>>),
}

pub struct State {
    pub client: Option<Client>,
    pub model_label: Option<String>,
    pub model_id: Option<String>,
    pub movie: Option<Shown>,
    /// The games in the person's Flash folder, as the window last read them.
    pub files: Vec<String>,
    pub asks: VecDeque<Ask>,
    /// The model's move being played now, step by step, for the line under the game.
    pub doing: Option<Vec<String>>,
    /// The last move played, and when it ended.
    pub done: Option<(Vec<String>, Instant)>,
    pub moves: u32,
    /// Where each game's notes are kept (`<name>.md`); none keeps no notes.
    pub notes_dir: Option<std::path::PathBuf>,
    pub version: u64,
}

impl Default for State {
    fn default() -> Self {
        State {
            client: None,
            model_label: None,
            model_id: None,
            movie: None,
            files: Vec::new(),
            asks: VecDeque::new(),
            doing: None,
            done: None,
            moves: 0,
            notes_dir: None,
            version: 0,
        }
    }
}

impl State {
    pub fn model_name(&self) -> String {
        if let Some(label) = &self.model_label {
            return label.clone();
        }
        match &self.client {
            Some(client) if !client.name.to_ascii_lowercase().contains("claude") && client.name != "unknown" => {
                let name = client.name.replace(['-', '_'], " ");
                let mut chars = name.chars();
                chars.next().map_or("Claude".to_owned(), |f| f.to_uppercase().collect::<String>() + chars.as_str())
            }
            _ => "Claude".to_owned(),
        }
    }

    /// A model sits at Flash.
    pub fn seated(&self) -> bool {
        self.client.is_some()
    }

    fn notes_file(&self) -> Option<std::path::PathBuf> {
        let name = self.movie.as_ref()?.name.replace(['/', '\\'], "-");
        Some(self.notes_dir.as_ref()?.join(format!("{name}.md")))
    }

    /// The notes kept on the open game, the last part of them when they are long.
    pub fn notes(&self) -> Option<String> {
        let text = std::fs::read_to_string(self.notes_file()?).ok()?;
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let keep = 3000;
        let start = text.char_indices().rev().nth(keep).map_or(0, |(i, _)| i);
        Some(text[start..].to_owned())
    }

    /// Adds lines to the open game's notes.
    pub fn add_notes(&self, lines: &[String]) -> Result<(), String> {
        let file = self.notes_file().ok_or("No game is open to keep notes on.")?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&file).map_err(|e| e.to_string())?;
        for line in lines {
            writeln!(f, "- {}", line.replace('\n', " ")).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

type Repaint = Box<dyn Fn() + Send + Sync>;

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    repaint: Mutex<Option<Repaint>>,
}

#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

impl Default for Session {
    fn default() -> Self {
        Session::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session {
            shared: Arc::new(Shared { state: Mutex::new(State::default()), changed: Condvar::new(), repaint: Mutex::new(None) }),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The window is asked to draw again when something changes (a new ask above all).
    pub fn on_change(&self, repaint: impl Fn() + Send + Sync + 'static) {
        *self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(repaint));
    }

    pub fn changed(&self) {
        self.shared.changed.notify_all();
        if let Some(repaint) = self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            repaint();
        }
    }

    fn ask<T>(&self, make: impl FnOnce(Sender<T>) -> Ask) -> Receiver<T> {
        let (tx, rx) = channel();
        self.lock().asks.push_back(make(tx));
        self.changed();
        rx
    }

    /// A picture of the game now, from the window.
    pub fn look(&self, timeout: Duration) -> Result<Vec<u8>, String> {
        let rx = self.ask(Ask::Look);
        rx.recv_timeout(timeout).unwrap_or_else(|_| Err(NO_ANSWER.into()))
    }

    /// Plays `script` at the window, and answers when it has played.
    pub fn act(&self, script: Script) -> Result<String, String> {
        let timeout = script.length + Duration::from_secs(15);
        let rx = self.ask(|tx| Ask::Act(script, tx));
        rx.recv_timeout(timeout).unwrap_or_else(|_| Err(NO_ANSWER.into()))
    }

    pub fn client_seen(&self, introduced: Option<(&str, &str)>) {
        let mut state = self.lock();
        match (introduced, state.client.as_mut()) {
            (Some((name, version)), _) => {
                state.client = Some(Client { name: name.to_owned(), version: version.to_owned(), last_seen: Instant::now() });
                state.version += 1;
            }
            (None, Some(client)) => client.last_seen = Instant::now(),
            (None, None) => {
                state.client = Some(Client { name: "unknown".to_owned(), version: String::new(), last_seen: Instant::now() });
                state.version += 1;
            }
        }
        drop(state);
        self.changed();
    }
}

const NO_ANSWER: &str = "The window did not answer in time: Agon may be hidden or minimized, or busy. Try again in a moment.";
