//! The one live game of sea battle, shared by the window and the server. The person plays
//! against a model: each hides a fleet, and neither sees the other's.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use game_mcp::records::{self, Store};
use sea_battle_core::{Fleet, Game, Outcome, Ship, ShotResult, Side, Square, Waters};
use serde_json::{Value, json};

/// Something that happened, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Shot {
        side: Side,
        at: Square,
        result: ShotResult,
        by_model: bool,
    },
    Refused,
    Started,
    /// The person's fleet is laid out and the shooting may begin.
    Ready,
    /// The model's fleet is laid out: its own, or at random.
    ModelReady,
    Ended(Outcome),
    Stopped,
    Saved(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

/// What is kept about a shot beside the shot itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShotNote {
    pub seconds: f32,
    pub reason: Option<String>,
    pub by_model: bool,
    /// Fired by the model playing for the person.
    pub for_you: bool,
}

pub struct State {
    pub game: Game,
    /// The side the person plays; the model plays the other.
    pub person: Side,
    pub version: u64,
    pub events: VecDeque<Event>,
    /// One note for each shot.
    pub notes: Vec<ShotNote>,
    thinking_since: Instant,
    used: [Duration; 2],
    pub client: Option<Client>,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person shoots, for its note.
    for_you_now: bool,
    pub stopped: bool,
    /// The name the model goes by at the board.
    pub model_label: Option<String>,
    /// The model it said it is, for the record.
    pub model_id: Option<String>,
    started: SystemTime,
    pub store: Option<Store>,
    /// The view the window was asked to show (a test hook).
    pub want_three_d: Option<bool>,
    /// How the model's fleet came to lie where it does: "own" or "random", once laid out.
    pub model_laid_out: Option<&'static str>,
    /// What the model said as it laid its fleet out.
    pub model_fleet_reason: Option<String>,
    /// How the model playing for the person laid the person's fleet out: "own", "random", or
    /// "kept" (its first shot kept the layout there was); none when the person laid it out.
    pub for_you_laid_out: Option<&'static str>,
    /// What the model playing for the person said as it laid the fleet out.
    pub for_you_fleet_reason: Option<String>,
}

fn seed_now() -> u64 {
    game_luck::fresh_seed()
        ^ 0xD6E8_FEB8_6659_FD93
}

