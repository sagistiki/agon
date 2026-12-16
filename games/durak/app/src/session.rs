//! The one live game of durak, shared by the window and the server. The person sits at the
//! bottom of the table, seat 0; one to three models sit clockwise from their left, seats 1 to 3,
//! each its own client. The program deals.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use durak_core::{Card, Move, Table, TableHappening, TableOutcome, Variant};
use game_mcp::records::{self, Store};
use serde_json::{Map, Value, json};

/// The person's seat: the bottom of the table.
pub const PERSON: usize = 0;

/// How long a model may say nothing and still count as sitting there.
const PRESENT: Duration = Duration::from_secs(600);

/// Something that happened, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Table { happening: TableHappening, by_model: bool },
    Refused,
    Started,
    Stopped,
    Saved(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

/// A model's seat at the table: who sits there, and what it has seen since its last move.
#[derive(Clone, Debug, Default)]
pub struct ModelSeat {
    pub client: Option<Client>,
    /// The name it gave itself at the board.
    pub label: Option<String>,
    /// Its model's name, when it said, for the record.
    pub model_id: Option<String>,
    /// What happened since its last move, in words: its eyes on the table between turns.
    /// Cleared when it moves; nothing older is kept for it.
    pub seen: Vec<String>,
    /// The MCP session sitting here, when its client has one.
    pub session: Option<String>,
}

impl ModelSeat {
    /// A model has heard from this seat within the last ten minutes.
    pub fn present(&self) -> bool {
        self.client.as_ref().is_some_and(|c| c.last_seen.elapsed() < PRESENT)
    }

    /// The name it goes by, before any number telling two of a name apart.
    fn own_name(&self) -> Option<String> {
        if let Some(label) = &self.label {
            return Some(label.clone());
        }
        let client = self.client.as_ref()?;
        if client.name.to_ascii_lowercase().contains("claude") || client.name == "unknown" {
            return Some("Claude".to_owned());
        }
        let name = client.name.replace(['-', '_'], " ");
        let mut chars = name.chars();
        Some(chars.next().map_or("Claude".to_owned(), |f| f.to_uppercase().collect::<String>() + chars.as_str()))
    }
}

/// What is kept about a move beside the move itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub seconds: f32,
    pub reason: Option<String>,
    pub by_model: bool,
    /// Made by the model playing for the person.
    pub for_you: bool,
    /// The seat that made it.
    pub seat: usize,
    /// The seat a pass went to.
    pub passed_to: Option<usize>,
}

pub struct State {
    pub game: Table,
    pub version: u64,
    pub events: VecDeque<Event>,
    /// One note for every move made by a player (not the ones the table made by itself).
    pub notes: Vec<Note>,
    thinking_since: Instant,
    /// The models' seats, table seats 1, 2 and 3 in order: one at two players, three at four.
    pub models: Vec<ModelSeat>,
    /// Who sits at the first model seat (`models[0]`, across from the person at two players),
    /// kept in step with it for callers that know a single model.
    pub client: Option<Client>,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person moves, for its note.
    for_you_now: bool,
    pub stopped: bool,
    started: SystemTime,
    pub store: Option<Store>,
    pub want_three_d: Option<bool>,
    /// What the person's seat has seen since its last move, for a model playing for them.
    /// Cleared when the person's side moves.
    pub seen_for_you: Vec<String>,
    /// Who each MCP session said it is when it connected, for the seat it takes later.
    introduced: HashMap<String, (String, String)>,
    /// The sessions whose seats went when the person dealt a smaller table.
    unseated: Vec<String>,
}

fn seed_now() -> u64 {
    game_luck::fresh_seed() ^ 0x5A5A_A5A5_0BAD_F00D
}

pub fn cards_text(cards: &[Card]) -> String {
    cards.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

/// A number of players as a word: "two", "three", "four".
pub fn count_word(n: usize) -> &'static str {
    match n {
        2 => "two",
        3 => "three",
        _ => "four",
    }
}

/// The key a seat goes by in the record: "person" and "model" at two players; at three or four,
/// "person" and where each model sits from the person: "left", "across", "right".
pub fn seat_key(players: usize, seat: usize) -> &'static str {
    match (players, seat) {
        (_, PERSON) => "person",
        (2, _) => "model",
        (_, 1) => "left",
        (4, 2) => "across",
        _ => "right",
    }
}

