//! The one live game of checkers, shared by the window and the server.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use checkers_core::{Board, Game, Move, Outcome, Piece, Played, Rules, Side};
use game_mcp::records::{self, Store};
use serde_json::{Value, json};

/// Who sits on the other side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opponent {
    Model,
    /// A second person at the same board.
    Person,
}

/// A move as it was made, for the window to show and sound.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Moved {
    pub side: Side,
    pub mv: Move,
    /// The piece as it was before the move.
    pub piece: Piece,
    /// The pieces it took, in the order taken.
    pub took: Vec<Piece>,
    pub by_model: bool,
}

impl Moved {
    pub fn of(played: &Played, by_model: bool) -> Moved {
        Moved {
            side: played.side,
            mv: played.mv.clone(),
            piece: played.piece,
            took: played.took.clone(),
            by_model,
        }
    }
}

/// Something that happened, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Moved(Moved),
    Refused,
    /// A new game, with the board it starts from.
    Started(Board),
    Ended(Outcome),
    Stopped,
    /// The moves taken back, the last one first.
    TookBack(Vec<Moved>),
    Saved(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

/// What is kept about a move beside the move itself.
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
    /// The side the person at the board plays against a model.
    pub person: Side,
    pub version: u64,
    pub events: VecDeque<Event>,
    /// One note for each move of the game's history.
    pub notes: Vec<MoveNote>,
    thinking_since: Instant,
    used: [Duration; 2],
    pub client: Option<Client>,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person moves, for its note.
    for_you_now: bool,
    pub stopped: bool,
    /// The name the model goes by at the board.
    pub model_label: Option<String>,
    /// The model it said it is, for the record.
    pub model_id: Option<String>,
    pub takebacks: u32,
    started: SystemTime,
    pub store: Option<Store>,
    /// The view the window was asked to show (a test hook).
    pub want_three_d: Option<bool>,
    /// A press on a square the window was asked to make (a test hook).
    pub want_press: Option<checkers_core::Square>,
}

/// A board as one line, each side's pieces with a K before a king:
/// "white a1 c1 Kd4 | black b8 h6".
pub fn board_line(board: &Board) -> String {
    let side_line = |side: Side| {
        let mut line = side.name().to_owned();
        for (sq, piece) in board.pieces().filter(|(_, p)| p.side == side) {
            line.push(' ');
            if piece.king {
                line.push('K');
            }
            line.push_str(&sq.to_string());
        }
        line
    };
    format!("{} | {}", side_line(Side::White), side_line(Side::Black))
}

impl State {
    fn new() -> State {
        State {
            game: Game::new(Rules::Flying),
            opponent: Opponent::Model,
            person: Side::White,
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
            want_press: None,
        }
    }

