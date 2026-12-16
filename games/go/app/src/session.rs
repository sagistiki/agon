//! The one live game of Go, shared by the window and the server.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use game_mcp::records::{self, Store};
use go_core::{Game, Move, Outcome, Point, Stone};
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
    /// Move `index` of the game was played (a stone, or a pass).
    Played { index: usize },
    Refused,
    Started,
    /// The count opened, or its marking or who accepted it changed.
    Counting,
    /// Play went on after a count.
    Resumed,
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

/// One step of the count: a chain marked, an acceptance, play resumed.
#[derive(Clone, Debug, PartialEq)]
pub struct CountNote {
    /// How many moves had been played.
    pub ply: usize,
    pub colour: Stone,
    /// `person`, `model` or `model for you`.
    pub by: &'static str,
    /// `dead D4`, `alive D4`, `accept` or `resume`.
    pub step: String,
}

/// A step of the count, as a model writes it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Dead(Point),
    Alive(Point),
    Accept,
    Resume,
}

impl Step {
    /// `dead D4`, `alive D4`, `accept`, `resume`; None for anything else (a move).
    pub fn parse(text: &str, n: u8) -> Option<Result<Step, String>> {
        let t = text.trim().to_lowercase();
        let point = |rest: &str| Point::parse(rest, n).map_err(|e| format!("{e}; name a stone of the chain, like dead D4"));
        if let Some(rest) = t.strip_prefix("dead") {
            return Some(point(rest).map(Step::Dead));
        }
        if let Some(rest) = t.strip_prefix("alive") {
            return Some(point(rest).map(Step::Alive));
        }
        match t.as_str() {
            "accept" | "agree" => Some(Ok(Step::Accept)),
            "resume" | "play on" => Some(Ok(Step::Resume)),
            _ => None,
        }
    }
}

