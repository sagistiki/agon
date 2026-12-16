//! The one live game, shared by the window and the MCP server.
//!
//! Both sides lock the same state. Every change raises its version, wakes whoever waits for
//! a move (`wait_until`), and asks the window to repaint. What happened is also queued as
//! events, which the window turns into sounds and motion.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use chess_core::{Color, Game, Move, MoveError, Outcome, Piece, PieceKind, Square, pgn};
use game_mcp::records::{self, Store};
use serde_json::{Value, json};

/// Who sits on the other side of the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opponent {
    /// A model, through the MCP server.
    Model,
    /// A second person at the same board: both sides are moved by hand.
    Person,
}

/// What a move was, for choosing its sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MoveFacts {
    pub mv: Move,
    pub by: Color,
    /// The piece that moved, as it was before the move (a pawn that promotes is a pawn).
    pub piece: Piece,
    /// What it took and on which square (not `mv.to` for a pawn taken en passant).
    pub captured: Option<(Piece, Square)>,
    pub capture: bool,
    pub castle: bool,
    pub promotion: bool,
    pub check: bool,
    /// Made through the MCP server, not on the board.
    pub by_model: bool,
}

impl MoveFacts {
    /// The facts of a move as the game kept it.
    pub fn of(played: &chess_core::Played, by_model: bool) -> MoveFacts {
        let mv = played.mv;
        let taken_on = if matches!(mv.kind, chess_core::MoveKind::EnPassant) {
            Square::new(mv.to.file(), mv.from.rank())
        } else {
            mv.to
        };
        MoveFacts {
            mv,
            by: played.by,
            piece: Piece::new(played.by, played.piece),
            captured: played.captured.map(|p| (p, taken_on)),
            capture: played.captured.is_some(),
            castle: mv.is_castle(),
            promotion: mv.promotion.is_some(),
            check: played.check,
            by_model,
        }
    }
}

/// Something that happened to the game, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Moved(MoveFacts),
    /// A move was refused (from the board or from the model).
    Refused,
    Started,
    Ended(Outcome),
    /// Stopped in the middle with no result.
    Stopped,
    /// The moves taken back, the last one first.
    TookBack(Vec<MoveFacts>),
    DrawOffered(Color),
    DrawDeclined(Color),
    /// The game's record was written to a file.
    Saved(PathBuf),
}

/// What is kept about each move beside the move itself.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveNote {
    /// How long the side thought before it.
    pub seconds: f32,
    /// Why, in the model's own words, when it gave a reason.
    pub reason: Option<String>,
    pub by_model: bool,
    /// Made by the model playing for the person.
    pub for_you: bool,
}

/// The MCP client on the other end, once it has introduced itself.
#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

pub struct State {
    pub game: Game,
    pub opponent: Opponent,
    /// The side the person at the board plays against a model.
    pub person: Color,
    /// Raised on every change.
    pub version: u64,
    pub events: VecDeque<Event>,
    /// The side that offered a draw and waits for an answer.
    pub draw_offer: Option<Color>,
    /// Time each side has used: White, then Black.
    used: [Duration; 2],
    /// When the side to move started thinking; `None` before the first move and after the end.
    thinking_since: Option<Instant>,
    pub client: Option<Client>,
    /// The model playing for the person, from the second address.
    pub you: Option<game_mcp::seat::ForYou>,
    /// Set while the model playing for the person moves, for its note.
    for_you_now: bool,
    /// One note per move of `game.history()`.
    pub notes: Vec<MoveNote>,
    /// The game was stopped in the middle with no result.
    pub stopped: bool,
    /// The model's name as it gave it (`game_open`), for the record.
    /// The name the model goes by at the board.
    pub model_label: Option<String>,
    /// The model it said it is, for the record.
    pub model_id: Option<String>,
    pub takebacks: u32,
    started: SystemTime,
    /// Where records are saved; `None` keeps everything in memory (tests).
    pub store: Option<Store>,
    /// The view the window was asked to show (a test hook): 3D or flat.
    pub want_three_d: Option<bool>,
}