impl State {
    fn new() -> State {
        State {
            game: Table::new(Variant::ThrowIn, 2, seed_now()).0,
            version: 0,
            events: VecDeque::new(),
            notes: Vec::new(),
            thinking_since: Instant::now(),
            models: vec![ModelSeat::default()],
            client: None,
            you: None,
            for_you_now: false,
            stopped: false,
            started: SystemTime::now(),
            store: None,
            want_three_d: None,
            seen_for_you: Vec::new(),
            introduced: HashMap::new(),
            unseated: Vec::new(),
        }
    }

    fn push(&mut self, event: Event) {
        self.events.push_back(event);
        while self.events.len() > 512 {
            self.events.pop_front();
        }
        self.version += 1;
    }

    /// How many sit at the table: the person and the model seats.
    pub fn players(&self) -> usize {
        self.game.players()
    }

    /// The table seat of the first model: across from the person at two players, on their left
    /// at three or four.
    pub fn model_side(&self) -> usize {
        1
    }

    pub fn finished(&self) -> bool {
        self.stopped || self.game.is_over()
    }

    /// The seat to move, if anyone's.
    pub fn to_move(&self) -> Option<usize> {
        if self.stopped { None } else { self.game.to_move() }
    }

    /// Whether the person may move at the table now: their turn, and no model playing for them.
    pub fn person_may_move(&self) -> bool {
        self.to_move() == Some(PERSON) && self.you.is_none()
    }

    /// Whether the first model is there.
    pub fn model_present(&self) -> bool {
        self.models.first().is_some_and(ModelSeat::present)
    }

    /// The first model's name.
    pub fn model_name(&self) -> String {
        self.model_name_at(0)
    }

    /// The name of the model at model seat `model` (table seat `model + 1`): the name it gave,
    /// or its client's, numbered when an earlier seat goes by the same. A seat no model has sat
    /// at is "Claude" at two players, as ever, and "Seat <n>" at three or four.
    pub fn model_name_at(&self, model: usize) -> String {
        let Some(seat) = self.models.get(model) else { return format!("Seat {}", model + 1) };
        let Some(own) = seat.own_name() else {
            return if self.players() == 2 { "Claude".to_owned() } else { format!("Seat {}", model + 1) };
        };
        let before = self.models[..model].iter().filter(|m| m.own_name().as_deref() == Some(own.as_str())).count();
        if before == 0 { own } else { format!("{own} {}", before + 1) }
    }

    /// What a seat is called in words for a model: "the person", or the model's name.
    pub fn seat_name(&self, seat: usize) -> String {
        if seat == PERSON { "the person".to_owned() } else { self.model_name_at(seat - 1) }
    }

    /// A model seat no one sits at, else one whose model has been away for ten minutes.
    pub fn free_seat(&self) -> Option<usize> {
        self.models.iter().position(|m| m.client.is_none()).or_else(|| self.models.iter().position(|m| !m.present()))
    }

    /// Brings `client` in step with the first model seat.
    fn mirror(&mut self) {
        self.client = self.models.first().and_then(|m| m.client.clone());
    }

    /// A model at `model` said who it is, or is still there. The introduction its own session
    /// made when it connected counts over the one given.
    pub fn seat_seen(&mut self, model: usize, introduced: Option<(&str, &str)>) {
        let session = game_mcp::client::current();
        let own = session.as_ref().and_then(|s| self.introduced.get(s).cloned());
        let Some(seat) = self.models.get_mut(model) else { return };
        let was_present = seat.present();
        let introduced = own.as_ref().map(|(n, v)| (n.as_str(), v.as_str())).or(introduced);
        match (introduced, seat.client.as_mut()) {
            (Some((name, version)), _) => {
                seat.client = Some(Client { name: name.to_owned(), version: version.to_owned(), last_seen: Instant::now() });
            }
            (None, Some(client)) => client.last_seen = Instant::now(),
            (None, None) => {
                seat.client = Some(Client { name: "unknown".to_owned(), version: String::new(), last_seen: Instant::now() });
            }
        }
        if seat.session.is_none() {
            seat.session = session;
        }
        let changed = !was_present || introduced.is_some();
        self.mirror();
        if changed {
            self.version += 1;
        }
    }

