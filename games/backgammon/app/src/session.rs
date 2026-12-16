//! The one live game of backgammon, shared by the window and the server.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use backgammon_core::{Board, Dice, Game, Happening, Outcome, Place, Side, Step};
use game_mcp::records::{self, Store};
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
    Rolled(Side, Dice),
    Moved { side: Side, step: Step, by_model: bool },
    /// A roll that allowed nothing: whose, and the dice.
    NoMove(Side, Dice),
    Refused,
    /// A new game, with the board it starts from.
    Started(Board),
    Ended(Outcome),
    Stopped,
    /// The step that was taken back, and whose it was.
    TookBack(Side, Step),
    Saved(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

/// What is kept about a turn beside its moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurnNote {
    pub seconds: f32,
    pub reason: Option<String>,
    pub by_model: bool,
    /// Played by the model playing for the person.
    pub for_you: bool,
}

pub struct State {
    pub game: Game,
    pub opponent: Opponent,
    /// The side the person at the board plays against a model.
    pub person: Side,
    pub version: u64,
    pub events: VecDeque<Event>,
    /// One note for each turn of `game.turns()`.
    pub notes: Vec<TurnNote>,
    /// The note of the turn under way.
    current: TurnNote,
    thinking_since: Instant,
    used: [Duration; 2],
    pub client: Option<Client>,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person moves, for the note of the turn.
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
    /// A press on the board the window was asked to make, as the side below counts (a test hook).
    pub want_press: Option<Place>,
}

fn seed() -> u64 {
    let now = game_luck::fresh_seed();
    now ^ 0x9E37_79B9_7F4A_7C15
}

/// A board as one line, each side in its own point numbers:
/// "white 24:2 13:5 8:3 6:5 bar:0 off:0 | black 24:2 13:5 8:3 6:5 bar:0 off:0".
pub fn board_line(board: &Board) -> String {
    let side_line = |side: Side| {
        let points: Vec<String> = (1..=24u8)
            .rev()
            .filter(|p| board.count(side, *p) > 0)
            .map(|p| format!("{p}:{}", board.count(side, p)))
            .collect();
        let mut line = side.name().to_owned();
        for point in &points {
            line.push(' ');
            line.push_str(point);
        }
        format!("{line} bar:{} off:{}", board.bar(side), board.off(side))
    };
    format!("{} | {}", side_line(Side::White), side_line(Side::Black))
}

/// The steps a move made, as written: "24/18 13/11".
fn played_words(happened: &[Happening]) -> String {
    let played: Vec<String> = happened
        .iter()
        .filter_map(|h| match h {
            Happening::Moved(_, step) => Some(step.to_string()),
            _ => None,
        })
        .collect();
    played.join(" ")
}