impl State {
    fn new() -> State {
        State {
            game: Game::new(),
            opponent: Opponent::Model,
            person: Color::White,
            version: 0,
            events: VecDeque::new(),
            draw_offer: None,
            used: [Duration::ZERO; 2],
            thinking_since: None,
            client: None,
            you: None,
            for_you_now: false,
            notes: Vec::new(),
            stopped: false,
            model_label: None,
            model_id: None,
            takebacks: 0,
            started: SystemTime::now(),
            store: None,
            want_three_d: None,
        }
    }

    /// Over by the rules, by resignation or agreement, or stopped.
    pub fn finished(&self) -> bool {
        self.stopped || self.game.is_over()
    }

    fn touch(&mut self) {
        self.version += 1;
    }

    fn push(&mut self, event: Event) {
        self.events.push_back(event);
        // The window drains these every frame; without a window they must not pile up.
        while self.events.len() > 64 {
            self.events.pop_front();
        }
        self.touch();
    }

    /// The side the model plays, when there is a model.
    pub fn model_color(&self) -> Option<Color> {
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

    /// Whether a client spoke to the server in the last ten minutes (a model between two
    /// turns of a conversation is quiet for a while and still there).
    pub fn model_present(&self) -> bool {
        self.client
            .as_ref()
            .is_some_and(|c| c.last_seen.elapsed() < Duration::from_secs(600))
    }

    /// What to call the model: "Claude" for Claude's clients, the client's own name otherwise.
    pub fn model_name(&self) -> String {
        if let Some(label) = &self.model_label {
            return label.clone();
        }
        match &self.client {
            Some(client) if !client.name.to_ascii_lowercase().contains("claude") => {
                let name = client.name.replace(['-', '_'], " ");
                let mut chars = name.chars();
                match chars.next() {
                    Some(first) if name != "unknown" => {
                        first.to_uppercase().collect::<String>() + chars.as_str()
                    }
                    _ => "Claude".to_owned(),
                }
            }
            _ => "Claude".to_owned(),
        }
    }

    /// Time a side has used so far, the running turn included.
    pub fn time_used(&self, color: Color) -> Duration {
        let running = match self.thinking_since {
            Some(since) if self.game.turn() == color && !self.finished() => since.elapsed(),
            _ => Duration::ZERO,
        };
        self.used[color as usize] + running
    }

    fn stop_clock(&mut self) {
        if let Some(since) = self.thinking_since.take() {
            self.used[self.game.turn() as usize] += since.elapsed();
        }
    }

    /// Books what a move made on the board did: the clocks, the events, the end.
    fn after_move(&mut self, mover: Color, by_model: bool, reason: Option<String>) {
        // The mover's time ran until now (`turn` has already passed to the other side).
        let thought = self.thinking_since.take().map_or(Duration::ZERO, |s| s.elapsed());
        self.used[mover as usize] += thought;
        self.notes.push(MoveNote {
            seconds: thought.as_secs_f32(),
            reason,
            by_model,
            for_you: self.for_you_now,
        });
        let played = self.game.last_move().expect("a move was just made");
        // A move for the person came through the server too: it is shown as one not made by hand.
        let facts = MoveFacts::of(played, by_model || self.for_you_now);
        self.draw_offer = None;
        self.push(Event::Moved(facts));
        match self.game.outcome() {
            Some(outcome) => self.ended(outcome),
            None => self.thinking_since = Some(Instant::now()),
        }
    }

    /// The game has a result: tell the window, and keep the record.
    fn ended(&mut self, outcome: Outcome) {
        self.push(Event::Ended(outcome));
        self.autosave();
    }

    /// Keeps the record without a word to the window.
    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.game.history().is_empty()
        {
            let _ = store.save(&self.record());
        }
    }

