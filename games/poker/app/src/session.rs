//! The one live match of hold'em, shared by the window and the server: the person and one to
//! five models at a table, everyone for himself; the program is the dealer.
//!
//! The seats go clockwise. The person sits at one of them (seat 0 when they deal first); the
//! model seats follow from the person's left: model seat 0 is the seat on the person's left,
//! model seat 1 the next, and so on. Each model seat keeps which client sits there.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use game_mcp::records::{self, Store};
use poker_core::{Action, Ring, RingEnded, RingHand, RingHappening, Settings};
use serde_json::{Value, json};

/// Something that happened, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// What the table did, in order, with whether a model made the action.
    Table { happening: RingHappening, by_model: bool },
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

/// A model seat: the client sitting there, if any, and the names it gave.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub client: Option<Client>,
    /// The name it goes by at the table.
    pub label: Option<String>,
    /// Its model's name, for the record.
    pub id: Option<String>,
    /// The MCP session of the client sitting here, so the hub's calls find their seat.
    pub session: Option<String>,
}

impl Model {
    /// Its name at the table: the one it gave, or its client's, or "Claude".
    pub fn name(&self) -> String {
        if let Some(label) = &self.label {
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

    /// A model sits here (it has spoken since it sat down).
    pub fn seated(&self) -> bool {
        self.client.is_some()
    }

    /// It has spoken in the last ten minutes.
    pub fn present(&self) -> bool {
        self.client.as_ref().is_some_and(|c| c.last_seen.elapsed() < Duration::from_secs(600))
    }
}

/// What is kept about an action beside the action itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub hand: u32,
    /// The seat that acted.
    pub seat: usize,
    pub seconds: f32,
    pub reason: Option<String>,
    pub by_model: bool,
    /// Made by the model playing for the person.
    pub for_you: bool,
}

pub struct State {
    pub game: Ring,
    /// The seat the person plays.
    pub person: usize,
    /// One for every other seat, from the person's left.
    pub models: Vec<Model>,
    pub version: u64,
    pub events: VecDeque<Event>,
    /// One note for every action, in order across the hands.
    pub notes: Vec<Note>,
    thinking_since: Instant,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person acts, for its note.
    for_you_now: bool,
    pub stopped: bool,
    started: SystemTime,
    pub store: Option<Store>,
    /// The view the window was asked to show (a test hook).
    pub want_three_d: Option<bool>,
}

fn seed_now() -> u64 {
    game_luck::fresh_seed() ^ 0xA5A5_5A5A_DEAD_BEEF
}

/// A hand's two cards and the board as text: "Ah Kd".
pub fn cards_text(cards: &[poker_core::Card]) -> String {
    cards.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

/// The pots as they stand: from what each seat put in, which seats are still in the hand and
/// which of those are all-in, each pot with its amount and the seats that can win it (a seat
/// all-in for less can win only what it matched). The main pot first.
pub fn pots(put: &[u32], live: &[bool], all_in: &[bool]) -> Vec<(u32, Vec<usize>)> {
    let seats = 0..put.len();
    let mut levels: Vec<u32> = seats.clone().filter(|s| live[*s] && all_in[*s]).map(|s| put[s]).collect();
    levels.push(put.iter().copied().max().unwrap_or(0));
    levels.sort_unstable();
    levels.dedup();
    let mut out = Vec::new();
    let mut below = 0;
    for level in levels {
        let amount: u32 = put.iter().map(|p| (*p).min(level) - (*p).min(below)).sum();
        let open: Vec<usize> = seats.clone().filter(|s| live[*s] && (put[*s] >= level || !all_in[*s])).collect();
        if amount > 0 {
            out.push((amount, open));
        }
        below = level;
    }
    out
}

/// The pots of a hand under way, this round's bets included.
pub fn hand_pots(hand: &RingHand, stacks: &[u32]) -> Vec<(u32, Vec<usize>)> {
    let live: Vec<bool> = (0..hand.put.len()).map(|s| hand.dealt[s] && !hand.folded[s]).collect();
    let all_in: Vec<bool> = stacks.iter().map(|s| *s == 0).collect();
    pots(&hand.put, &live, &all_in)
}

impl State {
    fn new() -> State {
        State {
            game: Ring::new(Settings::default(), 2, seed_now()),
            person: 0,
            models: vec![Model::default()],
            version: 0,
            events: VecDeque::new(),
            notes: Vec::new(),
            thinking_since: Instant::now(),
            you: None,
            for_you_now: false,
            stopped: false,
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

    /// How many sit at the table, the person among them.
    pub fn players(&self) -> usize {
        self.game.players()
    }

    /// The table seat of model seat `k` (0 is the seat on the person's left).
    pub fn seat_of_model(&self, k: usize) -> usize {
        (self.person + 1 + k) % self.players()
    }

    /// The model seat at a table seat; `None` for the person's.
    pub fn model_of_seat(&self, seat: usize) -> Option<usize> {
        let n = self.players();
        (seat != self.person && seat < n).then(|| (seat + n - self.person - 1) % n)
    }

    /// The seat of the first model: heads-up, the model's.
    pub fn model_side(&self) -> usize {
        self.seat_of_model(0)
    }

    pub fn finished(&self) -> bool {
        self.stopped || self.game.is_over()
    }

    /// Whose action it is, if anyone's: a table seat.
    pub fn to_act(&self) -> Option<usize> {
        (!self.finished() && self.game.hand().ended.is_none()).then(|| self.game.hand().to_act)
    }

    /// Whether the person may act at the table now: their turn, and no model playing for them.
    pub fn person_may_act(&self) -> bool {
        self.to_act() == Some(self.person) && self.you.is_none()
    }

    /// Whether the first model has spoken lately: heads-up, the model.
    pub fn model_present(&self) -> bool {
        self.models.first().is_some_and(Model::present)
    }

    /// The name of model seat `k`.
    pub fn model_name_at(&self, k: usize) -> String {
        self.models.get(k).map_or("Claude".to_owned(), Model::name)
    }

    /// The first model's name: heads-up, the model's.
    pub fn model_name(&self) -> String {
        self.model_name_at(0)
    }

    /// The model at a table seat, if a model seat holds one.
    pub fn model_at(&self, seat: usize) -> Option<&Model> {
        self.model_of_seat(seat).and_then(|k| self.models.get(k))
    }

    /// The model seat a client session sits at.
    pub fn model_of_session(&self, session: &str) -> Option<usize> {
        self.models.iter().position(|m| m.session.as_deref() == Some(session))
    }

    /// The name a seat goes by on the screen: "You" for the person, "Seat 4" for a seat no
    /// model sits at.
    pub fn name_of(&self, seat: usize) -> String {
        match self.model_at(seat) {
            _ if seat == self.person => "You".to_owned(),
            Some(model) if model.seated() => model.name(),
            _ => format!("Seat {}", seat + 1),
        }
    }

    /// How a seat is named in the record: "person", and "model" heads-up or "model 1" to
    /// "model 5" from the person's left.
    pub fn label(&self, seat: usize) -> String {
        match self.model_of_seat(seat) {
            None => "person".to_owned(),
            Some(_) if self.players() == 2 => "model".to_owned(),
            Some(k) => format!("model {}", k + 1),
        }
    }

    /// The hand before the one on the table, once it is over.
    pub fn last_hand(&self) -> Option<&RingHand> {
        if self.game.hand().ended.is_some() {
            Some(self.game.hand())
        } else {
            self.game.history.last()
        }
    }

    /// Books what the table did, and deals the next hand when one is over.
    fn book(&mut self, happenings: Vec<RingHappening>, by_model: bool) {
        let mut won = false;
        for happening in happenings {
            if matches!(happening, RingHappening::Won(_)) {
                won = true;
            }
            self.push(Event::Table { happening, by_model });
        }
        if self.game.is_over() {
            self.autosave();
        } else if won {
            // The dealer deals the next hand at once; the window shows the last one's end first.
            let next = self.game.next_hand();
            for happening in next {
                self.push(Event::Table { happening, by_model: false });
            }
        }
        self.thinking_since = Instant::now();
    }

    fn act(&mut self, seat: usize, action: Action, by_model: bool, reason: Option<&str>) -> Result<(), poker_core::ActError> {
        let hand = self.game.hand().number;
        let happenings = self.game.act(seat, action)?;
        self.notes.push(Note {
            hand,
            seat,
            seconds: self.thinking_since.elapsed().as_secs_f32(),
            reason: reason.map(str::trim).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect()),
            by_model,
            for_you: self.for_you_now,
        });
        self.book(happenings, by_model);
        Ok(())
    }

    /// An action of the person's, from the table.
    pub fn person_acts(&mut self, action: Action) -> bool {
        if !self.person_may_act() {
            self.push(Event::Refused);
            return false;
        }
        let person = self.person;
        if self.act(person, action, false, None).is_err() {
            self.push(Event::Refused);
            return false;
        }
        true
    }

    /// Who is to act, as a model at `me` reads it.
    fn turn_words(&self, me: usize) -> String {
        match self.to_act() {
            Some(seat) => crate::live::who(self, me, seat),
            None => "nobody".to_owned(),
        }
    }

    /// Why a seat may not act now, if it may not.
    fn may_not(&self, me: usize) -> Option<String> {
        if self.game.is_over() {
            return Some("the match is over".to_owned());
        }
        if self.stopped {
            return Some("the match was stopped. game_open starts another.".to_owned());
        }
        if self.game.out.contains(&me) {
            return Some("you have no chips left: you are out of this match. game_wait returns when it is over.".to_owned());
        }
        (self.to_act() != Some(me)).then(|| format!("it is not your turn: {} is to act. Call game_wait.", self.turn_words(me)))
    }

    /// What model seat `k` wrote.
    pub fn model_acts_at(&mut self, k: usize, text: &str, reason: Option<&str>) -> Result<String, String> {
        if k >= self.models.len() {
            return Err(crate::live::no_seat(self));
        }
        let me = self.seat_of_model(k);
        if let Some(why) = self.may_not(me) {
            return Err(why);
        }
        let action = self.game.read(text).map_err(|e| format!("{e}. {}", crate::live::choices(self)))?;
        let legal = self.game.legal();
        match self.act(me, action, true, reason) {
            Ok(()) => Ok(crate::live::action_words(action, &legal)),
            Err(e) => {
                self.push(Event::Refused);
                Err(format!("{e}. {}", crate::live::choices(self)))
            }
        }
    }

    /// What the first model wrote: heads-up, the model's action.
    pub fn model_acts(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.model_acts_at(0, text, reason)
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote: the person's action.
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.you.is_none() {
            return Err("the person took their seat back: you no longer play for them.".to_owned());
        }
        let me = self.person;
        if let Some(why) = self.may_not(me) {
            return Err(game_mcp::seat::reword(&why));
        }
        let action = self.game.read(text).map_err(|e| format!("{e}. {}", crate::live::choices(self)))?;
        let legal = self.game.legal();
        self.for_you_now = true;
        let acted = self.act(me, action, false, reason);
        self.for_you_now = false;
        match acted {
            Ok(()) => Ok(game_mcp::seat::reword(&crate::live::action_words(action, &legal))),
            Err(e) => {
                self.push(Event::Refused);
                Err(format!("{e}. {}", crate::live::choices(self)))
            }
        }
    }

    /// A new match of `players` with equal stacks; the first hand's button is seat 0, and the
    /// person sits at `person` (0 deals first; `players - 1` leaves it to the seat on their left).
    pub fn new_match(&mut self, person: usize, players: usize, settings: Settings, seed: u64) {
        self.new_table(person, Ring::new(settings, players, seed));
    }

    /// A new match from a table set up already (other stacks, for tests); the person at `person`.
    /// The models sitting at the first seats keep them.
    pub fn new_table(&mut self, person: usize, game: Ring) {
        if !self.finished() {
            self.autosave();
        }
        let n = game.players();
        self.game = game;
        self.person = person.min(n - 1);
        self.models.resize_with(n - 1, Model::default);
        self.notes.clear();
        self.thinking_since = Instant::now();
        self.stopped = false;
        self.started = SystemTime::now();
        self.push(Event::Started);
        let hand = self.game.hand();
        let dealt = RingHappening::Dealt {
            hand: hand.number,
            button: hand.button,
            small_seat: hand.small_seat,
            big_seat: hand.big_seat,
            small: hand.small,
            big: hand.big,
        };
        self.push(Event::Table { happening: dealt, by_model: false });
    }

    /// A seat gives up the match: its hand is folded and it leaves the table with nothing.
    pub fn resign(&mut self, seat: usize) -> bool {
        if self.finished() {
            return false;
        }
        let Some(happenings) = self.game.give_up(seat) else {
            return false;
        };
        let by_model = seat != self.person;
        self.book(happenings, by_model);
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

    /// The last reason a model gave, and its seat.
    pub fn last_reason(&self) -> Option<(usize, &str)> {
        self.notes
            .iter()
            .rev()
            .find(|n| n.by_model && n.reason.is_some())
            .and_then(|n| n.reason.as_deref().map(|r| (n.seat, r)))
    }

    /// A model sits down at model seat `k` (the hub found it a free seat, or the seat it held),
    /// from client session `session`, with the names it gave in `game_open`.
    pub fn sit(&mut self, k: usize, session: Option<String>, options: &Value) {
        let given = |key: &str| {
            game_mcp::arg_str(options, key)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| l.chars().take(60).collect::<String>())
        };
        // A client that moves to another seat leaves its old one.
        if let Some(s) = &session {
            for (i, m) in self.models.iter_mut().enumerate() {
                if i != k && m.session.as_deref() == Some(s) {
                    *m = Model::default();
                }
            }
        }
        if let Some(model) = self.models.get_mut(k) {
            if session.is_some() {
                model.session = session;
            }
            // The seat is taken now; the client says who it is next (the hub tells the seat).
            if model.client.is_none() {
                model.client = Some(Client { name: "unknown".to_owned(), version: String::new(), last_seen: Instant::now() });
            }
            if let Some(id) = given("model") {
                model.id = Some(id);
            }
            if let Some(label) = given("name").or_else(|| model.id.clone()) {
                model.label = Some(label);
            }
        }
        self.version += 1;
    }

    /// The seat a model opening the game sits at instead of starting anew: the one its session
    /// holds, else the first model seat nobody sits at that still has chips; `None` when the
    /// match is over or stopped, or every seat is taken.
    pub fn join(&mut self, session: Option<String>, already: Option<usize>, options: &Value) -> Option<usize> {
        if self.finished() {
            return None;
        }
        let held = already.filter(|k| *k < self.models.len()).or_else(|| session.as_deref().and_then(|s| self.model_of_session(s)));
        let seat = held.or_else(|| {
            (0..self.models.len()).find(|k| !self.models[*k].seated() && !self.game.out.contains(&self.seat_of_model(*k)))
        })?;
        self.sit(seat, session, options);
        Some(seat)
    }

    /// The whole match as a record, every hand with every seat's cards. It stays closed to the
    /// models while the match is played.
    pub fn record(&self) -> Value {
        let n = self.players();
        let label = |seat: usize| self.label(seat);
        let who = |seat: usize| match self.model_of_seat(seat) {
            Some(k) => {
                let model = &self.models[k];
                json!({
                    "kind": "model",
                    "name": model.name(),
                    "model": model.id,
                    "client": model.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
                })
            }
            None if self.notes.iter().any(|n| n.for_you) => json!({"kind": "person", "name": "Person", "played_for_by": self.you_name()}),
            None => json!({"kind": "person", "name": "Person"}),
        };
        let mut notes = self.notes.iter();
        let mut hands: Vec<&RingHand> = self.game.history.iter().collect();
        hands.push(self.game.hand());
        let mut moves = Vec::new();
        let hands_json: Vec<Value> = hands
            .iter()
            .map(|hand| {
                let actions: Vec<Value> = hand
                    .actions
                    .iter()
                    .map(|(street, seat, action, put_in)| {
                        // An action the table made (a resignation's fold) has no note.
                        let note = notes.clone().next().filter(|n| n.hand == hand.number && n.seat == *seat);
                        if note.is_some() {
                            notes.next();
                        }
                        let entry = json!({
                            "hand": hand.number,
                            "street": street.name(),
                            "by": if note.is_some_and(|n| n.for_you) { "model for you".to_owned() } else { label(*seat) },
                            "move": action.to_string(),
                            "put_in": put_in,
                            "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                            "reason": note.and_then(|n| n.reason.clone()),
                        });
                        moves.push(entry.clone());
                        entry
                    })
                    .collect();
                let cards: serde_json::Map<String, Value> =
                    (0..n).filter(|s| hand.dealt[*s]).map(|s| (label(s), Value::String(cards_text(&hand.holes[s])))).collect();
                json!({
                    "hand": hand.number,
                    "button": label(hand.button),
                    "blinds": [hand.small, hand.big],
                    "cards": cards,
                    "board": cards_text(&hand.board),
                    "actions": actions,
                    "result": hand.ended.as_ref().map(|e| ended_json(e, hand, &label)),
                })
            })
            .collect();
        let winner = self.game.winner;
        let players: serde_json::Map<String, Value> = (0..n).map(|s| (label(s), who(s))).collect();
        let stacks: serde_json::Map<String, Value> = (0..n).map(|s| (label(s), json!(self.game.stacks[s]))).collect();
        json!({
            "format": records::FORMAT,
            "game": "poker",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": players,
            "seats": (0..n).map(label).collect::<Vec<_>>(),
            "status": self.status_word(),
            "result": winner.map_or("*".to_owned(), label),
            "winner": winner.map(label),
            "ending": winner.map(|w| match self.game.resigned {
                Some(r) if self.game.out.last() == Some(&r) => format!("the {} resigned", label(r)),
                _ => format!("the {} won every chip", label(w)),
            }),
            "seed": self.game.seed(),
            "settings": {
                "stack": self.game.settings.stack,
                "small_blind": self.game.settings.small,
                "blinds_double_every": self.game.settings.double_every,
            },
            "stacks": stacks,
            "out": self.game.out.iter().map(|s| label(*s)).collect::<Vec<_>>(),
            "hands": hands_json,
            "moves": moves,
            "analysis": null,
        })
    }

    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.notes.is_empty()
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

/// How a hand ended, for the record: every pot and its winners, and the hands shown.
fn ended_json(e: &RingEnded, hand: &RingHand, label: &dyn Fn(usize) -> String) -> Value {
    let shown: serde_json::Map<String, Value> = e
        .shown
        .iter()
        .map(|(seat, value, five)| {
            (label(*seat), json!({"hand": value.words(), "hole": cards_text(&hand.holes[*seat]), "cards": cards_text(five)}))
        })
        .collect();
    json!({
        "pots": e.pots.iter().map(|p| json!({"amount": p.amount, "winners": p.winners.iter().map(|w| label(*w)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "pot": e.pots.iter().map(|p| p.amount).sum::<u32>(),
        "by_fold": e.by_fold,
        "shown": if e.by_fold { Value::Null } else { Value::Object(shown) },
    })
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

    /// The first model said who it is, or is still there: heads-up, the model.
    pub fn client_seen(&self, introduced: Option<(&str, &str)>) {
        self.client_seen_at(0, introduced);
    }

    /// The model at model seat `k` said who it is (name and version), or is still there.
    pub fn client_seen_at(&self, k: usize, introduced: Option<(&str, &str)>) {
        let mut state = self.lock();
        let Some(model) = state.models.get_mut(k) else { return };
        let was_present = model.present();
        match (introduced, model.client.as_mut()) {
            (Some((name, version)), _) => {
                model.client = Some(Client { name: name.to_owned(), version: version.to_owned(), last_seen: Instant::now() });
            }
            (None, Some(client)) => client.last_seen = Instant::now(),
            (None, None) => {
                model.client = Some(Client { name: "unknown".to_owned(), version: String::new(), last_seen: Instant::now() });
            }
        }
        if !was_present || introduced.is_some() {
            state.version += 1;
        }
    }
}
