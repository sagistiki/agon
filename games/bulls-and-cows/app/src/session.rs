//! The one live game of Bulls and Cows, shared by the window and the server. Agon holds both
//! codes: the person's never leaves it toward the model, the model's cannot change once set.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use bulls_core::{Answer, Code, Game, Outcome, Side};
use game_mcp::records::{self, Store};
use serde_json::{Value, json};

/// Something that happened, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Started,
    CodeSet(Side),
    /// The guess at this index of `game.guesses()` was made.
    Guessed { index: usize },
    Ended(Outcome),
    Stopped,
    Refused,
    Saved(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

pub struct State {
    pub game: Game,
    /// For each guess: the model's reason, or none.
    pub reasons: Vec<Option<String>>,
    /// For each guess: the seconds its side thought.
    pub seconds: Vec<f32>,
    /// For each guess: made by the model playing for the person.
    pub for_you: Vec<bool>,
    thinking_since: Instant,
    pub events: VecDeque<Event>,
    pub version: u64,
    pub client: Option<Client>,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person guesses, for its note.
    for_you_now: bool,
    pub model_label: Option<String>,
    pub model_id: Option<String>,
    pub stopped: bool,
    started: SystemTime,
    pub store: Option<Store>,
}

impl State {
    fn new() -> State {
        State {
            game: Game::new(4, Side::Person),
            reasons: Vec::new(),
            seconds: Vec::new(),
            for_you: Vec::new(),
            thinking_since: Instant::now(),
            events: VecDeque::new(),
            version: 0,
            client: None,
            you: None,
            for_you_now: false,
            model_label: None,
            model_id: None,
            stopped: false,
            started: SystemTime::now(),
            store: None,
        }
    }

    fn push(&mut self, event: Event) {
        self.events.push_back(event);
        while self.events.len() > 256 {
            self.events.pop_front();
        }
        self.version += 1;
    }

    /// A new game of codes of `n` digits; `first` guesses first.
    pub fn new_game(&mut self, n: usize, first: Side) {
        // A game replaced in the middle is kept: saved in progress, its codes still closed.
        if !self.finished() {
            self.autosave();
        }
        self.game = Game::new(n, first);
        self.reasons.clear();
        self.seconds.clear();
        self.for_you.clear();
        self.stopped = false;
        self.started = SystemTime::now();
        self.thinking_since = Instant::now();
        self.push(Event::Started);
    }

    pub fn finished(&self) -> bool {
        self.stopped || self.game.outcome().is_some()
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

    /// The model has something to do: choose its code, or guess.
    pub fn models_turn(&self) -> bool {
        !self.finished() && (!self.game.has_code(Side::Model) || self.game.turn() == Some(Side::Model))
    }

    /// When the starter has cracked it: the words for the person about the last guess.
    pub fn last_guess_words(&self) -> Option<String> {
        let model = self.model_name();
        self.game.last_guess().map(|side| match side {
            Side::Person => format!("{model} cracked your code: one last guess to draw"),
            Side::Model => format!("You cracked it: {model} has one last guess to draw"),
        })
    }

    /// The person writes their secret code.
    pub fn person_code(&mut self, text: &str) -> Result<(), String> {
        if self.finished() {
            return Err("The game is over.".into());
        }
        if self.you.is_some() {
            return Err(format!("{} is playing for you.", self.you_name()));
        }
        let code = Code::parse(text, self.game.n())?;
        self.game.set_code(Side::Person, code)?;
        self.thinking_since = Instant::now();
        self.push(Event::CodeSet(Side::Person));
        Ok(())
    }

    /// The person guesses the model's code.
    pub fn person_guess(&mut self, text: &str) -> Result<Answer, String> {
        if self.finished() {
            return Err("The game is over.".into());
        }
        if self.you.is_some() {
            return Err(format!("{} is playing for you.", self.you_name()));
        }
        if self.game.turn() != Some(Side::Person) {
            return Err("It is not your turn.".into());
        }
        let code = Code::parse(text, self.game.n())?;
        let answer = self.game.guess(Side::Person, code)?;
        self.after(None);
        Ok(answer)
    }

    fn after(&mut self, reason: Option<&str>) {
        // One line: the page has room for a reason, not for a list laid out down it.
        let one_line = |r: &str| r.split_whitespace().collect::<Vec<_>>().join(" ");
        self.reasons.push(reason.map(one_line).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect()));
        self.seconds.push(self.thinking_since.elapsed().as_secs_f32());
        self.for_you.push(self.for_you_now);
        self.thinking_since = Instant::now();
        let index = self.game.guesses().len() - 1;
        self.push(Event::Guessed { index });
        if let Some(outcome) = self.game.outcome() {
            self.push(Event::Ended(outcome));
            self.autosave();
        }
    }

    /// The model's move: `code 4721` once, first; then `guess 5630`. A bare `4721` is whichever
    /// the moment calls for.
    pub fn model_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.stopped {
            return Err("The game was stopped with no result. game_open starts another.".into());
        }
        if self.game.outcome().is_some() {
            return Err("The game is over.".into());
        }
        let n = self.game.n();
        let lower = text.trim().to_ascii_lowercase();
        let (verb, rest) = match lower.split_once(char::is_whitespace) {
            Some((verb, rest)) if verb == "code" || verb == "guess" => (verb, rest.trim()),
            _ if lower.starts_with("code") => ("code", lower[4..].trim()),
            _ if lower.starts_with("guess") => ("guess", lower[5..].trim()),
            _ if !self.game.has_code(Side::Model) => ("code", lower.as_str()),
            _ => ("guess", lower.as_str()),
        };
        let refused = |state: &mut State, why: String| {
            state.push(Event::Refused);
            Err(why)
        };
        match verb {
            "code" => {
                if self.game.has_code(Side::Model) {
                    return refused(self, "Your code was already chosen; it cannot change. Guess with 'guess 1234'.".into());
                }
                let code = match Code::parse(rest, n) {
                    Ok(code) => code,
                    Err(e) => return refused(self, format!("{e}. Choose it as 'code' and {n} different digits.")),
                };
                let shown = code.to_string();
                self.game.set_code(Side::Model, code)?;
                self.thinking_since = Instant::now();
                self.push(Event::CodeSet(Side::Model));
                // The hub writes "Played {this}.": it ends bare.
                Ok(format!(
                    "Your code is {shown}. The person cannot see it, and it cannot change{}",
                    if self.game.has_code(Side::Person) { "" } else { ". The person is still writing theirs" }
                ))
            }
            _ => {
                if !self.game.has_code(Side::Model) {
                    return refused(self, format!("Choose your secret code first: 'code' and {n} different digits, as code 4721."));
                }
                if !self.game.has_code(Side::Person) {
                    return refused(self, "The person has not written their code yet. Call game_wait.".into());
                }
                if self.game.turn() != Some(Side::Model) {
                    return refused(self, "It is not your turn: the person is guessing. Call game_wait.".into());
                }
                let guess = match Code::parse(rest, n) {
                    Ok(guess) => guess,
                    Err(e) => return refused(self, format!("{e}. Guess as 'guess' and {n} different digits.")),
                };
                let shown = guess.to_string();
                let answer = self.game.guess(Side::Model, guess)?;
                self.after(reason);
                Ok(format!("{shown}: {answer}"))
            }
        }
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote: the person's code (`code 6318`), once and
    /// first, while it is not written yet; then the person's guesses (`guess 5630`). A bare
    /// `6318` is whichever the moment calls for.
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.stopped {
            return Err("The game was stopped with no result.".into());
        }
        if self.game.outcome().is_some() {
            return Err("The game is over.".into());
        }
        let n = self.game.n();
        let lower = text.trim().to_ascii_lowercase();
        let (verb, rest) = match lower.split_once(char::is_whitespace) {
            Some((verb, rest)) if verb == "code" || verb == "guess" => (verb, rest.trim()),
            _ if lower.starts_with("code") => ("code", lower[4..].trim()),
            _ if lower.starts_with("guess") => ("guess", lower[5..].trim()),
            _ if !self.game.has_code(Side::Person) => ("code", lower.as_str()),
            _ => ("guess", lower.as_str()),
        };
        let refused = |state: &mut State, why: String| {
            state.push(Event::Refused);
            Err(why)
        };
        match verb {
            "code" => {
                if self.game.has_code(Side::Person) {
                    return refused(self, "Your code was already chosen; it cannot change. Guess with 'guess 1234'.".into());
                }
                let code = match Code::parse(rest, n) {
                    Ok(code) => code,
                    Err(e) => return refused(self, format!("{e}. Choose it as 'code' and {n} different digits.")),
                };
                let shown = code.to_string();
                self.game.set_code(Side::Person, code)?;
                self.thinking_since = Instant::now();
                self.push(Event::CodeSet(Side::Person));
                // The hub writes "Played {this}.": it ends bare.
                Ok(format!(
                    "Your code is {shown}. Your opponent cannot see it, and it cannot change{}",
                    if self.game.has_code(Side::Model) { "" } else { ". Your opponent is still choosing theirs" }
                ))
            }
            _ => {
                if !self.game.has_code(Side::Person) {
                    return refused(self, format!("Choose your secret code first: 'code' and {n} different digits, as code 4721."));
                }
                if !self.game.has_code(Side::Model) {
                    return refused(self, "Your opponent has not chosen its code yet. Call game_wait.".into());
                }
                if self.game.turn() != Some(Side::Person) {
                    return refused(self, "It is not your turn: your opponent is guessing. Call game_wait.".into());
                }
                let guess = match Code::parse(rest, n) {
                    Ok(guess) => guess,
                    Err(e) => return refused(self, format!("{e}. Guess as 'guess' and {n} different digits.")),
                };
                let shown = guess.to_string();
                let answer = self.game.guess(Side::Person, guess)?;
                self.for_you_now = true;
                self.after(reason);
                self.for_you_now = false;
                Ok(format!("{shown}: {answer}"))
            }
        }
    }

    pub fn resign(&mut self, side: Side) -> bool {
        if self.finished() {
            return false;
        }
        self.game.resign(side);
        self.push(Event::Ended(Outcome::Resigned(side)));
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

    /// The record. The codes are in it only once the game is over: until then not even a saved
    /// or analysed record holds the person's code.
    pub fn record(&self) -> Value {
        let over = self.finished();
        let code = |side: Side| if over { self.game.code(side).map(ToString::to_string) } else { None };
        let side_name = |side: Side| match side {
            Side::Person => "person",
            Side::Model => "model",
        };
        let moves: Vec<Value> = self
            .game
            .guesses()
            .iter()
            .enumerate()
            .map(|(i, g)| {
                json!({
                    "ply": i + 1,
                    "by": if self.for_you.get(i).copied().unwrap_or(false) { "model for you" } else { side_name(g.side) },
                    "move": format!("guess {}", g.code),
                    "bulls": g.answer.bulls,
                    "cows": g.answer.cows,
                    "seconds": self.seconds.get(i).map(|s| (f64::from(*s) * 10.0).round() / 10.0),
                    "reason": self.reasons.get(i).cloned().flatten(),
                })
            })
            .collect();
        let outcome = self.game.outcome();
        json!({
            "format": records::FORMAT,
            "game": "bulls_and_cows",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {
                "person": if self.for_you.contains(&true) {
                    json!({"kind": "person", "name": "Person", "played_for_by": self.you_name()})
                } else {
                    json!({"kind": "person", "name": "Person"})
                },
                "model": {
                    "kind": "model",
                    "name": self.model_name(),
                    "model": self.model_id,
                    "client": self.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
                },
            },
            "digits": self.game.n(),
            "first": side_name(self.game.first()),
            "status": self.status_word(),
            "result": match outcome {
                Some(Outcome::Won(Side::Person)) | Some(Outcome::Resigned(Side::Model)) => "1-0",
                Some(Outcome::Won(Side::Model)) | Some(Outcome::Resigned(Side::Person)) => "0-1",
                Some(Outcome::Draw) => "1/2-1/2",
                None => "*",
            },
            "winner": match outcome {
                Some(Outcome::Won(side)) => Some(side_name(side)),
                Some(Outcome::Resigned(side)) => Some(side_name(side.other())),
                _ => None,
            },
            "ending": outcome.map(|o| match o {
                Outcome::Won(side) => format!("{} cracked the code", side_name(side)),
                Outcome::Draw => "a draw".to_owned(),
                Outcome::Resigned(side) => format!("{} resigned", side_name(side)),
            }),
            "codes": {"person": code(Side::Person), "model": code(Side::Model)},
            "moves": moves,
            "analysis": null,
        })
    }

    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.game.guesses().is_empty()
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