    /// A client said who it is when it connected: kept for the seat its session takes.
    pub fn introduce(&mut self, session: &str, name: &str, version: &str) {
        self.introduced.insert(session.to_owned(), (name.to_owned(), version.to_owned()));
        while self.introduced.len() > 64 {
            let Some(any) = self.introduced.keys().next().cloned() else { break };
            self.introduced.remove(&any);
        }
    }

    /// The model seat of the session answering now, if it sits at this table.
    pub fn session_seat(&self) -> Option<usize> {
        let session = game_mcp::client::current()?;
        self.models.iter().position(|m| m.session.as_deref() == Some(session.as_str()))
    }

    /// Whether the session answering now lost its seat when the person dealt a smaller table.
    pub fn unseated_here(&self) -> bool {
        game_mcp::client::current().is_some_and(|s| self.unseated.contains(&s))
    }

    /// A model takes `model`'s seat: the session answering now, with the name and model it gave.
    /// A session sits at one seat only.
    pub fn sit(&mut self, model: usize, name: Option<String>, model_id: Option<String>) {
        let session = game_mcp::client::current();
        if let Some(here) = &session {
            self.unseated.retain(|s| s != here);
            for (k, other) in self.models.iter_mut().enumerate() {
                if k != model && other.session.as_deref() == Some(here.as_str()) {
                    *other = ModelSeat::default();
                }
            }
        }
        let Some(seat) = self.models.get_mut(model) else { return };
        if seat.session.is_some() && seat.session != session {
            *seat = ModelSeat::default();
        }
        seat.session = session;
        if model_id.is_some() {
            seat.model_id = model_id;
        }
        seat.label = name.or_else(|| seat.label.take()).or_else(|| seat.model_id.clone());
        self.seat_seen(model, None);
    }

    /// Every model leaves its seat; the game stays as it is.
    pub fn forget(&mut self) {
        for seat in &mut self.models {
            *seat = ModelSeat { seen: std::mem::take(&mut seat.seen), ..ModelSeat::default() };
        }
        self.unseated.clear();
        self.mirror();
        self.version += 1;
    }

    fn book(&mut self, happenings: Vec<TableHappening>, by_model: bool) {
        let over = happenings.iter().any(|h| matches!(h, TableHappening::Over(_)));
        let mut seen: Vec<Vec<String>> = vec![Vec::new(); self.players()];
        for happening in &happenings {
            for (seat, list) in seen.iter_mut().enumerate() {
                if let Some(words) = crate::live::happening_words(happening, seat, self) {
                    list.push(words);
                }
            }
        }
        for (seat, list) in seen.into_iter().enumerate() {
            if seat == PERSON {
                self.seen_for_you.extend(list);
            } else if let Some(m) = self.models.get_mut(seat - 1) {
                m.seen.extend(list);
            }
        }
        for happening in happenings {
            self.push(Event::Table { happening, by_model });
        }
        if over {
            self.autosave();
        }
        self.thinking_since = Instant::now();
    }