impl State {
    fn new() -> State {
        let mut state = State {
            game: Game::new(seed()),
            opponent: Opponent::Model,
            person: Side::White,
            version: 0,
            events: VecDeque::new(),
            notes: Vec::new(),
            current: TurnNote::default(),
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
        };
        state.current.by_model = state.model_side() == Some(state.game.turn());
        state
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

    /// Books what the game says happened after a step by `mover`.
    fn after(&mut self, mover: Side, happened: Vec<Happening>, by_model: bool) {
        let turns_before = self.notes.len();
        if self.for_you_now {
            self.current.for_you = true;
        }
        for h in happened {
            match h {
                // A step for the person came through the server too: it is shown as one not made by hand.
                Happening::Moved(side, step) => self.push(Event::Moved {
                    side,
                    step,
                    by_model: by_model || self.for_you_now,
                }),
                Happening::Rolled(side, dice) => self.push(Event::Rolled(side, dice)),
                Happening::NoMove(side, dice) => self.push(Event::NoMove(side, dice)),
                Happening::Ended(outcome) => self.push(Event::Ended(outcome)),
            }
        }
        // Turns that closed: the mover's own first, then any that passed with no move.
        let closed = self.game.turns().len();
        if closed > turns_before {
            let thought = self.thinking_since.elapsed();
            self.used[mover as usize] += thought;
            self.thinking_since = Instant::now();
            let mut note = std::mem::take(&mut self.current);
            note.seconds = thought.as_secs_f32();
            self.notes.push(note);
            while self.notes.len() < closed {
                let side = self.game.turns()[self.notes.len()].side;
                self.notes.push(TurnNote {
                    seconds: 0.0,
                    reason: None,
                    by_model: self.model_side() == Some(side),
                    // A turn that passed with no move was played by no one.
                    for_you: false,
                });
            }
            self.current = TurnNote {
                by_model: self.model_side() == Some(self.game.turn()),
                ..Default::default()
            };
        }
        if self.game.is_over() {
            self.autosave();
        }
    }

    /// A step made by hand on the board.
    pub fn board_step(&mut self, from: Place, to: Place) -> bool {
        if !self.board_may_move() {
            self.push(Event::Refused);
            return false;
        }
        let mover = self.game.turn();
        match self.game.find_step(from, to) {
            Some(step) => {
                let happened = self.game.step(step).unwrap_or_default();
                self.after(mover, happened, false);
                true
            }
            None => {
                self.push(Event::Refused);
                false
            }
        }
    }

    /// What the model wrote: one step or a whole turn. Refused with a reason when it is not
    /// the model's to make.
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
            Ok(happened) => {
                self.add_reason(reason);
                self.current.by_model = true;
                let played = played_words(&happened);
                self.after(side, happened, true);
                Ok(played)
            }
            Err(e) => {
                self.push(Event::Refused);
                let legal = crate::live::step_names(&self.game.legal_steps());
                Err(format!("{e}. You may play now: {}", legal.join(", ")))
            }
        }
    }

    /// A reason given with a step or a turn joins the reasons of the turn under way.
    fn add_reason(&mut self, reason: Option<&str>) {
        if let Some(reason) = reason.map(str::trim).filter(|r| !r.is_empty()) {
            let reason: String = reason.chars().take(600).collect();
            self.current.reason = Some(match self.current.reason.take() {
                Some(earlier) => format!("{earlier} {reason}"),
                None => reason,
            });
        }
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// What the model playing for the person wrote: one step or a whole turn, played for the
    /// person's side with the dice the game rolled for it. Refused with a reason when it is not
    /// the person's to make.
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
            Ok(happened) => {
                self.add_reason(reason);
                let played = played_words(&happened);
                self.for_you_now = true;
                self.after(side, happened, false);
                self.for_you_now = false;
                Ok(game_mcp::seat::reword(&played))
            }
            Err(e) => {
                self.push(Event::Refused);
                let legal = crate::live::step_names(&self.game.legal_steps());
                Err(format!("{e}. You may play now: {}", legal.join(", ")))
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
        self.current = TurnNote {
            by_model: self.model_side() == Some(self.game.turn()),
            ..Default::default()
        };
        self.push(Event::Started(self.game.board().clone()));
        let (turn, dice) = (self.game.turn(), self.game.dice());
        self.push(Event::Rolled(turn, dice));
    }

    /// Takes back the last step of the turn under way.
    pub fn take_back(&mut self) -> bool {
        if self.finished() || !self.board_may_move() {
            return false;
        }
        let Some(step) = self.game.steps_this_turn().last().copied() else {
            return false;
        };
        if !self.game.undo_step() {
            return false;
        }
        self.takebacks += 1;
        self.push(Event::TookBack(self.game.turn(), step));
        true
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

    /// The model's reason for its last finished turn, when it gave one.
    pub fn last_reason(&self) -> Option<&str> {
        self.notes
            .iter()
            .rev()
            .find(|n| n.by_model)
            .and_then(|n| n.reason.as_deref())
    }

    /// The whole game as a record: every turn with its roll, its moves, who made them, how
    /// long they took and why, and the position before it.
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
            .turns()
            .iter()
            .enumerate()
            .map(|(i, turn)| {
                let note = self.notes.get(i);
                json!({
                    "ply": i + 1,
                    "side": turn.side.name(),
                    "by": match note {
                        Some(n) if n.by_model => "model",
                        Some(n) if n.for_you => "model for you",
                        _ => "person",
                    },
                    "dice": [turn.dice.0, turn.dice.1],
                    // Written in the mover's own point numbers.
                    "move": turn.notation(),
                    "hits": turn.steps.iter().filter(|s| s.hit).count(),
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                    "first_steps_allowed": turn.before.legal_steps(turn.side, &turn.dice.to_play()).len(),
                    "pips_before": {"white": turn.before.pips(Side::White), "black": turn.before.pips(Side::Black)},
                    // Each side in its own point numbers.
                    "board_before": board_line(&turn.before),
                })
            })
            .collect();
        let outcome = self.game.outcome();
        json!({
            "format": records::FORMAT,
            "game": "backgammon",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {"white": who(Side::White), "black": who(Side::Black)},
            "status": self.status_word(),
            "result": match outcome {
                Some(o) if o.winner == Side::White => format!("{}-0", o.points()),
                Some(o) => format!("0-{}", o.points()),
                None => "*".to_owned(),
            },
            "ending": outcome.map(|o| o.words()),
            "winner": outcome.map(|o| o.winner.name()),
            "points": outcome.map(|o| o.points()),
            "dice_seed": self.game.seed(),
            "opening_rolls": self.game.opening_rolls().iter().map(|d| json!([d.0, d.1])).collect::<Vec<_>>(),
            "final_board": board_line(self.game.board()),
            "pips": {"white": self.game.board().pips(Side::White), "black": self.game.board().pips(Side::Black)},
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
            && !self.game.turns().is_empty()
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
