//! The one live game of Hex, shared by the window and the server.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use game_mcp::records::{self, Store};
use hex_core::{Colour, Game, Move, Outcome};
use serde_json::{Value, json};

/// Who sits on the other side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opponent {
    Model,
    /// A second person at the same board.
    Person,
}

/// Something that happened, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// Move `index` of the game was played (a tile, or the swap).
    Played { index: usize },
    Refused,
    Started,
    Ended(Outcome),
    Stopped,
    /// How many moves were taken back.
    TookBack(usize),
    Saved(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoveNote {
    pub seconds: f32,
    pub reason: Option<String>,
    pub by_model: bool,
    /// Played by the model playing for the person.
    pub for_you: bool,
}

pub struct State {
    pub game: Game,
    pub opponent: Opponent,
    pub version: u64,
    pub events: VecDeque<Event>,
    /// One note for each move.
    pub notes: Vec<MoveNote>,
    thinking_since: Instant,
    used: [Duration; 2],
    pub client: Option<Client>,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person moves, for its note.
    for_you_now: bool,
    pub stopped: bool,
    pub model_label: Option<String>,
    pub model_id: Option<String>,
    pub takebacks: u32,
    started: SystemTime,
    pub store: Option<Store>,
    pub want_three_d: Option<bool>,
}

/// The person is red against a model; the model blue.
pub const PERSON: Colour = Colour::Red;

fn slot(c: Colour) -> usize {
    match c {
        Colour::Red => 0,
        Colour::Blue => 1,
    }
}

impl State {
    fn new() -> State {
        State {
            game: Game::new(11, Colour::Red, true).expect("11 is a size"),
            opponent: Opponent::Model,
            version: 0,
            events: VecDeque::new(),
            notes: Vec::new(),
            thinking_since: Instant::now(),
            used: [Duration::ZERO; 2],
            client: None,
            you: None,
            for_you_now: false,
            stopped: false,
            model_label: None,
            model_id: None,
            takebacks: 0,
            started: SystemTime::now(),
            store: None,
            want_three_d: None,
        }
    }

    fn push(&mut self, event: Event) {
        self.events.push_back(event);
        while self.events.len() > 256 {
            self.events.pop_front();
        }
        self.version += 1;
    }

    pub fn finished(&self) -> bool {
        self.stopped || self.game.outcome().is_some()
    }

    /// The model's colour: blue against a model, none between two people.
    pub fn model_colour(&self) -> Option<Colour> {
        (self.opponent == Opponent::Model).then_some(PERSON.other())
    }

    /// Whether a hand at the board may play now.
    pub fn board_may_play(&self) -> bool {
        !self.finished()
            && self.you.is_none()
            && match self.opponent {
                Opponent::Person => true,
                Opponent::Model => self.game.turn() == Some(PERSON),
            }
    }

    pub fn model_present(&self) -> bool {
        self.client.as_ref().is_some_and(|c| c.last_seen.elapsed() < Duration::from_secs(600))
    }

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

    pub fn time_used(&self, colour: Colour) -> Duration {
        let running = if self.game.turn() == Some(colour) && !self.finished() { self.thinking_since.elapsed() } else { Duration::ZERO };
        self.used[slot(colour)] + running
    }

    fn after(&mut self, colour: Colour, by_model: bool, reason: Option<&str>) {
        let thought = self.thinking_since.elapsed();
        self.used[slot(colour)] += thought;
        self.thinking_since = Instant::now();
        self.notes.push(MoveNote {
            seconds: thought.as_secs_f32(),
            reason: reason.map(str::trim).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect()),
            by_model,
            for_you: self.for_you_now,
        });
        let index = self.game.moves().len() - 1;
        self.push(Event::Played { index });
        if let Some(outcome) = self.game.outcome() {
            self.push(Event::Ended(outcome));
            self.autosave();
        }
    }

    /// A move by hand: the person's (a tile, or the Swap button), or either side's between two people.
    pub fn board_play(&mut self, m: Move) -> bool {
        if !self.board_may_play() {
            self.push(Event::Refused);
            return false;
        }
        let colour = self.game.turn().expect("not over");
        match self.game.play(colour, m) {
            Ok(()) => {
                self.after(colour, false, None);
                true
            }
            Err(_) => {
                self.push(Event::Refused);
                false
            }
        }
    }

    /// What the model wrote: a tile, or `swap`.
    pub fn model_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let Some(colour) = self.model_colour() else {
            return Err("this game is between two people at the board; the model has no side in it. game_open starts one against you.".to_owned());
        };
        if self.game.outcome().is_some() {
            return Err("the game is over".to_owned());
        }
        if self.stopped {
            return Err("the game was stopped with no result. game_open starts another.".to_owned());
        }
        if self.game.turn() != Some(colour) {
            return Err("it is not your turn: the person is to move. Call game_wait.".to_owned());
        }
        let played = Move::parse(text, self.game.n()).and_then(|m| self.game.play(colour, m).map(|()| m));
        match played {
            Ok(m) => {
                self.after(colour, true, reason);
                Ok(crate::live::played_words(self, m))
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(e)
            }
        }
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote: a tile, or `swap`, for red.
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.opponent != Opponent::Model {
            return Err(game_mcp::seat::TWO_PEOPLE.to_owned());
        }
        if self.game.outcome().is_some() {
            return Err("the game is over".to_owned());
        }
        if self.stopped {
            return Err("the game was stopped with no result.".to_owned());
        }
        if self.game.turn() != Some(PERSON) {
            return Err("it is not your turn: your opponent is to move. Call game_wait.".to_owned());
        }
        match Move::parse(text, self.game.n()).and_then(|m| self.game.play(PERSON, m).map(|()| m)) {
            Ok(m) => {
                self.for_you_now = true;
                self.after(PERSON, false, reason);
                self.for_you_now = false;
                Ok(game_mcp::seat::reword(&crate::live::played_words_as(self, m, PERSON)))
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(e)
            }
        }
    }

    /// A new game: `first` moves first, on `n` by `n`, with or without the swap rule.
    pub fn new_game(&mut self, opponent: Opponent, first: Colour, n: u8, swap_rule: bool) {
        if !self.finished() {
            self.autosave();
        }
        self.game = Game::new(n, first, swap_rule).unwrap_or_else(|_| Game::new(11, first, swap_rule).expect("11 is a size"));
        self.opponent = opponent;
        self.notes.clear();
        self.used = [Duration::ZERO; 2];
        self.thinking_since = Instant::now();
        self.stopped = false;
        self.takebacks = 0;
        self.started = SystemTime::now();
        self.push(Event::Started);
    }

    /// Takes back the person's last move and the model's reply after it; between two people,
    /// the last move.
    pub fn take_back(&mut self) -> usize {
        // Not while a model plays for the person: the board is its until the seat is given back.
        if self.you.is_some() {
            return 0;
        }
        if self.stopped {
            return 0;
        }
        let mut taken = 0;
        match self.opponent {
            Opponent::Person => {
                if self.game.undo().is_some() {
                    self.notes.pop();
                    taken = 1;
                }
            }
            Opponent::Model => {
                if !self.game.moves().iter().any(|(c, _)| *c == PERSON) {
                    return 0;
                }
                while let Some((colour, _)) = self.game.undo() {
                    self.notes.pop();
                    taken += 1;
                    if colour == PERSON {
                        break;
                    }
                }
            }
        }
        if taken > 0 {
            self.takebacks += 1;
            self.thinking_since = Instant::now();
            self.push(Event::TookBack(taken));
        }
        taken
    }

    pub fn resign(&mut self, colour: Colour) -> bool {
        if self.finished() {
            return false;
        }
        self.game.resign(colour);
        let outcome = self.game.outcome().expect("just resigned");
        self.push(Event::Ended(outcome));
        self.autosave();
        true
    }

    pub fn stop(&mut self) -> bool {
        if self.finished() {
            return false;
        }
        self.stopped = true;
        self.push(Event::Stopped);
        self.autosave();
        true
    }

    pub fn status_word(&self) -> &'static str {
        if self.game.outcome().is_some() {
            "finished"
        } else if self.stopped {
            "stopped"
        } else {
            "in progress"
        }
    }

    pub fn last_reason(&self) -> Option<&str> {
        self.notes.iter().rev().find(|n| n.by_model).and_then(|n| n.reason.as_deref())
    }

    pub fn record(&self) -> Value {
        let who = |colour: Colour| match self.opponent {
            Opponent::Model if colour != PERSON => json!({
                "kind": "model",
                "name": self.model_name(),
                "model": self.model_id,
                "client": self.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
                "joins": "left and right",
            }),
            _ if self.notes.iter().any(|n| n.for_you) => json!({"kind": "person", "name": "Person", "played_for_by": self.you_name(), "joins": if colour == Colour::Red { "top and bottom" } else { "left and right" }}),
            _ => json!({"kind": "person", "name": "Person", "joins": if colour == Colour::Red { "top and bottom" } else { "left and right" }}),
        };
        let moves: Vec<Value> = self
            .game
            .moves()
            .iter()
            .enumerate()
            .map(|(i, (colour, m))| {
                let note = self.notes.get(i);
                json!({
                    "ply": i + 1,
                    "colour": colour.name(),
                    "by": match note {
                        Some(n) if n.by_model => "model",
                        Some(n) if n.for_you => "model for you",
                        _ => "person",
                    },
                    "move": m.to_string(),
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                })
            })
            .collect();
        let outcome = self.game.outcome();
        json!({
            "format": records::FORMAT,
            "game": "hex",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {"red": who(Colour::Red), "blue": who(Colour::Blue)},
            "size": self.game.n(),
            "swap_rule": self.game.swap_rule(),
            "first": self.game.first().name(),
            "status": self.status_word(),
            "result": match outcome {
                Some(Outcome::Won(Colour::Red)) | Some(Outcome::Resigned(Colour::Blue)) => "1-0",
                Some(Outcome::Won(Colour::Blue)) | Some(Outcome::Resigned(Colour::Red)) => "0-1",
                None => "*",
            },
            "ending": outcome.map(|o| match o {
                Outcome::Won(c) => format!("{} joined {}", c.name(), if c == Colour::Red { "top and bottom" } else { "left and right" }),
                Outcome::Resigned(c) => format!("{} resigned", c.name()),
            }),
            "winner": match outcome {
                Some(Outcome::Won(c)) => Some(c.name()),
                Some(Outcome::Resigned(c)) => Some(c.other().name()),
                None => None,
            },
            "chain": self.game.chain().map(|c| c.iter().map(ToString::to_string).collect::<Vec<_>>()),
            "seconds_used": {
                "red": self.time_used(Colour::Red).as_secs_f32().round(),
                "blue": self.time_used(Colour::Blue).as_secs_f32().round(),
            },
            "takebacks": self.takebacks,
            "moves": moves,
            "analysis": null,
        })
    }

    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.game.moves().is_empty()
        {
            let _ = store.save(&self.record());
        }
    }

    pub fn save_record(&mut self) -> Result<PathBuf, String> {
        let Some(store) = self.store.clone() else {
            return Err("this session keeps no records".to_owned());
        };
        let path = store.save(&self.record()).map_err(|e| e.to_string())?;
        self.push(Event::Saved(path.clone()));
        Ok(path)
    }
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    repaint: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