/// The game and everything around it: who plays, the notes, the clocks, the seats.
pub struct State {
    pub game: Game,
    pub opponent: Opponent,
    /// The person's colour against a model.
    pub person: Stone,
    pub version: u64,
    pub events: VecDeque<Event>,
    /// One note for each move.
    pub notes: Vec<MoveNote>,
    /// The count's steps, in order.
    pub count_notes: Vec<CountNote>,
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

impl State {
    fn new() -> State {
        State {
            game: Game::new(19, 0).expect("19 is a size"),
            opponent: Opponent::Model,
            person: Stone::Black,
            version: 0,
            events: VecDeque::new(),
            notes: Vec::new(),
            count_notes: Vec::new(),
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

    /// Over, or stopped with no result.
    pub fn finished(&self) -> bool {
        self.stopped || self.game.outcome().is_some()
    }

    /// The model's colour against a model; none between two people.
    pub fn model_colour(&self) -> Option<Stone> {
        (self.opponent == Opponent::Model).then_some(self.person.other())
    }

    /// Whether a hand at the board may place a stone or pass now.
    pub fn board_may_play(&self) -> bool {
        !self.finished()
            && self.you.is_none()
            && match self.opponent {
                Opponent::Person => self.game.turn().is_some(),
                Opponent::Model => self.game.turn() == Some(self.person),
            }
    }

    /// Whether a hand at the board may mark stones, accept or play on now: during the count.
    pub fn board_may_count(&self) -> bool {
        !self.finished() && self.you.is_none() && self.game.counting().is_some()
    }

    /// Whether the side at the board has accepted the count (between two people, either).
    pub fn board_accepted(&self) -> bool {
        self.game.counting().is_some_and(|c| match self.opponent {
            Opponent::Model => c.accepted[self.person.index()],
            Opponent::Person => c.accepted.iter().all(|a| *a),
        })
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

    pub fn time_used(&self, colour: Stone) -> Duration {
        let running = if self.game.turn() == Some(colour) && !self.finished() { self.thinking_since.elapsed() } else { Duration::ZERO };
        self.used[colour.index()] + running
    }

    fn after(&mut self, colour: Stone, by_model: bool, reason: Option<&str>) {
        let thought = self.thinking_since.elapsed();
        self.used[colour.index()] += thought;
        self.thinking_since = Instant::now();
        self.notes.push(MoveNote {
            seconds: thought.as_secs_f32(),
            reason: reason.map(str::trim).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect()),
            by_model,
            for_you: self.for_you_now,
        });
        let index = self.game.moves().len() - 1;
        self.push(Event::Played { index });
        if self.game.counting().is_some() {
            self.push(Event::Counting);
        }
    }

    /// A move by hand: the person's (a stone, or the Pass button), or either side's between two
    /// people.
    pub fn board_play(&mut self, m: Move) -> bool {
        if !self.board_may_play() {
            self.push(Event::Refused);
            return false;
        }
        let colour = self.game.turn().expect("in play");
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

    /// Who acts for the board in the count: the person's colour, or both between two people.
    fn board_sides(&self) -> Vec<Stone> {
        match self.opponent {
            Opponent::Model => vec![self.person],
            Opponent::Person => vec![Stone::Black, Stone::White],
        }
    }

    /// The person clicked a stone during the count: its chain is marked the other way.
    pub fn board_mark(&mut self, p: Point) -> bool {
        if !self.board_may_count() {
            return false;
        }
        match self.game.toggle(p) {
            Ok(dead) => {
                let colour = self.board_sides()[0];
                self.count_note(colour, "person", format!("{} {p}", if dead { "dead" } else { "alive" }));
                self.push(Event::Counting);
                true
            }
            Err(_) => {
                self.push(Event::Refused);
                false
            }
        }
    }

    /// The person's Accept: between two people at one board it accepts for both.
    pub fn board_accept(&mut self) -> bool {
        if !self.board_may_count() {
            return false;
        }
        for colour in self.board_sides() {
            if self.game.outcome().is_some() {
                break;
            }
            self.count_note(colour, "person", "accept".to_owned());
            if self.game.accept(colour).is_err() {
                return false;
            }
        }
        self.counted();
        true
    }

    /// The person's Play on.
    pub fn board_resume(&mut self) -> bool {
        if !self.board_may_count() {
            return false;
        }
        let colour = self.board_sides()[0];
        if self.game.resume().is_err() {
            return false;
        }
        self.count_note(colour, "person", "resume".to_owned());
        self.thinking_since = Instant::now();
        self.push(Event::Resumed);
        true
    }

    fn count_note(&mut self, colour: Stone, by: &'static str, step: String) {
        let ply = self.game.moves().len();
        self.count_notes.push(CountNote { ply, colour, by, step });
    }

    /// After an acceptance: the end, or the count's new state.
    fn counted(&mut self) {
        match self.game.outcome() {
            Some(outcome) => {
                self.push(Event::Ended(outcome));
                self.autosave();
            }
            None => self.push(Event::Counting),
        }
    }

    /// What a model wrote for `colour`: a move in play, a step during the count.
    fn model_turn(&mut self, colour: Stone, text: &str, reason: Option<&str>, by: &'static str) -> Result<String, String> {
        if self.game.outcome().is_some() {
            return Err("the game is over".to_owned());
        }
        if self.stopped {
            return Err("the game was stopped with no result. game_open starts another.".to_owned());
        }
        let n = self.game.n();
        if let Some(step) = Step::parse(text, n) {
            let step = step?;
            return self.model_step(colour, step, by);
        }
        if self.game.counting().is_some() {
            return Err("play has stopped for the count: send dead D4 or alive D4 to change the marking, accept to agree, or resume to play on".to_owned());
        }
        if self.game.turn() != Some(colour) {
            return Err("it is not your turn: the person is to move. Call game_wait.".to_owned());
        }
        let m = Move::parse(text, n)?;
        match self.game.play(colour, m) {
            Ok(()) => {
                self.after(colour, by == "model", reason);
                Ok(crate::live::played_words(self, colour))
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(e)
            }
        }
    }

    /// A step of the count by a model playing `colour`.
    fn model_step(&mut self, colour: Stone, step: Step, by: &'static str) -> Result<String, String> {
        if self.game.counting().is_none() {
            return Err("there is no count now: it opens when both players pass in a row. Play a point or pass.".to_owned());
        }
        let words = match step {
            Step::Dead(p) | Step::Alive(p) => {
                let dead = matches!(step, Step::Dead(_));
                let marked = self.game.mark(p, dead)?;
                self.count_note(colour, by, format!("{} {p}", if dead { "dead" } else { "alive" }));
                self.push(Event::Counting);
                crate::live::marked_words(self, p, &marked, dead)
            }
            Step::Accept => {
                self.game.accept(colour)?;
                self.count_note(colour, by, "accept".to_owned());
                self.counted();
                crate::live::accepted_words(self, colour)
            }
            Step::Resume => {
                self.game.resume()?;
                self.count_note(colour, by, "resume".to_owned());
                self.thinking_since = Instant::now();
                self.push(Event::Resumed);
                crate::live::resumed_words(self, colour)
            }
        };
        Ok(words)
    }

    /// What the model wrote: a point, `pass`, or during the count `dead D4`, `alive D4`,
    /// `accept`, `resume`.
    pub fn model_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let Some(colour) = self.model_colour() else {
            return Err("this game is between two people at the board; the model has no side in it. game_open starts one against you.".to_owned());
        };
        self.model_turn(colour, text, reason, "model")
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote, for the person's colour.
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.opponent != Opponent::Model {
            return Err(game_mcp::seat::TWO_PEOPLE.to_owned());
        }
        self.for_you_now = true;
        let played = self.model_turn(self.person, text, reason, "model for you");
        self.for_you_now = false;
        played.map(|words| game_mcp::seat::reword(&words)).map_err(|e| game_mcp::seat::reword(&e))
    }

    /// A new game: the person plays `person` against a model (either side between two people),
    /// on `n` by `n` with `handicap` stones.
    pub fn new_game(&mut self, opponent: Opponent, person: Stone, n: u8, handicap: u8) {
        if !self.finished() {
            self.autosave();
        }
        self.game = Game::new(n, handicap).unwrap_or_else(|_| Game::new(19, 0).expect("19 is a size"));
        self.opponent = opponent;
        self.person = person;
        self.notes.clear();
        self.count_notes.clear();
        self.used = [Duration::ZERO; 2];
        self.thinking_since = Instant::now();
        self.stopped = false;
        self.takebacks = 0;
        self.started = SystemTime::now();
        self.push(Event::Started);
    }

    /// Takes back the person's last move and the model's reply after it; between two people,
    /// the last move. A count open is closed again.
    pub fn take_back(&mut self) -> usize {
        // Not while a model plays for the person: the board is its until the seat is given back.
        if self.you.is_some() || self.finished() {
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
                let person = self.person;
                if !self.game.moves().iter().any(|m| m.colour == person) {
                    return 0;
                }
                while let Some((colour, _)) = self.game.undo() {
                    self.notes.pop();
                    taken += 1;
                    if colour == person {
                        break;
                    }
                }
            }
        }
        if taken > 0 {
            // The steps of counts that were undone go; those of counts play resumed from stay.
            let moves = self.game.moves().len();
            let resumed = self.game.resumed().to_vec();
            self.count_notes.retain(|c| c.ply < moves || resumed.contains(&c.ply));
            self.takebacks += 1;
            self.thinking_since = Instant::now();
            self.push(Event::TookBack(taken));
        }
        taken
    }

    pub fn resign(&mut self, colour: Stone) -> bool {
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

    /// What a side is called at the board: the model's name, "You", or the colour.
    pub fn side_name(&self, colour: Stone) -> String {
        match self.opponent {
            Opponent::Model if colour != self.person => self.model_name(),
            Opponent::Model => "You".to_owned(),
            Opponent::Person => colour.title().to_owned(),
        }
    }

    /// The SGF players: the model's name, "Person", or the one playing for them.
    fn sgf_name(&self, colour: Stone) -> String {
        match self.opponent {
            Opponent::Model if colour != self.person => self.model_name(),
            _ if self.notes.iter().any(|n| n.for_you) => format!("Person (played by {})", self.you_name()),
            _ => "Person".to_owned(),
        }
    }

    /// The whole game as a record (`docs/record-format.md`), its SGF included.
    pub fn record(&self) -> Value {
        let who = |colour: Stone| match self.opponent {
            Opponent::Model if colour != self.person => json!({
                "kind": "model",
                "name": self.model_name(),
                "model": self.model_id,
                "client": self.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
            }),
            _ if self.notes.iter().any(|n| n.for_you) => json!({"kind": "person", "name": "Person", "played_for_by": self.you_name()}),
            _ => json!({"kind": "person", "name": "Person"}),
        };
        let moves: Vec<Value> = self
            .game
            .moves()
            .iter()
            .enumerate()
            .map(|(i, played)| {
                let note = self.notes.get(i);
                json!({
                    "ply": i + 1,
                    "colour": played.colour.name(),
                    "by": match note {
                        Some(n) if n.by_model => "model",
                        Some(n) if n.for_you => "model for you",
                        _ => "person",
                    },
                    "move": played.mv.to_string(),
                    "captured": played.captured.iter().map(ToString::to_string).collect::<Vec<_>>(),
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                })
            })
            .collect();
        let outcome = self.game.outcome();
        let score = self.game.score();
        let count = self.game.count().map(|c| {
            let names = |set: &std::collections::BTreeSet<Point>| set.iter().map(ToString::to_string).collect::<Vec<_>>();
            json!({
                "dead": names(&c.dead),
                "proposed": names(&c.proposed),
                "accepted": {"black": c.accepted[0], "white": c.accepted[1]},
                "score": {"black": score.area(Stone::Black), "white": score.area(Stone::White), "komi": score.komi},
            })
        });
        let date = records::utc(self.started).get(0..10).unwrap_or_default().to_owned();
        json!({
            "format": records::FORMAT,
            "game": "go",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {"black": who(Stone::Black), "white": who(Stone::White)},
            "size": self.game.n(),
            "handicap": self.game.handicap(),
            "komi": self.game.komi(),
            "rules": "chinese: area scoring, positional superko, no suicide",
            "first": self.game.first().name(),
            "status": self.status_word(),
            "result": self.game.result(),
            "ending": outcome.map(|o| match o {
                Outcome::Counted { .. } => format!(
                    "counted: Black {}, White {} + {}",
                    score.area(Stone::Black),
                    score.area(Stone::White),
                    score.komi
                ),
                Outcome::Resigned(c) => format!("{} resigned", c.name()),
            }),
            "winner": match outcome {
                Some(Outcome::Counted { winner, .. }) => Some(winner.name()),
                Some(Outcome::Resigned(c)) => Some(c.other().name()),
                None => None,
            },
            "captures": {"black": self.game.captures(Stone::Black), "white": self.game.captures(Stone::White)},
            "count": count,
            "count_steps": self.count_notes.iter().map(|c| json!({"ply": c.ply, "colour": c.colour.name(), "by": c.by, "step": c.step})).collect::<Vec<_>>(),
            "resumed": self.game.resumed(),
            "seconds_used": {
                "black": self.time_used(Stone::Black).as_secs_f32().round(),
                "white": self.time_used(Stone::White).as_secs_f32().round(),
            },
            "takebacks": self.takebacks,
            "moves": moves,
            "sgf": self.game.sgf(&self.sgf_name(Stone::Black), &self.sgf_name(Stone::White), &date),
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
