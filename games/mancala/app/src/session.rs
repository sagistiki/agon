//! The one live game of mancala, shared by the window and the server.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use game_mcp::records::{self, Store};
use mancala_core::{Board, Game, Outcome, Side, Sown};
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
    Sown { sown: Sown, by_model: bool },
    Refused,
    Started,
    Ended(Outcome),
    Stopped,
    /// The sowings taken back, the last one first.
    TookBack(Vec<Sown>),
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
    /// Made by the model playing for the person.
    pub for_you: bool,
}

pub struct State {
    pub game: Game,
    pub opponent: Opponent,
    /// The side the person plays against a model.
    pub person: Side,
    pub version: u64,
    pub events: VecDeque<Event>,
    pub notes: Vec<MoveNote>,
    thinking_since: Instant,
    used: [Duration; 2],
    pub client: Option<Client>,
    /// The model playing for the person (from the second address), and the name it chose.
    pub you: Option<Client>,
    pub you_label: Option<String>,
    pub stopped: bool,
    pub model_label: Option<String>,
    pub model_id: Option<String>,
    pub takebacks: u32,
    started: SystemTime,
    pub store: Option<Store>,
    pub want_three_d: Option<bool>,
}

/// A board as JSON: each side's pits from its own left, and the stores.
pub fn board_json(board: &Board) -> Value {
    json!({
        "first": board.pits[0],
        "second": board.pits[1],
        "stores": {"first": board.stores[0], "second": board.stores[1]},
    })
}

impl State {
    fn new() -> State {
        State {
            game: Game::new(4),
            opponent: Opponent::Model,
            person: Side::First,
            version: 0,
            events: VecDeque::new(),
            notes: Vec::new(),
            thinking_since: Instant::now(),
            used: [Duration::ZERO; 2],
            client: None,
            you: None,
            you_label: None,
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
        self.stopped || self.game.is_over()
    }

    pub fn model_side(&self) -> Option<Side> {
        (self.opponent == Opponent::Model).then(|| self.person.other())
    }

    /// Whether a hand at the board may sow now: not while a model plays for the person.
    pub fn board_may_move(&self) -> bool {
        !self.finished()
            && self.you.is_none()
            && match self.opponent {
                Opponent::Person => true,
                Opponent::Model => self.game.turn() == self.person,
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

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        if let Some(label) = &self.you_label {
            return label.clone();
        }
        match &self.you {
            Some(client) if !client.name.to_ascii_lowercase().contains("claude") && client.name != "unknown" => client.name.replace(['-', '_'], " "),
            _ => "Claude".to_owned(),
        }
    }

    pub fn time_used(&self, side: Side) -> Duration {
        let running = if self.game.turn() == side && !self.finished() { self.thinking_since.elapsed() } else { Duration::ZERO };
        self.used[side as usize] + running
    }

    fn after(&mut self, sown: Sown, by_model: bool, reason: Option<&str>) {
        self.after_by(sown, by_model, false, reason);
    }

    fn after_by(&mut self, sown: Sown, by_model: bool, for_you: bool, reason: Option<&str>) {
        let thought = self.thinking_since.elapsed();
        self.used[sown.side as usize] += thought;
        self.thinking_since = Instant::now();
        self.notes.push(MoveNote {
            seconds: thought.as_secs_f32(),
            reason: reason.map(str::trim).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect()),
            by_model,
            for_you,
        });
        self.push(Event::Sown { sown, by_model });
        if let Some(outcome) = self.game.outcome().cloned() {
            self.push(Event::Ended(outcome));
            self.autosave();
        }
    }

    /// A pit sown by hand (0 to 5 from the mover's left).
    pub fn board_sow(&mut self, pit: u8) -> bool {
        if !self.board_may_move() {
            self.push(Event::Refused);
            return false;
        }
        match self.game.play(pit) {
            Ok(sown) => {
                self.after(sown, false, None);
                true
            }
            Err(_) => {
                self.push(Event::Refused);
                false
            }
        }
    }

    /// What the model wrote: a pit.
    pub fn model_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let Some(side) = self.model_side() else {
            return Err("this game is between two people at the board; the model has no side in it. game_open starts one against you.".to_owned());
        };
        if self.game.is_over() {
            return Err("the game is over".to_owned());
        }
        if self.stopped {
            return Err("the game was stopped with no result. game_open starts another.".to_owned());
        }
        if self.game.turn() != side {
            return Err("it is not your turn: the person is to move. Call game_wait.".to_owned());
        }
        match self.game.play_text(text) {
            Ok(sown) => {
                let words = crate::live::sown_words(&sown, side);
                self.after(sown, true, reason);
                Ok(words)
            }
            Err(e) => {
                self.push(Event::Refused);
                let legal: Vec<String> = self.game.legal().iter().map(|p| (p + 1).to_string()).collect();
                Err(format!("{e}. You may sow from pits {}", legal.join(", ")))
            }
        }
    }