/// A handle on the live game. Clone it freely.
#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

/// The locked state; dropping it after a change wakes waiters and asks for a repaint.
pub struct Guard<'a> {
    guard: Option<MutexGuard<'a, State>>,
    shared: &'a Shared,
    version: u64,
}

impl std::ops::Deref for Guard<'_> {
    type Target = State;
    fn deref(&self) -> &State {
        self.guard.as_ref().expect("held until drop")
    }
}

impl std::ops::DerefMut for Guard<'_> {
    fn deref_mut(&mut self) -> &mut State {
        self.guard.as_mut().expect("held until drop")
    }
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let changed = self.guard.as_ref().is_some_and(|g| g.version != self.version);
        self.guard = None;
        if changed {
            self.shared.changed.notify_all();
            if let Some(repaint) = self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                repaint();
            }
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Session::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session {
            shared: Arc::new(Shared { state: Mutex::new(State::new()), changed: Condvar::new(), repaint: Mutex::new(None) }),
        }
    }

    pub fn lock(&self) -> Guard<'_> {
        let guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        Guard { version: guard.version, guard: Some(guard), shared: &self.shared }
    }

    pub fn on_change(&self, repaint: impl Fn() + Send + Sync + 'static) {
        *self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(repaint));
    }

    pub fn wait_until(&self, timeout: Duration, ready: impl Fn(&State) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if ready(&guard) {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            guard = self.shared.changed.wait_timeout(guard, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// The model playing for the person said who it is (with the name it chose), or is still there.
    pub fn you_seen(&self, introduced: Option<(&str, &str)>, name: Option<&str>) {
        let mut state = self.lock();
        game_mcp::seat::seen(&mut state.you, introduced, name);
        state.version += 1;
    }

    /// The person takes their seat back.
    pub fn you_leave(&self) {
        let mut state = self.lock();
        if state.you.take().is_some() {
            state.version += 1;
        }
    }

    pub fn client_seen(&self, introduced: Option<(&str, &str)>) {
        let mut state = self.lock();
        let was_present = state.model_present();
        match (introduced, state.client.as_mut()) {
            (Some((name, version)), _) => {
                state.client = Some(Client { name: name.to_owned(), version: version.to_owned(), last_seen: Instant::now() });
            }
            (None, Some(client)) => client.last_seen = Instant::now(),
            (None, None) => {
                state.client = Some(Client { name: "unknown".to_owned(), version: String::new(), last_seen: Instant::now() });
            }
        }
        if !was_present || introduced.is_some() {
            state.version += 1;
        }
    }
}