    fn play(&mut self, seat: usize, mv: Move, by_model: bool, reason: Option<&str>) -> Result<(), durak_core::MoveError> {
        let happenings = self.game.play(seat, mv)?;
        let passed_to = happenings.iter().find_map(|h| match h {
            TableHappening::Transferred { to, .. } => Some(*to),
            _ => None,
        });
        self.notes.push(Note {
            seconds: self.thinking_since.elapsed().as_secs_f32(),
            reason: reason.map(str::trim).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect()),
            by_model,
            for_you: self.for_you_now,
            seat,
            passed_to,
        });
        self.book(happenings, by_model);
        Ok(())
    }

    /// A move of the person's, from the table.
    pub fn person_plays(&mut self, mv: Move) -> bool {
        if !self.person_may_move() {
            self.push(Event::Refused);
            return false;
        }
        let seen = std::mem::take(&mut self.seen_for_you);
        if self.play(PERSON, mv, false, None).is_err() {
            self.seen_for_you = seen;
            self.push(Event::Refused);
            return false;
        }
        true
    }

    /// What the first model wrote.
    pub fn model_plays(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.model_plays_at(0, text, reason)
    }

    /// What the model at model seat `model` wrote.
    pub fn model_plays_at(&mut self, model: usize, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.game.is_over() {
            return Err("the game is over".to_owned());
        }
        if self.stopped {
            return Err("the game was stopped. game_open starts another.".to_owned());
        }
        if model >= self.models.len() {
            return Err(gone(self.players()));
        }
        let me = model + 1;
        match self.to_move() {
            Some(seat) if seat == me => {}
            Some(seat) => return Err(format!("it is not your turn: {} is to move. Call game_wait.", self.seat_name(seat))),
            None => return Err("no one is to move".to_owned()),
        }
        let mv = self.game.read(text).map_err(|e| format!("{e}. {}", crate::live::choices(self, me)))?;
        let seen = std::mem::take(&mut self.models[model].seen);
        match self.play(me, mv, true, reason) {
            Ok(()) => Ok(crate::live::move_words(self, me, &mv)),
            Err(e) => {
                self.models[model].seen = seen;
                self.push(Event::Refused);
                Err(format!("{e}. {}", crate::live::choices(self, me)))
            }
        }
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote: the person's move.
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.game.is_over() {
            return Err("the game is over".to_owned());
        }
        if self.stopped {
            return Err("the game was stopped.".to_owned());
        }
        if self.you.is_none() {
            return Err("the person took their seat back: the board is theirs again".to_owned());
        }
        if self.to_move() != Some(PERSON) {
            let who = if self.players() == 2 { "your opponent".to_owned() } else { self.to_move().map_or("no one".to_owned(), |s| self.seat_name(s)) };
            return Err(format!("it is not your turn: {who} is to move. Call game_wait."));
        }
        let mv = self.game.read(text).map_err(|e| format!("{e}. {}", crate::live::choices(self, PERSON)))?;
        let seen = std::mem::take(&mut self.seen_for_you);
        self.for_you_now = true;
        let played = self.play(PERSON, mv, false, reason);
        self.for_you_now = false;
        match played {
            Ok(()) => Ok(game_mcp::seat::reword(&crate::live::move_words(self, PERSON, &mv))),
            Err(e) => {
                self.seen_for_you = seen;
                self.push(Event::Refused);
                Err(format!("{e}. {}", crate::live::choices(self, PERSON)))
            }
        }
    }

    /// A new game for `players` (2 to 4). The models sitting at seats the new table still has
    /// keep them.
    pub fn new_game(&mut self, players: usize, variant: Variant, seed: u64) {
        if !self.finished() {
            self.autosave();
        }
        let (game, happenings) = Table::new(variant, players, seed);
        self.game = game;
        let gone: Vec<String> = self.models.iter().skip(self.game.players() - 1).filter_map(|m| m.session.clone()).collect();
        self.unseated.extend(gone);
        self.models.resize_with(self.game.players() - 1, ModelSeat::default);
        for seat in &mut self.models {
            seat.seen.clear();
        }
        self.mirror();
        self.notes.clear();
        self.seen_for_you.clear();
        self.thinking_since = Instant::now();
        self.stopped = false;
        self.started = SystemTime::now();
        self.push(Event::Started);
        for happening in happenings {
            self.push(Event::Table { happening, by_model: false });
        }
    }

    /// `seat` gives up: it is the fool, and the game ends.
    pub fn resign(&mut self, seat: usize) -> bool {
        if self.finished() {
            return false;
        }
        let Some(h) = self.game.resign(seat) else { return false };
        self.push(Event::Table { happening: h, by_model: seat != PERSON });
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

    /// The reason the model at `seat` gave for its last move.
    pub fn last_reason(&self, seat: usize) -> Option<&str> {
        self.notes.iter().rev().find(|n| n.by_model && n.seat == seat).and_then(|n| n.reason.as_deref())
    }

    /// The whole game as a record: who sat where, the deal, every move, the end. Closed to the
    /// models while the game is played.
    pub fn record(&self) -> Value {
        let n = self.players();
        let key = |seat: usize| seat_key(n, seat);
        let who = |seat: usize| {
            let mut who = if seat == PERSON {
                if self.notes.iter().any(|n| n.for_you) {
                    json!({"kind": "person", "name": "Person", "played_for_by": self.you_name()})
                } else {
                    json!({"kind": "person", "name": "Person"})
                }
            } else {
                let m = &self.models[seat - 1];
                json!({
                    "kind": "model",
                    "name": self.model_name_at(seat - 1),
                    "model": m.model_id,
                    "client": m.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
                })
            };
            if n > 2 {
                who["seat"] = json!(seat);
            }
            who
        };
        let players: Map<String, Value> = (0..n).map(|s| (key(s).to_owned(), who(s))).collect();
        // The notes belong to the moves the players made; a done the table made has none.
        let mut notes = self.notes.iter();
        let moves: Vec<Value> = self
            .game
            .moves
            .iter()
            .enumerate()
            .map(|(i, (seat, mv, by_table))| {
                let note = if *by_table { None } else { notes.next() };
                let mut entry = json!({
                    "ply": i + 1,
                    "by": if *by_table {
                        "table"
                    } else if note.is_some_and(|n| n.for_you) {
                        "model for you"
                    } else if *seat == PERSON {
                        "person"
                    } else {
                        "model"
                    },
                    "side": key(*seat),
                    "move": mv.to_string(),
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                });
                if n > 2 {
                    entry["seat"] = json!(seat);
                }
                if let Some(to) = note.and_then(|n| n.passed_to) {
                    entry["passed_to"] = json!(key(to));
                }
                entry
            })
            .collect();
        let outcome = self.game.outcome.clone();
        let dealt: Map<String, Value> = (0..n).map(|s| (key(s).to_owned(), json!(cards_text(&self.game.dealt[s])))).collect();
        let mut record = json!({
            "format": records::FORMAT,
            "game": "durak",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": players,
            "variant": self.game.variant.name(),
            "status": self.status_word(),
            "seed": self.game.seed(),
            "trump": self.game.trump.to_string(),
            "first_attacker": self.game.moves.first().map(|(s, _, _)| key(*s)),
            "dealt": dealt,
            "moves": moves,
            "analysis": null,
        });
        let name = |seat: usize| if seat == PERSON { "the person".to_owned() } else { format!("{} ({})", self.model_name_at(seat - 1), key(seat)) };
        if n == 2 {
            // Two players: one wins, as ever.
            let winner = |o: &TableOutcome| match o {
                TableOutcome::Fool(s) | TableOutcome::Resigned(s) => Some(1 - *s),
                TableOutcome::Draw => None,
            };
            record["result"] = json!(match &outcome {
                Some(o) => winner(o).map_or("draw", key),
                None => "*",
            });
            record["winner"] = json!(outcome.as_ref().and_then(winner).map(key));
            record["ending"] = json!(outcome.as_ref().map(|o| match o {
                TableOutcome::Fool(s) => format!("the {} was left holding cards: the fool", key(*s)),
                TableOutcome::Draw => "both ran out of cards together".to_owned(),
                TableOutcome::Resigned(s) => format!("the {} resigned", key(*s)),
            }));
        } else {
            // Three or four: no one wins; one is the fool.
            let fool = outcome.as_ref().and_then(|o| match o {
                TableOutcome::Fool(s) | TableOutcome::Resigned(s) => Some(*s),
                TableOutcome::Draw => None,
            });
            record["result"] = json!(match (&outcome, fool) {
                (None, _) => "*".to_owned(),
                (Some(_), Some(f)) => format!("fool: {}", key(f)),
                (Some(_), None) => "draw".to_owned(),
            });
            record["winner"] = Value::Null;
            record["fool"] = json!(fool.map(key));
            record["out"] = json!(self.game.out.iter().map(|s| key(*s)).collect::<Vec<_>>());
            record["ending"] = json!(outcome.as_ref().map(|o| match o {
                TableOutcome::Fool(s) => format!("{} was left holding cards: the fool", name(*s)),
                TableOutcome::Draw => "the last ones ran out of cards together".to_owned(),
                TableOutcome::Resigned(s) => format!("{} resigned: the fool", name(*s)),
            }));
        }
        record
    }

    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.game.moves.is_empty()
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

/// What a model hears from a seat the table no longer has.
pub fn gone(players: usize) -> String {
    format!(
        "the person started a table of {}, which has no seat for you now. game_open sits you down at a free seat, if there is one",
        count_word(players)
    )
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

    /// The first model said who it is, or is still there.
    pub fn client_seen(&self, introduced: Option<(&str, &str)>) {
        self.seat_seen(0, introduced);
    }

    /// The model at `model` said who it is, or is still there.
    pub fn seat_seen(&self, model: usize, introduced: Option<(&str, &str)>) {
        self.lock().seat_seen(model, introduced);
    }
}