    /// What the model playing for the person wrote: a pit, sown from the person's side.
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.opponent == Opponent::Person {
            return Err("this game is between two people at the board; no one plays for the person in it.".to_owned());
        }
        if self.game.is_over() {
            return Err("the game is over".to_owned());
        }
        if self.stopped {
            return Err("the game was stopped with no result.".to_owned());
        }
        let side = self.person;
        if self.game.turn() != side {
            return Err("it is not your turn: your opponent is to move. Call game_wait.".to_owned());
        }
        match self.game.play_text(text) {
            Ok(sown) => {
                let words = crate::live::sown_words_by(&sown, side, "Your opponent");
                self.after_by(sown, false, true, reason);
                Ok(words)
            }
            Err(e) => {
                self.push(Event::Refused);
                let legal: Vec<String> = self.game.legal().iter().map(|p| (p + 1).to_string()).collect();
                Err(format!("{e}. You may sow from pits {}", legal.join(", ")))
            }
        }
    }

    pub fn new_game(&mut self, opponent: Opponent, person: Side, stones: u8) {
        if !self.finished() {
            self.autosave();
        }
        self.game = Game::new(stones);
        self.opponent = opponent;
        self.person = person;
        self.notes.clear();
        self.used = [Duration::ZERO; 2];
        self.thinking_since = Instant::now();
        self.stopped = false;
        self.takebacks = 0;
        self.started = SystemTime::now();
        self.push(Event::Started);
    }

    /// Takes back the person's last sowing, and everything the model did after it.
    pub fn take_back(&mut self) -> usize {
        // Not while a model plays for the person: the board is its until the seat is given back.
        if self.you.is_some() {
            return 0;
        }
        if self.stopped {
            return 0;
        }
        let mut undone = Vec::new();
        match self.opponent {
            Opponent::Person => {
                if let Some(s) = self.game.undo() {
                    undone.push(s);
                    self.notes.pop();
                }
            }
            Opponent::Model => {
                if !self.game.moves().iter().any(|m| m.side == self.person) {
                    return 0;
                }
                while let Some(s) = self.game.undo() {
                    self.notes.pop();
                    let mine = s.side == self.person;
                    undone.push(s);
                    if mine {
                        break;
                    }
                }
            }
        }
        let taken = undone.len();
        if taken > 0 {
            self.takebacks += 1;
            self.thinking_since = Instant::now();
            self.push(Event::TookBack(undone));
        }
        taken
    }

    pub fn resign(&mut self, side: Side) -> bool {
        if self.finished() || !self.game.resign(side) {
            return false;
        }
        let outcome = self.game.outcome().cloned().expect("just resigned");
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
        if self.game.is_over() {
            "finished"
        } else if self.stopped {
            "stopped"
        } else {
            "in progress"
        }
    }

    /// The last reason the model playing for the person gave.
    pub fn last_reason_for_you(&self) -> Option<&str> {
        self.notes.iter().rev().find(|n| n.for_you).and_then(|n| n.reason.as_deref())
    }

    pub fn last_reason(&self) -> Option<&str> {
        self.notes.iter().rev().find(|n| n.by_model).and_then(|n| n.reason.as_deref())
    }

    pub fn record(&self) -> Value {
        let who = |side: Side| match self.opponent {
            Opponent::Model if side != self.person => json!({
                "kind": "model",
                "name": self.model_name(),
                "model": self.model_id,
                "client": self.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
            }),
            _ if self.notes.iter().any(|n| n.for_you) => json!({"kind": "person", "name": "Person", "played_for_by": self.you_name()}),
            _ => json!({"kind": "person", "name": "Person"}),
        };
        let mut replay = Game::new(self.game.stones);
        let moves: Vec<Value> = self
            .game
            .moves()
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let note = self.notes.get(i);
                let before = board_json(replay.board());
                let _ = replay.play(m.pit);
                json!({
                    "ply": i + 1,
                    "side": m.side.name(),
                    "by": match note {
                        Some(n) if n.by_model => "model",
                        Some(n) if n.for_you => "model for you",
                        _ => "person",
                    },
                    "move": (m.pit + 1).to_string(),
                    "stones": m.path.len(),
                    "again": m.again,
                    "capture": m.capture.map(|(_, _, n)| n + 1),
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                    "board_before": before,
                })
            })
            .collect();
        let outcome = self.game.outcome();
        json!({
            "format": records::FORMAT,
            "game": "mancala",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {"first": who(Side::First), "second": who(Side::Second)},
            "stones": self.game.stones,
            "status": self.status_word(),
            "result": match outcome.map(Outcome::winner) {
                Some(Some(Side::First)) => "1-0",
                Some(Some(Side::Second)) => "0-1",
                Some(None) => "1/2-1/2",
                None => "*",
            },
            "ending": outcome.map(|o| match o {
                Outcome::Stores { first, second, .. } => format!("stores {first} to {second}"),
                Outcome::Resigned(side) => format!("{} resigned", side.name()),
            }),
            "winner": outcome.and_then(Outcome::winner).map(Side::name),
            "final_board": board_json(self.game.board()),
            "seconds_used": {
                "first": self.time_used(Side::First).as_secs_f32().round(),
                "second": self.time_used(Side::Second).as_secs_f32().round(),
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
        match (introduced, state.you.as_mut()) {
            (Some((n, v)), _) => state.you = Some(Client { name: n.to_owned(), version: v.to_owned(), last_seen: Instant::now() }),
            (None, Some(client)) => client.last_seen = Instant::now(),
            (None, None) if name.is_some() => state.you = Some(Client { name: "unknown".to_owned(), version: String::new(), last_seen: Instant::now() }),
            // A call that only says the model is still there seats no one.
            (None, None) => return,
        }
        if let Some(name) = name {
            state.you_label = Some(name.to_owned());
        }
        state.version += 1;
    }

    /// The person takes their seat back.
    pub fn you_leave(&self) {
        let mut state = self.lock();
        if state.you.is_some() || state.you_label.is_some() {
            state.you = None;
            state.you_label = None;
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