    fn push(&mut self, event: Event) {
        self.events.push_back(event);
        while self.events.len() > 96 {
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

    /// Whether the person at the board may move the side whose turn it is. Not while a model
    /// plays for them: the board holds still.
    pub fn board_may_move(&self) -> bool {
        !self.finished()
            && self.you.is_none()
            && match self.opponent {
                Opponent::Person => true,
                Opponent::Model => self.game.turn() == self.person,
            }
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
        let running = if self.game.turn() == side && !self.finished() {
            self.thinking_since.elapsed()
        } else {
            Duration::ZERO
        };
        self.used[side as usize] + running
    }

    /// Books a move just made.
    fn after(&mut self, by_model: bool, reason: Option<&str>) {
        let played = self.game.history().last().expect("a move was just made").clone();
        let thought = self.thinking_since.elapsed();
        self.used[played.side as usize] += thought;
        self.thinking_since = Instant::now();
        self.notes.push(MoveNote {
            seconds: thought.as_secs_f32(),
            reason: reason
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .map(|r| r.chars().take(600).collect()),
            by_model,
            for_you: self.for_you_now,
        });
        // A move for the person came through the server too: it is shown as one not made by hand.
        self.push(Event::Moved(Moved::of(&played, by_model || self.for_you_now)));
        if let Some(outcome) = self.game.outcome() {
            self.push(Event::Ended(outcome));
            self.autosave();
        }
    }

    /// A move made by hand on the board.
    pub fn board_move(&mut self, mv: &Move) -> bool {
        if !self.board_may_move() || self.game.play(mv).is_err() {
            self.push(Event::Refused);
            return false;
        }
        self.after(false, None);
        true
    }

    /// What the model wrote. Refused with a reason when it is not the model's to make.
    pub fn model_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let Some(side) = self.model_side() else {
            return Err("this game is between two people at the board; the model has no side in it. \
                        game_open starts one against you."
                .to_owned());
        };
        if let Some(outcome) = self.game.outcome() {
            return Err(format!("the game is over: {}", outcome.words()));
        }
        if self.stopped {
            return Err("the game was stopped with no result. game_open starts another.".to_owned());
        }
        if self.game.turn() != side {
            return Err(format!(
                "it is not your turn: you play {} and it is {}'s move. Call game_wait.",
                side.name(),
                self.game.turn().name()
            ));
        }
        match self.game.play_text(text) {
            Ok(mv) => {
                self.after(true, reason);
                Ok(mv.to_string())
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(format!("{e}. You may play: {}", crate::live::move_names(&self.game).join(", ")))
            }
        }
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote, made for the person's side. Refused with
    /// a reason when it is not the person's to make.
    pub fn you_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        if self.opponent != Opponent::Model {
            return Err(game_mcp::seat::TWO_PEOPLE.to_owned());
        }
        if let Some(outcome) = self.game.outcome() {
            return Err(format!("the game is over: {}", outcome.words()));
        }
        if self.stopped {
            return Err("the game was stopped with no result.".to_owned());
        }
        let side = self.person;
        if self.game.turn() != side {
            return Err(format!(
                "it is not your turn: you play {} and it is {}'s move. Call game_wait.",
                side.name(),
                self.game.turn().name()
            ));
        }
        match self.game.play_text(text) {
            Ok(mv) => {
                self.for_you_now = true;
                self.after(false, reason);
                self.for_you_now = false;
                Ok(game_mcp::seat::reword(&mv.to_string()))
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(format!("{e}. You may play: {}", crate::live::move_names(&self.game).join(", ")))
            }
        }
    }

    /// Sets the board for a new game.
    pub fn new_game(&mut self, opponent: Opponent, person: Side, game: Game) {
        if !self.finished() {
            self.autosave();
        }
        self.game = game;
        self.opponent = opponent;
        self.person = person;
        self.notes.clear();
        self.used = [Duration::ZERO; 2];
        self.thinking_since = Instant::now();
        self.stopped = false;
        self.takebacks = 0;
        self.started = SystemTime::now();
        self.push(Event::Started(self.game.board().clone()));
    }

    /// Takes back the person's last move (and the model's reply, if it came after it).
    pub fn take_back(&mut self) -> usize {
        // Not while a model plays for the person: the board is its until the seat is given back.
        if self.you.is_some() {
            return 0;
        }
        if self.stopped {
            return 0;
        }
        let mut undone = Vec::new();
        if let Some(played) = self.game.undo() {
            undone.push(Moved::of(&played, false));
            self.notes.pop();
            if self.opponent == Opponent::Model
                && self.game.turn() != self.person
                && let Some(played) = self.game.undo()
            {
                undone.push(Moved::of(&played, false));
                self.notes.pop();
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

    /// The model's reason for its last move, when it gave one.
    pub fn last_reason(&self) -> Option<&str> {
        self.notes
            .iter()
            .rev()
            .find(|n| n.by_model)
            .and_then(|n| n.reason.as_deref())
    }

    /// The whole game as a record.
    pub fn record(&self) -> Value {
        let who = |side: Side| match self.opponent {
            Opponent::Model if side != self.person => json!({
                "kind": "model",
                "name": self.model_name(),
                "model": self.model_id,
                "client": self.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
            }),
            _ if self.notes.iter().any(|n| n.for_you) => {
                json!({"kind": "person", "name": "Person", "played_for_by": self.you_name()})
            }
            _ => json!({"kind": "person", "name": "Person"}),
        };
        let moves: Vec<Value> = self
            .game
            .history()
            .iter()
            .enumerate()
            .map(|(i, played)| {
                let note = self.notes.get(i);
                json!({
                    "ply": i + 1,
                    "side": played.side.name(),
                    "by": match note {
                        Some(n) if n.by_model => "model",
                        Some(n) if n.for_you => "model for you",
                        _ => "person",
                    },
                    "move": played.mv.to_string(),
                    "took": played.took.len(),
                    "crowned": played.mv.crowns,
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                    "moves_allowed": played.choices,
                    "board_before": board_line(&played.before),
                })
            })
            .collect();
        let outcome = self.game.outcome();
        let count = |side: Side| {
            let (men, kings) = self.game.board().count(side);
            json!({"men": men, "kings": kings})
        };
        let (start, first) = self.game.start();
        json!({
            "format": records::FORMAT,
            "game": "checkers",
            "rules": self.game.rules().name(),
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {"white": who(Side::White), "black": who(Side::Black)},
            "status": self.status_word(),
            "result": match outcome.map(|o| o.winner) {
                Some(Some(Side::White)) => "1-0",
                Some(Some(Side::Black)) => "0-1",
                Some(None) => "1/2-1/2",
                None => "*",
            },
            "ending": outcome.map(|o| o.words()),
            "winner": outcome.and_then(|o| o.winner).map(Side::name),
            "start": board_line(start),
            "first": first.name(),
            "final_board": board_line(self.game.board()),
            "pieces": {"white": count(Side::White), "black": count(Side::Black)},
            "seconds_used": {
                "white": self.time_used(Side::White).as_secs_f32().round(),
                "black": self.time_used(Side::Black).as_secs_f32().round(),
            },
            "takebacks": self.takebacks,
            "moves": moves,
            "analysis": null,
        })
    }

    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.game.history().is_empty()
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