/// A fleet as a list: "carrier a1-e1, battleship c3-c6, ...".
pub fn fleet_line(waters: &Waters) -> String {
    waters
        .ships
        .iter()
        .map(|ship| {
            let squares = ship.squares();
            let (a, b) = (squares[0], squares[squares.len() - 1]);
            if a == b {
                format!("{} {a}", ship.kind.name())
            } else {
                format!("{} {a}-{b}", ship.kind.name())
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn ship_json(ship: &Ship) -> Value {
    json!({
        "ship": ship.kind.name(),
        "length": ship.kind.len(),
        "squares": ship.squares().iter().map(ToString::to_string).collect::<Vec<_>>(),
    })
}

impl State {
    fn new() -> State {
        let game = Game::new(Fleet::Classic, seed_now());
        State {
            game,
            person: Side::One,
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
            started: SystemTime::now(),
            store: None,
            want_three_d: None,
            model_laid_out: None,
            model_fleet_reason: None,
            for_you_laid_out: None,
            for_you_fleet_reason: None,
        }
    }

    fn push(&mut self, event: Event) {
        self.events.push_back(event);
        while self.events.len() > 96 {
            self.events.pop_front();
        }
        self.version += 1;
    }

    pub fn model_side(&self) -> Side {
        self.person.other()
    }

    pub fn finished(&self) -> bool {
        self.stopped || self.game.is_over()
    }

    /// The person is laying out their fleet.
    pub fn placing(&self) -> bool {
        !self.finished() && !self.game.is_ready(self.person)
    }

    /// Whether the person may shoot now (laying out still counts: the first shot ends it). Not
    /// while a model plays for them.
    pub fn person_may_shoot(&self) -> bool {
        !self.finished() && self.game.turn() == self.person && self.model_ready() && self.you.is_none()
    }

    /// The model's fleet is laid out.
    pub fn model_ready(&self) -> bool {
        self.game.is_ready(self.model_side())
    }

    pub fn model_present(&self) -> bool {
        self.client
            .as_ref()
            .is_some_and(|c| c.last_seen.elapsed() < Duration::from_secs(600))
    }

    pub fn model_name(&self) -> String {
        if let Some(label) = &self.model_label {
            return label.clone();
        }
        match &self.client {
            Some(client)
                if !client.name.to_ascii_lowercase().contains("claude") && client.name != "unknown" =>
            {
                let name = client.name.replace(['-', '_'], " ");
                let mut chars = name.chars();
                chars
                    .next()
                    .map_or("Claude".to_owned(), |f| f.to_uppercase().collect::<String>() + chars.as_str())
            }
            _ => "Claude".to_owned(),
        }
    }

    pub fn time_used(&self, side: Side) -> Duration {
        let running = if self.game.turn() == side && !self.finished() && self.game.both_ready() {
            self.thinking_since.elapsed()
        } else {
            Duration::ZERO
        };
        self.used[side as usize] + running
    }

    /// The person's fleet is laid out: the shooting may begin.
    pub fn ready(&mut self) -> bool {
        if !self.placing() || self.you.is_some() {
            return false;
        }
        self.settle_person_fleet();
        true
    }

    fn settle_person_fleet(&mut self) {
        self.game.set_ready(self.person);
        self.thinking_since = Instant::now();
        self.push(Event::Ready);
    }

    /// Lays the person's fleet out at random again.
    pub fn shuffle(&mut self) -> bool {
        if !self.placing() || self.you.is_some() || !self.game.shuffle(self.person, seed_now()) {
            return false;
        }
        self.version += 1;
        true
    }

    /// Moves one of the person's ships while laying out.
    pub fn move_ship(&mut self, index: usize, to: Ship) -> bool {
        if !self.placing() || self.you.is_some() {
            return false;
        }
        let person = self.person;
        let moved = self
            .game
            .waters_mut(person)
            .is_some_and(|w| w.move_ship(index, to));
        if moved {
            self.version += 1;
        }
        moved
    }

    fn after(&mut self, side: Side, at: Square, result: ShotResult, by_model: bool, reason: Option<&str>) {
        let thought = self.thinking_since.elapsed();
        self.used[side as usize] += thought;
        self.thinking_since = Instant::now();
        self.notes.push(ShotNote {
            seconds: thought.as_secs_f32(),
            reason: reason
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .map(|r| r.chars().take(600).collect()),
            by_model,
            for_you: self.for_you_now,
        });
        self.push(Event::Shot {
            side,
            at,
            result,
            by_model,
        });
        if let Some(outcome) = self.game.outcome() {
            self.push(Event::Ended(outcome));
            self.autosave();
        }
    }

    /// A shot by the person, from the board. Their first shot ends their laying out. Refused
    /// while a model plays for them.
    pub fn person_shoots(&mut self, at: Square) -> bool {
        if self.you.is_some() {
            self.push(Event::Refused);
            return false;
        }
        if self.placing() && self.game.turn() == self.person {
            self.ready();
        }
        let person = self.person;
        match self.game.shoot(person, at) {
            Ok(result) => {
                self.after(person, at, result, false, None);
                true
            }
            Err(_) => {
                self.push(Event::Refused);
                false
            }
        }
    }

    /// What the model wrote: one square, or its fleet (`fleet a1-a5, ...` or `fleet random`).
    pub fn model_shoots(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let trimmed = text.trim();
        if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("fleet") {
            return self.model_lays_out(trimmed[5..].trim(), reason);
        }
        let side = self.model_side();
        if let Some(outcome) = self.game.outcome() {
            return Err(format!("the game is over: {}", crate::live::outcome_words(self, outcome)));
        }
        if self.stopped {
            return Err("the game was stopped with no result. game_open starts another.".to_owned());
        }
        if self.placing() {
            return Err("the person is still laying out their fleet. Call game_wait.".to_owned());
        }
        if !self.model_ready() {
            if self.game.turn() != side {
                return Err(format!(
                    "lay out your fleet first: {}. The person shoots first, once it is laid out.",
                    crate::live::fleet_how(self.game.fleet())
                ));
            }
            // Its first shot keeps the layout it was given, if the shot can be read.
            if Square::parse(text).is_none() {
                self.push(Event::Refused);
                return Err(sea_battle_core::ShotError::Unreadable(text.trim().to_owned()).to_string());
            }
            self.settle_model_fleet("random", None);
        }
        if self.game.turn() != side {
            return Err("it is not your turn: the person is shooting. Call game_wait.".to_owned());
        }
        match self.game.shoot_text(side, text) {
            Ok((at, result)) => {
                self.after(side, at, result, true, reason);
                Ok(crate::live::result_words(self, side, at, result))
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(e.to_string())
            }
        }
    }

    /// The model lays out its fleet: spans for its ships, or `random`. Final once laid out.
    fn model_lays_out(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if let Some(outcome) = self.game.outcome() {
            return Err(format!("the game is over: {}", crate::live::outcome_words(self, outcome)));
        }
        if self.stopped {
            return Err("the game was stopped with no result. game_open starts another.".to_owned());
        }
        if self.model_ready() {
            return Err("your fleet is laid out already; it stays where it is for this game.".to_owned());
        }
        let side = self.model_side();
        let fleet = self.game.fleet();
        let how = if text.eq_ignore_ascii_case("random") {
            self.game.shuffle(side, seed_now());
            "random"
        } else {
            let waters = Waters::read(fleet, text).map_err(|why| {
                self.push(Event::Refused);
                format!("{why}. {}", crate::live::fleet_how(fleet))
            })?;
            if !self.game.place(side, waters) {
                return Err("your fleet can no longer be laid out.".to_owned());
            }
            "own"
        };
        self.settle_model_fleet(how, reason);
        let me = self.game.waters(side);
        let ships = me.ships.iter().map(|s| format!("{} at {}", s.kind.name(), crate::live::span(s))).collect::<Vec<_>>().join(", ");
        // The hub writes "Played {this}.": it reads on from "Played" and ends bare.
        let next = if self.placing() {
            "The person is still laying out theirs: call game_wait"
        } else if self.game.turn() == side {
            "You shoot first: send a square of their waters, like e5"
        } else {
            "The person shoots first: call game_wait"
        };
        let laid = if how == "random" { ", laid out at random" } else { "" };
        Ok(format!("your fleet{laid} ({ships}). {next}"))
    }

    fn settle_model_fleet(&mut self, how: &'static str, reason: Option<&str>) {
        let side = self.model_side();
        self.game.set_ready(side);
        self.model_laid_out = Some(how);
        self.model_fleet_reason = reason
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .map(|r| r.chars().take(600).collect());
        if !self.placing() {
            self.thinking_since = Instant::now();
        }
        self.push(Event::ModelReady);
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote: one square, or the person's fleet while it
    /// is not laid out yet (`fleet a1-a5, ...` or `fleet random`).
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let trimmed = text.trim();
        if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("fleet") {
            return self.you_lay_out(trimmed[5..].trim(), reason);
        }
        let side = self.person;
        if let Some(outcome) = self.game.outcome() {
            return Err(format!("the game is over: {}", self.outcome_for_you(outcome)));
        }
        if self.stopped {
            return Err("the game was stopped with no result.".to_owned());
        }
        if self.placing() && (self.game.turn() != side || !self.model_ready()) {
            return Err(format!("lay out your fleet first: {}", crate::live::fleet_how(self.game.fleet())));
        }
        if !self.model_ready() {
            return Err("your opponent is still laying out its fleet. Call game_wait.".to_owned());
        }
        if self.placing() {
            // The first shot keeps the layout there is, if the shot can be read.
            if Square::parse(text).is_none() {
                self.push(Event::Refused);
                return Err(sea_battle_core::ShotError::Unreadable(text.trim().to_owned()).to_string());
            }
            self.for_you_laid_out = Some("kept");
            self.settle_person_fleet();
        }
        if self.game.turn() != side {
            return Err("it is not your turn: your opponent is shooting. Call game_wait.".to_owned());
        }
        match self.game.shoot_text(side, text) {
            Ok((at, result)) => {
                self.for_you_now = true;
                self.after(side, at, result, false, reason);
                self.for_you_now = false;
                Ok(game_mcp::seat::reword(&crate::live::result_words(self, side, at, result)))
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(e.to_string())
            }
        }
    }

    /// How the game ended, in words for the model playing for the person.
    fn outcome_for_you(&self, outcome: sea_battle_core::Outcome) -> String {
        game_mcp::seat::reword(&crate::live::outcome_from(self, outcome, self.person))
    }

    /// The model playing for the person lays the person's fleet out: spans for its ships, or
    /// `random`. Final once laid out.
    fn you_lay_out(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if let Some(outcome) = self.game.outcome() {
            return Err(format!("the game is over: {}", self.outcome_for_you(outcome)));
        }
        if self.stopped {
            return Err("the game was stopped with no result.".to_owned());
        }
        if !self.placing() {
            return Err("your fleet is laid out already; it stays where it is for this game.".to_owned());
        }
        let side = self.person;
        let fleet = self.game.fleet();
        let how = if text.eq_ignore_ascii_case("random") {
            self.game.shuffle(side, seed_now());
            "random"
        } else {
            let waters = Waters::read(fleet, text).map_err(|why| {
                self.push(Event::Refused);
                format!("{why}. {}", crate::live::fleet_how(fleet))
            })?;
            if !self.game.place(side, waters) {
                return Err("your fleet can no longer be laid out.".to_owned());
            }
            "own"
        };
        self.for_you_laid_out = Some(how);
        self.for_you_fleet_reason = reason.map(str::trim).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect());
        self.settle_person_fleet();
        let me = self.game.waters(side);
        let ships = me.ships.iter().map(|s| format!("{} at {}", s.kind.name(), crate::live::span(s))).collect::<Vec<_>>().join(", ");
        // The hub writes "Played {this}.": it reads on from "Played" and ends bare.
        let next = if !self.model_ready() {
            "Your opponent is still laying out theirs: call game_wait"
        } else if self.game.turn() == side {
            "You shoot first: send a square of their waters, like e5"
        } else {
            "Your opponent shoots first: call game_wait"
        };
        let laid = if how == "random" { ", laid out at random" } else { "" };
        Ok(format!("your fleet{laid} ({ships}). {next}"))
    }

    /// A new game: both fleets laid out afresh; the person lays theirs out before shooting.
    pub fn new_game(&mut self, person: Side, fleet: Fleet, first: Side, seed: u64) {
        if !self.finished() {
            self.autosave();
        }
        let mut game = Game::new(fleet, seed);
        game.set_first(first);
        self.game = game;
        self.model_laid_out = None;
        self.model_fleet_reason = None;
        self.for_you_laid_out = None;
        self.for_you_fleet_reason = None;
        self.person = person;
        self.notes.clear();
        self.used = [Duration::ZERO; 2];
        self.thinking_since = Instant::now();
        self.stopped = false;
        self.started = SystemTime::now();
        self.push(Event::Started);
    }

    pub fn resign(&mut self, side: Side) -> bool {
        if self.finished() || !self.game.resign(side) {
            return false;
        }
        let outcome = self.game.outcome().expect("just resigned");
        self.push(Event::Ended(outcome));
        self.autosave();
        true
    }

    /// Stops the game in the middle with no result.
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

    /// The model's reason for its last shot, when it gave one.
    pub fn last_reason(&self) -> Option<&str> {
        self.notes
            .iter()
            .rev()
            .find(|n| n.by_model)
            .and_then(|n| n.reason.as_deref())
    }

    /// The whole game as a record, both fleets shown.
    pub fn record(&self) -> Value {
        let model = self.model_side();
        let who = |side: Side| {
            if side == model {
                json!({
                    "kind": "model",
                    "name": self.model_name(),
                    "model": self.model_id,
                    "client": self.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
                })
            } else if self.notes.iter().any(|n| n.for_you) || self.for_you_laid_out.is_some() {
                json!({"kind": "person", "name": "Person", "played_for_by": self.you_name()})
            } else {
                json!({"kind": "person", "name": "Person"})
            }
        };
        let label = |side: Side| if side == model { "model" } else { "person" };
        let shots: Vec<Value> = self
            .game
            .shots()
            .iter()
            .enumerate()
            .map(|(i, shot)| {
                let note = self.notes.get(i);
                let target = self.game.waters(shot.side.other());
                json!({
                    "ply": i + 1,
                    "by": if note.is_some_and(|n| n.for_you) { "model for you" } else { label(shot.side) },
                    "move": shot.at.to_string(),
                    "result": match shot.result {
                        ShotResult::Miss => "miss",
                        ShotResult::Hit => "hit",
                        ShotResult::Sunk(_) => "sunk",
                    },
                    "sunk": match shot.result {
                        ShotResult::Sunk(i) => Some(target.ships[i].kind.name()),
                        _ => None,
                    },
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                    "open_squares": shot.open,
                })
            })
            .collect();
        let stats = |side: Side| {
            let mine: Vec<_> = self.game.shots().iter().filter(|s| s.side == side).collect();
            let hits = mine.iter().filter(|s| s.result.is_hit()).count();
            json!({"shots": mine.len(), "hits": hits})
        };
        let outcome = self.game.outcome();
        json!({
            "format": records::FORMAT,
            "game": "sea_battle",
            "fleet": self.game.fleet().name(),
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {"person": who(self.person), "model": who(model)},
            "first": label(self.game.first()),
            "status": self.status_word(),
            "result": match outcome {
                Some(o) if o.winner == self.person => "person",
                Some(_) => "model",
                None => "*",
            },
            "ending": outcome.map(|o| crate::live::outcome_words(self, o)),
            "winner": outcome.map(|o| label(o.winner)),
            "seed": self.game.seed(),
            "laid_out": {
                "model": self.model_laid_out,
                "model_reason": self.model_fleet_reason,
                "for_you": self.for_you_laid_out,
                "for_you_reason": self.for_you_fleet_reason,
            },
            "fleets": {
                "person": self.game.waters(self.person).ships.iter().map(ship_json).collect::<Vec<_>>(),
                "model": self.game.waters(model).ships.iter().map(ship_json).collect::<Vec<_>>(),
            },
            "stats": {"person": stats(self.person), "model": stats(model)},
            "seconds_used": {
                "person": self.time_used(self.person).as_secs_f32().round(),
                "model": self.time_used(model).as_secs_f32().round(),
            },
            "moves": shots,
            "analysis": null,
        })
    }

    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.game.shots().is_empty()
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
            shared: Arc::new(Shared {
                state: Mutex::new(State::new()),
                changed: Condvar::new(),
                repaint: Mutex::new(None),
            }),
        }
    }

    pub fn lock(&self) -> Guard<'_> {
        let guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        Guard {
            version: guard.version,
            guard: Some(guard),
            shared: &self.shared,
        }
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
            guard = self
                .shared
                .changed
                .wait_timeout(guard, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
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
                state.client = Some(Client {
                    name: name.to_owned(),
                    version: version.to_owned(),
                    last_seen: Instant::now(),
                });
            }
            (None, Some(client)) => client.last_seen = Instant::now(),
            (None, None) => {
                state.client = Some(Client {
                    name: "unknown".to_owned(),
                    version: String::new(),
                    last_seen: Instant::now(),
                });
            }
        }
        if !was_present || introduced.is_some() {
            state.version += 1;
        }
    }
}