    /// A move made by hand on the board.
    pub fn board_move(
        &mut self,
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    ) -> Result<(), MoveError> {
        if !self.board_may_move() {
            self.push(Event::Refused);
            return Err(if self.finished() {
                MoveError::GameOver
            } else {
                MoveError::Illegal(format!("{from}{to}"))
            });
        }
        let mover = self.game.turn();
        match self.game.play_squares(from, to, promotion) {
            Ok(_) => {
                self.after_move(mover, false, None);
                Ok(())
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(e)
            }
        }
    }

    /// A move the model wrote. Refused with a reason when it is not the model's to make.
    pub fn model_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let Some(color) = self.model_color() else {
            return Err("this game is between two people at the board; the model has no side in it. \
                        Ask the person to start a game against you (or call game_open)."
                .to_owned());
        };
        if let Some(outcome) = self.game.outcome() {
            return Err(format!("the game is over: {}", outcome.words()));
        }
        if self.stopped {
            return Err("the game was stopped with no result. game_open starts another.".to_owned());
        }
        if self.game.turn() != color {
            return Err(format!(
                "it is not your turn: you play {} and it is {}'s move. Call game_wait.",
                color.name(),
                self.game.turn().name()
            ));
        }
        match self.game.play_text(text) {
            Ok(played) => {
                let san = played.san.clone();
                let reason = reason
                    .map(|r| r.trim().chars().take(600).collect::<String>())
                    .filter(|r| !r.is_empty());
                self.after_move(color, true, reason);
                Ok(san)
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(format!(
                    "{e}. Legal moves: {}",
                    self.game.legal_sans().join(", ")
                ))
            }
        }
    }

    /// The name of the model playing for the person.
    pub fn you_name(&self) -> String {
        self.you.as_ref().map_or("Claude".to_owned(), game_mcp::seat::ForYou::name)
    }

    /// A move the model playing for the person wrote, made for the person's side. Refused
    /// with a reason when it is not the person's to make.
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
        let color = self.person;
        if self.game.turn() != color {
            return Err(format!(
                "it is not your turn: you play {} and it is {}'s move. Call game_wait.",
                color.name(),
                self.game.turn().name()
            ));
        }
        match self.game.play_text(text) {
            Ok(played) => {
                let san = played.san.clone();
                let reason = reason
                    .map(|r| r.trim().chars().take(600).collect::<String>())
                    .filter(|r| !r.is_empty());
                self.for_you_now = true;
                self.after_move(color, false, reason);
                self.for_you_now = false;
                Ok(game_mcp::seat::reword(&san))
            }
            Err(e) => {
                self.push(Event::Refused);
                Err(format!(
                    "{e}. Legal moves: {}",
                    self.game.legal_sans().join(", ")
                ))
            }
        }
    }

    /// Sets the board for a new game.
    pub fn new_game(&mut self, opponent: Opponent, person: Color, game: Game) {
        // A game left in the middle is kept as it stands.
        if !self.finished() {
            self.autosave();
        }
        self.game = game;
        self.opponent = opponent;
        self.person = person;
        self.draw_offer = None;
        self.used = [Duration::ZERO; 2];
        self.thinking_since = None;
        self.notes.clear();
        self.stopped = false;
        self.takebacks = 0;
        self.started = SystemTime::now();
        self.push(Event::Started);
        if let Some(outcome) = self.game.outcome() {
            self.push(Event::Ended(outcome));
        }
    }

    /// Stops the game in the middle with no result (and keeps its record).
    pub fn stop(&mut self) -> bool {
        if self.finished() {
            return false;
        }
        self.stop_clock();
        self.stopped = true;
        self.draw_offer = None;
        self.push(Event::Stopped);
        self.autosave();
        true
    }

    /// Takes back the last move; against a model, back to the person's own last turn (the
    /// model's answer goes with it). Returns how many half moves were taken back.
    pub fn take_back(&mut self) -> usize {
        // Not while a model plays for the person: the board is its until the seat is given back.
        if self.you.is_some() {
            return 0;
        }
        let mut taken = 0;
        if self.stopped {
            return 0;
        }
        let mut undone = Vec::new();
        if let Some(played) = self.game.undo() {
            taken += 1;
            undone.push(MoveFacts::of(&played, false));
            self.notes.pop();
            if self.opponent == Opponent::Model
                && self.game.turn() != self.person
                && let Some(played) = self.game.undo()
            {
                taken += 1;
                undone.push(MoveFacts::of(&played, false));
                self.notes.pop();
            }
        }
        if taken > 0 {
            self.takebacks += 1;
            self.draw_offer = None;
            self.thinking_since = (!self.game.history().is_empty()).then(Instant::now);
            self.push(Event::TookBack(undone));
        }
        taken
    }

    pub fn resign(&mut self, color: Color) -> bool {
        if self.finished() {
            return false;
        }
        self.stop_clock();
        let done = self.game.resign(color);
        if done {
            self.draw_offer = None;
            let outcome = self.game.outcome().expect("just resigned");
            self.ended(outcome);
        }
        done
    }

    /// One side offers a draw. Between two people at one board it is agreed at once.
    pub fn offer_draw(&mut self, by: Color) -> Result<(), String> {
        if self.finished() {
            return Err("the game is over".to_owned());
        }
        if self.opponent == Opponent::Person {
            self.agree_draw();
            return Ok(());
        }
        match self.draw_offer {
            Some(offered) if offered == by => Err("your draw offer is still waiting for an answer".to_owned()),
            // Both sides want it.
            Some(_) => {
                self.agree_draw();
                Ok(())
            }
            None => {
                self.draw_offer = Some(by);
                self.push(Event::DrawOffered(by));
                Ok(())
            }
        }
    }

    /// The side that did not offer answers.
    pub fn answer_draw(&mut self, by: Color, accept: bool) -> Result<(), String> {
        match self.draw_offer {
            Some(offered) if offered != by => {
                if accept {
                    self.agree_draw();
                } else {
                    self.draw_offer = None;
                    self.push(Event::DrawDeclined(by));
                }
                Ok(())
            }
            Some(_) => Err("the offer is your own; the other side answers it".to_owned()),
            None => Err("there is no draw offer to answer".to_owned()),
        }
    }

    fn agree_draw(&mut self) {
        self.stop_clock();
        self.draw_offer = None;
        if self.game.agree_draw() {
            let outcome = self.game.outcome().expect("just agreed");
            self.ended(outcome);
        }
    }

    /// The model's reason for its last move, when it gave one.
    pub fn last_reason(&self) -> Option<&str> {
        self.notes
            .iter()
            .rev()
            .find(|note| note.by_model)
            .and_then(|note| note.reason.as_deref())
    }

    /// "in progress", "finished" or "stopped".
    pub fn status_word(&self) -> &'static str {
        if self.game.is_over() {
            "finished"
        } else if self.stopped {
            "stopped"
        } else {
            "in progress"
        }
    }

    /// The whole game as a record: who played, every move with the position before and
    /// after it, how long it took and why (when the model said), and how it ended.
    pub fn record(&self) -> Value {
        let game = &self.game;
        let who = |color: Color| match self.opponent {
            Opponent::Model if color != self.person => json!({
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
        let history = game.history();
        let mut number = game.start_position().fullmove_number;
        let moves: Vec<Value> = history
            .iter()
            .enumerate()
            .map(|(i, played)| {
                let note = self.notes.get(i);
                let after = history
                    .get(i + 1)
                    .map_or_else(|| game.position(), |next| next.before());
                let before = played.before();
                let balance: i32 = after
                    .pieces()
                    .map(|(_, p)| match p.color {
                        Color::White => p.kind.value(),
                        Color::Black => -p.kind.value(),
                    })
                    .sum();
                let entry = json!({
                    "ply": i + 1,
                    "number": number,
                    "side": played.by.name(),
                    "by": match note {
                        Some(n) if n.by_model => "model",
                        Some(n) if n.for_you => "model for you",
                        _ => "person",
                    },
                    "move": played.san,
                    "uci": played.mv.uci(),
                    "piece": played.piece.name(),
                    "captured": played.captured.map(|p| p.kind.name()),
                    "promotion": played.mv.promotion.map(|k| k.name()),
                    "castle": played.mv.is_castle(),
                    "check": played.check,
                    "seconds": note.map(|n| (f64::from(n.seconds) * 10.0).round() / 10.0),
                    "reason": note.and_then(|n| n.reason.clone()),
                    "legal_moves": before.legal_moves().len(),
                    "fen_before": before.to_fen(),
                    "fen_after": after.to_fen(),
                    // White's material minus Black's after the move, in pawns.
                    "material": balance,
                });
                if played.by == Color::Black {
                    number += 1;
                }
                entry
            })
            .collect();
        let outcome = game.outcome();
        json!({
            "format": records::FORMAT,
            "game": "chess",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {"white": who(Color::White), "black": who(Color::Black)},
            "status": self.status_word(),
            "result": outcome.map_or("*", |o| o.pgn()),
            "ending": outcome.map(|o| o.words()),
            "winner": outcome.and_then(|o| o.winner()).map(|c| c.name()),
            "start_fen": game.start_position().to_fen(),
            "final_fen": game.fen(),
            "seconds_used": {
                "white": self.time_used(Color::White).as_secs_f32().round(),
                "black": self.time_used(Color::Black).as_secs_f32().round(),
            },
            "takebacks": self.takebacks,
            "moves": moves,
            "pgn": self.pgn(),
            "analysis": null,
        })
    }

    /// Writes the record to the store. The same game saved again replaces its file.
    pub fn save_record(&mut self) -> Result<PathBuf, String> {
        let Some(store) = self.store.clone() else {
            return Err("this session keeps no records".to_owned());
        };
        let path = store.save(&self.record()).map_err(|e| e.to_string())?;
        self.push(Event::Saved(path.clone()));
        Ok(path)
    }

    /// The game as PGN, with the two sides named.
    pub fn pgn(&self) -> String {
        let (person, other) = match self.opponent {
            Opponent::Model => ("Person".to_owned(), self.model_name()),
            Opponent::Person => ("Person".to_owned(), "Person".to_owned()),
        };
        let (white, black) = match self.person {
            Color::White => (person, other),
            Color::Black => (other, person),
        };
        pgn::write(
            &self.game,
            &pgn::Tags {
                event: "MCP Games: chess".to_owned(),
                site: "The board on this computer".to_owned(),
                // "2026-12-14T21:18:46Z" to PGN's "2026.12.14".
                date: records::utc(self.started)[..10].replace('-', "."),
                white,
                black,
                ..Default::default()
            },
        )
    }
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    /// Asks the window for a frame; set once the window exists.
    repaint: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

/// A handle on the live game. Clone it freely.
#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

/// The locked state. When it is dropped after a change, waiters are woken and the window
/// is asked to repaint.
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
            let repaint = self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(repaint) = repaint.as_ref() {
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

    /// How the window is asked for a frame after a change made elsewhere.
    pub fn on_change(&self, repaint: impl Fn() + Send + Sync + 'static) {
        *self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(repaint));
    }

    /// Waits until `ready` says so or the time runs out; returns whether it became ready.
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
        state.touch();
    }

    /// The person takes their seat back.
    pub fn you_leave(&self) {
        let mut state = self.lock();
        if state.you.take().is_some() {
            state.touch();
        }
    }

    /// Notes that the client spoke, and who it is when it says so.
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
        // Showing up is a change the window shows; being seen again is not.
        if !was_present || introduced.is_some() {
            state.touch();
        }
    }
}
