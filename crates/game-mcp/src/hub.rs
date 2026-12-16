//! One server for every game: the same few tools whichever game is open.
//!
//! A game gives the hub a [`LiveGame`]: its state as words and as a picture, how a move is
//! made, what else may be done now, its record. The hub turns that into the tools a model
//! sees (`game_list`, `game_open`, `game_state`, `game_picture`, `game_move`, `game_wait`,
//! `game_action`, `game_record`, `game_records`, `game_analysis`, `game_help`) and keeps
//! which game is open, which the window shows too.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::records::Store;
use crate::{CallError, Host, HttpReply, ServerInfo, Tool, ToolOutput, arg_str, require_str};

/// The port the window listens on unless `AGON_PORT` says otherwise.
pub const DEFAULT_PORT: u16 = 7878;

pub fn port() -> u16 {
    std::env::var("AGON_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// A game as the list shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameInfo {
    /// The name the tools take: "chess".
    pub id: &'static str,
    pub title: &'static str,
    /// What it is, in a line. Never how to play it well.
    pub about: &'static str,
    /// It can be played now (the others are on their way).
    pub ready: bool,
}

/// Something a game lets the model do now besides moving: resign, offer a draw, roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    pub name: &'static str,
    pub about: &'static str,
}

/// A game the hub can serve. Every method may be called from the server's threads.
pub trait LiveGame: Send + Sync {
    fn info(&self) -> GameInfo;

    /// How moves are written and what the state shows: the game's page of the skill tree.
    /// How to use the tools, never how to win.
    fn help(&self) -> &'static str;

    /// Everything the model needs to choose a move, as words.
    fn state(&self) -> String;

    /// The same as a small PNG about `size` pixels wide, with a line of words.
    fn picture(&self, size: u32) -> (String, Vec<u8>);

    /// Starts a new game. `options` holds `play_as`, `model` and `setup` when given.
    fn start(&self, options: &Value) -> Result<String, String>;

    /// The model's move, with its reason. `Err` says why it was refused.
    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String>;

    /// Waits until the model has something to do or the game is over; false on time out.
    fn wait(&self, timeout: Duration) -> bool;

    /// What `game_action` takes right now.
    fn actions(&self) -> Vec<Action>;

    fn act(&self, action: &str) -> Result<String, String>;

    /// The whole game as a record.
    fn record(&self) -> Value;

    /// Writes the record to the game's store.
    fn save(&self) -> Result<PathBuf, String>;

    fn store(&self) -> Option<Store>;

    /// What the model is called in records.
    fn model_name(&self) -> String;

    /// A client spoke (and, with a name, introduced itself).
    fn seen(&self, introduced: Option<(&str, &str)>);

    /// The model has left this game's seat: the person entered it from the menu. The game
    /// forgets who was playing it, so its screen offers to connect a model again.
    fn forget(&self) {}

    /// The game's picture goes back with every move, so a model that plays by looking needs no
    /// second call (Flash: each move is followed by a look).
    // ---- several models at one table (each client's session its own seat) ----

    /// How many models may sit at this game at once (2–4 player tables have more than one).
    fn model_seats(&self) -> usize {
        1
    }

    /// The state as the model at model seat `seat` (0 is the first) reads it.
    fn state_at(&self, _seat: usize) -> String {
        self.state()
    }

    fn picture_at(&self, _seat: usize, size: u32) -> (String, Vec<u8>) {
        self.picture(size)
    }

    fn play_at(&self, _seat: usize, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.play(text, reason)
    }

    fn wait_at(&self, _seat: usize, timeout: Duration) -> bool {
        self.wait(timeout)
    }

    fn actions_at(&self, _seat: usize) -> Vec<Action> {
        self.actions()
    }

    fn act_at(&self, _seat: usize, action: &str) -> Result<String, String> {
        self.act(action)
    }

    /// The model at `seat` said who it is, or is still there.
    fn seen_at(&self, _seat: usize, introduced: Option<(&str, &str)>) {
        self.seen(introduced)
    }

    /// A model opening this game sits at a free seat of a table in progress instead of starting
    /// a new game: the seat it takes, or `None` to start anew. `already`: the seat this model's
    /// session holds at this game.
    fn join(&self, _already: Option<usize>, _options: &Value) -> Option<usize> {
        None
    }

    /// A model opening a full table that has not begun play: the table deals again with one
    /// more seat and this model sits there; the seat, or `None` when it cannot grow.
    fn grow(&self, _options: &Value) -> Option<usize> {
        None
    }

    // ---- the seat for the person (a second model playing in their place) ----

    /// Whether a model may sit in the person's seat at this game.
    fn has_your_seat(&self) -> bool {
        false
    }

    /// The state as the model playing for the person reads it.
    fn your_state(&self) -> String {
        NO_YOUR_SEAT.to_owned()
    }

    /// The picture from the person's side.
    fn your_picture(&self, size: u32) -> (String, Vec<u8>) {
        self.picture(size)
    }

    /// The model playing for the person makes the person's move.
    fn your_play(&self, _text: &str, _reason: Option<&str>) -> Result<String, String> {
        Err(NO_YOUR_SEAT.to_owned())
    }

    /// Waits until it is the person's side to move (or the game is over).
    fn your_wait(&self, _timeout: Duration) -> bool {
        true
    }

    /// The model playing for the person said who it is, or is still there.
    fn your_seen(&self, _introduced: Option<(&str, &str)>, _name: Option<&str>) {}

    /// The model playing for the person left: the person has their seat back.
    fn your_leave(&self) {}

    fn picture_after_move(&self) -> bool {
        false
    }

    /// Whether the model may read the record of a game still being played. False where what
    /// was played is each player's own memory, as at a real table (cards gone by, a hidden
    /// fleet): the record opens when the game is over.
    fn record_while_playing(&self) -> bool {
        true
    }

    /// Test hooks of the game's own, under `/debug/`.
    fn debug(&self, _path: &str, _query: &str) -> Option<HttpReply> {
        None
    }
}

/// What the tools say about themselves beyond one game: the top of the skill tree.
#[derive(Clone, Copy, Debug)]
pub struct Skills {
    /// The loop of play and every tool.
    pub tools: &'static str,
    /// Records and how an analysis is written.
    pub study: &'static str,
}

struct Shared {
    games: Vec<Arc<dyn LiveGame>>,
    /// Games listed but not built yet.
    soon: Vec<GameInfo>,
    skills: Skills,
    /// The game on the screen: an index into `games`.
    open: Mutex<Option<usize>>,
    changed: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    /// A picture of the window that was asked for (a test hook).
    screenshot: Mutex<Option<PathBuf>>,
    /// The name the model last chose for itself at the board; kept for its next games.
    /// The name each client session last chose for itself ("" for a client with no session).
    names: Mutex<std::collections::HashMap<String, String>>,
    /// The game a model sits at: the one it opened. Entering a game from the menu leaves the
    /// seat empty until a model opens that game itself.
    seated: Mutex<Option<usize>>,
    /// The client that last said who it is (name and version), for the game it opens.
    client: Mutex<Option<(String, String)>>,
    /// The game a model sits at for the person, from the second address.
    seated_you: Mutex<Option<usize>>,
    /// The client at the second address, and the name it chose.
    you_client: Mutex<Option<(String, String)>>,
    you_name: Mutex<Option<String>>,
    /// Each client session's model seat at the game models sit at (tables of several models).
    sessions: Mutex<std::collections::HashMap<String, usize>>,
    /// The sessions at `/mcp` that sit in the person's seat: asked to, or with no other seat.
    you_sessions: Mutex<std::collections::HashSet<String>>,
    /// Each session's client (name and version) and when it last called.
    session_clients: Mutex<std::collections::HashMap<String, (String, String)>>,
    last_call: Mutex<std::collections::HashMap<String, Instant>>,
    /// When the last move was made, so two models play at a pace a person can follow.
    last_move: Mutex<Option<Instant>>,
    /// How long after the last move the next one waits when both seats are models.
    pace: Mutex<Duration>,
    debug: bool,
}

/// The games and which one is open. Clone it freely: the window and the server share it.
#[derive(Clone)]
pub struct Hub {
    shared: Arc<Shared>,
}

impl Hub {
    pub fn new(games: Vec<Arc<dyn LiveGame>>, soon: Vec<GameInfo>, skills: Skills) -> Hub {
        Hub {
            shared: Arc::new(Shared {
                games,
                soon,
                skills,
                open: Mutex::new(None),
                changed: Mutex::new(None),
                screenshot: Mutex::new(None),
                names: Mutex::new(std::collections::HashMap::new()),
                seated: Mutex::new(None),
                client: Mutex::new(None),
                seated_you: Mutex::new(None),
                you_client: Mutex::new(None),
                you_name: Mutex::new(None),
                last_move: Mutex::new(None),
                sessions: Mutex::new(std::collections::HashMap::new()),
                you_sessions: Mutex::new(std::collections::HashSet::new()),
                session_clients: Mutex::new(std::collections::HashMap::new()),
                last_call: Mutex::new(std::collections::HashMap::new()),
                pace: Mutex::new(PACE),
                debug: std::env::var("AGON_DEBUG").is_ok_and(|v| v == "1"),
            }),
        }
    }

    /// How the window is told that the open game changed.
    pub fn on_change(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.shared.changed.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
    }

    fn notify(&self) {
        if let Some(f) = self.shared.changed.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            f();
        }
    }

    /// Every game, the ready ones first.
    pub fn catalogue(&self) -> Vec<GameInfo> {
        self.shared
            .games
            .iter()
            .map(|g| g.info())
            .chain(self.shared.soon.iter().copied())
            .collect()
    }

    pub fn game(&self, id: &str) -> Option<Arc<dyn LiveGame>> {
        self.shared.games.iter().find(|g| g.info().id == id).cloned()
    }

    pub fn games(&self) -> &[Arc<dyn LiveGame>] {
        &self.shared.games
    }

    /// The id of the game on the screen.
    pub fn opened(&self) -> Option<&'static str> {
        let open = *self.shared.open.lock().unwrap_or_else(|e| e.into_inner());
        open.map(|i| self.shared.games[i].info().id)
    }

    fn open_game(&self) -> Option<Arc<dyn LiveGame>> {
        let open = *self.shared.open.lock().unwrap_or_else(|e| e.into_inner());
        open.map(|i| self.shared.games[i].clone())
    }

    /// Puts a game on the screen; false when there is no such game.
    pub fn open(&self, id: &str) -> bool {
        let Some(index) = self.shared.games.iter().position(|g| g.info().id == id) else {
            return false;
        };
        *self.shared.open.lock().unwrap_or_else(|e| e.into_inner()) = Some(index);
        self.notify();
        true
    }

    /// The person enters a game from the menu: it goes on the screen with its seat empty. Any
    /// model, the one playing before too, sits down again by opening that game itself; until
    /// then the game's screen offers to connect one. A new game started on the game's own
    /// screen keeps the model in its seat.
    pub fn enter(&self, id: &str) -> bool {
        let Some(index) = self.shared.games.iter().position(|g| g.info().id == id) else {
            return false;
        };
        *self.shared.seated.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.shared.names.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).clear();
        // The seat for the person empties too: the person sits down themselves.
        self.shared.you_sessions.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let you = self.shared.seated_you.lock().unwrap_or_else(|e| e.into_inner()).take();
        *self.shared.you_name.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(i) = you {
            self.shared.games[i].your_leave();
        }
        self.shared.games[index].forget();
        self.shared.games[index].your_leave();
        self.open(id)
    }

    /// The person let the model go: the seat at the open game is empty and the model forgotten;
    /// the game stays as it is. A model that comes back opens the game anew.
    pub fn unseat(&self) {
        *self.shared.seated.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.shared.names.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let open = *self.shared.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = open {
            self.shared.games[i].forget();
        }
        self.notify();
    }

    /// Whether the client answering now sits in the person's seat from `/mcp`.
    fn is_you_session(&self) -> bool {
        self.shared.you_sessions.lock().unwrap_or_else(|e| e.into_inner()).contains(&client_key())
    }

    /// Whether the client answering now holds a seat at the table models sit at.
    fn key_mapped(&self) -> bool {
        self.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&client_key())
    }

    /// Whether another client than this one sits at the game, and called in the last ten minutes.
    fn another_model_at(&self, id: &str) -> bool {
        let me = client_key();
        if self.seated() != Some(id) {
            return false;
        }
        let sessions = self.shared.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let last = self.shared.last_call.lock().unwrap_or_else(|e| e.into_inner());
        sessions.keys().any(|s| *s != me && last.get(s).is_some_and(|t| t.elapsed() < Duration::from_secs(600)))
    }

    /// Whether a model sits on each side of the person's board at this game.
    fn two_models_at(&self, id: &str) -> bool {
        self.seated() == Some(id) && self.seated_you() == Some(id)
    }

    /// The model seat of the session answering now (0 when it has none).
    fn session_seat(&self) -> usize {
        crate::client::current().and_then(|s| self.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(&s).copied()).unwrap_or(0)
    }

    /// Whether the session answering now has a seat: `None` for a client with no session.
    fn session_mapped(&self) -> Option<bool> {
        let session = crate::client::current()?;
        Some(self.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&session))
    }

    fn sit_session(&self, seat: usize) {
        self.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).insert(client_key(), seat);
    }

    /// The game a model sits at, if any.
    pub fn seated(&self) -> Option<&'static str> {
        let seated = *self.shared.seated.lock().unwrap_or_else(|e| e.into_inner());
        seated.map(|i| self.shared.games[i].info().id)
    }

    /// The game a model plays for the person, if any.
    pub fn seated_you(&self) -> Option<&'static str> {
        let seated = *self.shared.seated_you.lock().unwrap_or_else(|e| e.into_inner());
        seated.map(|i| self.shared.games[i].info().id)
    }

    fn seat_you(&self, id: &str) {
        let index = self.shared.games.iter().position(|g| g.info().id == id);
        let before = std::mem::replace(&mut *self.shared.seated_you.lock().unwrap_or_else(|e| e.into_inner()), index);
        // The game it leaves is the person's again.
        if let Some(i) = before
            && before != index
        {
            self.shared.games[i].your_leave();
        }
        self.notify();
    }

    /// The person takes their seat back from the model playing for them.
    pub fn unseat_you(&self) {
        self.shared.you_sessions.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let seated = self.shared.seated_you.lock().unwrap_or_else(|e| e.into_inner()).take();
        *self.shared.you_name.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(i) = seated {
            self.shared.games[i].your_leave();
        }
        self.notify();
    }

    /// How long after the last move the next waits when both seats are models (a test hook).
    pub fn set_pace(&self, pace: Duration) {
        *self.shared.pace.lock().unwrap_or_else(|e| e.into_inner()) = pace;
    }

    /// With both seats taken by models at the same game, a move waits until the pace after the
    /// last one, so the person sees every move.
    fn pace(&self) {
        // Two models at the person's board: one for them and one against, or several at a table.
        let both = (self.seated().is_some() && self.seated() == self.seated_you()) || self.open_game().is_some_and(|g| g.model_seats() > 1);
        let last = *self.shared.last_move.lock().unwrap_or_else(|e| e.into_inner());
        let pace = *self.shared.pace.lock().unwrap_or_else(|e| e.into_inner());
        if both && let Some(at) = last {
            let wait = pace.saturating_sub(at.elapsed());
            if !wait.is_zero() {
                std::thread::sleep(wait);
            }
        }
    }

    fn moved(&self) {
        *self.shared.last_move.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }

    fn seat(&self, id: &str) {
        let index = self.shared.games.iter().position(|g| g.info().id == id);
        *self.shared.seated.lock().unwrap_or_else(|e| e.into_inner()) = index;
    }

    /// Back to the home screen.
    pub fn close(&self) {
        *self.shared.open.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.notify();
    }

    /// The picture of the window that was asked for, once.
    pub fn take_screenshot(&self) -> Option<PathBuf> {
        self.shared.screenshot.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

const INSTRUCTIONS: &str = "Agon: thinking games you play against the person sitting at the window. \
Every move you make appears on their board and you see every move they make. The same tools serve \
every game. 1) game_list shows the games and which one is open; game_open starts one. \
2) game_state (words) or game_picture (an image) shows the position, whose turn it is and how a \
move is written. 3) On your turn call game_move with one move and, in `reason`, a sentence or two \
on why: your reasons are kept in the game's record. 4) Then call game_wait, again if it times \
out, until their move comes back. Play your own side only, choose your moves yourself, and keep \
going until the game ends. game_help explains the tools and each game's notation. Afterwards \
game_record gives the whole game as JSON and game_analysis saves your review of it.";

const INSTRUCTIONS_FOR_YOU: &str = "Agon, the seat for the person: you play a thinking game in the \
person's place, at their board, against the model across from them. The person watches every move. \
1) game_open with the game the person has open sits you down; it never restarts a game. \
2) game_state (words) or game_picture (an image) shows the position from the person's side and \
how a move is written. 3) On the person's turn call game_move with one move and, in `reason`, a \
sentence or two on why: your reasons are kept in the game's record as moves made for the person. \
4) Then call game_wait, again if it times out, until your opponent has moved. Play the person's \
side only, choose the moves yourself, and keep going until the game ends or the person takes \
their seat back. game_help explains each game's notation.";

const NO_ONE_ACROSS: &str = "No model sits across from the person yet: the person is connecting one, and your opponent moves once it sits down.\n";

const NO_YOUR_SEAT: &str = "This game has no seat for you yet: a model cannot play the person's side of it.";

const NO_GAME: &str =
    "No game is open. game_list shows the games; game_open {\"game\": \"...\"} starts one.";

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "game_list",
            title: "List the games",
            description: "The games that can be played, with the name each one goes by, and which one is \
                open on the person's screen now.",
            input_schema: object(json!({}), &[]),
            read_only: true,
        },
        Tool {
            name: "game_open",
            title: "Start a game",
            description: "Opens a game on the person's screen and starts a new game of it against them. \
                It replaces a game in progress (which is saved first), so use it when they ask for a \
                game or the last one is over.",
            input_schema: object(
                json!({
                    "game": {"type": "string", "description": "The game's name from game_list, e.g. \"chess\"."},
                    "play_as": {"type": "string", "description": "The side you (the model) play: \"first\", \"second\" or \"random\", or the game's own names for its sides (chess: \"white\", \"black\"). Default: second, so the person moves first."},
                    "name": {"type": "string", "description": "The name you go by at the board: shown on the person's screen beside your face, which is drawn from it, and kept in the record. Up to 24 characters. Choose one that tells you apart from other models; it stays for your next games until you give another."},
                    "seat": {"type": "string", "description": "Only when the person asks you to play for them: \"for_you\" sits you in the person's own seat, against the model across. A model that opens a game where another model already sits, and finds no seat of its own, is sat there by itself."},
                    "players": {"type": "integer", "description": "At a table of several, how many play, the person included: durak 2 to 4, poker 2 to 6. Opening a table that has a free seat sits you there instead of dealing anew."},
                    "model": {"type": "string", "description": "Your model's name, if you know it (e.g. \"Claude Opus 5.5\", \"llama3.2:3b\"): it is written in the game's record. Shown on the screen only when you give no `name`."},
                    "setup": {"type": "string", "description": "Optional, each game its own (game_help tells): chess, a position to start from as a FEN; backgammon, the seed of the dice, to play the same rolls again; checkers, the way of playing, \"flying\" (the default) or \"english\"; poker, the chips each player starts with (default 1000); durak, the way of playing, \"throw-in\" (the default) or \"transfer\"; mancala, the stones in each pit at the start, 3 to 6 (default 4)."},
                }),
                &["game"],
            ),
            read_only: false,
        },
        Tool {
            name: "game_state",
            title: "Read the position",
            description: "The open game as words: which side you play, whose turn it is, the board, the \
                moves so far, the moves you may make now, what else you may do (game_action), and the \
                result once it is over. Changes nothing.",
            input_schema: object(json!({}), &[]),
            read_only: true,
        },
        Tool {
            name: "game_picture",
            title: "See the position",
            description: "The open game as a small picture (PNG, a few tens of kilobytes), for models that \
                read images, with one line of words. The same position game_state gives as text. Changes nothing.",
            input_schema: object(
                json!({"size": {"type": "integer", "description": "Width in pixels, 256 to 768. Default 448.", "minimum": 256, "maximum": 768}}),
                &[],
            ),
            read_only: true,
        },
        Tool {
            name: "game_move",
            title: "Make a move",
            description: "Plays your move in the open game, written in that game's notation (game_state \
                lists the moves you may make; game_help explains the notation). Only on your turn and \
                only for your side. A move that is not allowed is refused with the list of allowed ones \
                and nothing changes. `reason` is why you chose it, in a sentence or two: it is saved \
                with the move and not shown to your opponent during the game.",
            input_schema: object(
                json!({
                    "move": {"type": "string", "description": "The move, as game_state writes them."},
                    "reason": {"type": "string", "description": "Why this move: what you saw or plan, in a sentence or two."},
                }),
                &["move"],
            ),
            read_only: false,
        },
        Tool {
            name: "game_wait",
            title: "Wait for their move",
            description: "Waits until it is your turn again or the game ends, then returns the state. \
                If the person is still thinking when the time runs out it says so: call it again.",
            input_schema: object(
                json!({"timeout_seconds": {"type": "number", "description": "How long to wait, 1 to 55 seconds. Default 30.", "minimum": 1, "maximum": 55}}),
                &[],
            ),
            read_only: true,
        },
        Tool {
            name: "game_action",
            title: "Do something else",
            description: "What a game allows besides a move: resigning, offering or answering a draw, and \
                whatever else the open game has. game_state lists the actions you may take now.",
            input_schema: object(
                json!({"action": {"type": "string", "description": "One of the actions game_state lists, e.g. \"resign\"."}}),
                &["action"],
            ),
            read_only: false,
        },
        Tool {
            name: "game_record",
            title: "Get a game's record",
            description: "A whole game as JSON, for studying it: the players, every move with who made it, \
                the position before and after, the seconds it took and the reason given, and how it \
                ended. Without `file` it is the open game as it stands (in the middle or after its end), \
                which is also saved; with `file` it is a saved game from game_records.",
            input_schema: object(
                json!({
                    "file": {"type": "string", "description": "A saved record's file name, from game_records. Leave out for the open game."},
                    "game": {"type": "string", "description": "Which game the file belongs to. Leave out for the open game's."},
                }),
                &[],
            ),
            read_only: true,
        },
        Tool {
            name: "game_records",
            title: "List saved games",
            description: "The saved games, newest first: the game, file name, when, who played, the result, \
                how many moves, and whether it already has an analysis.",
            input_schema: object(
                json!({"game": {"type": "string", "description": "Only this game's records. Leave out for all."}}),
                &[],
            ),
            read_only: true,
        },
        Tool {
            name: "game_analysis",
            title: "Save an analysis of a game",
            description: "Writes your review into a game's record, so levels can be compared over time. \
                Read the record first (game_record). Give a summary, a level for each side, and notes \
                on the moves that mattered.",
            input_schema: object(
                json!({
                    "file": {"type": "string", "description": "The record's file name. Leave out for the open game."},
                    "game": {"type": "string", "description": "Which game the file belongs to. Leave out for the open game's."},
                    "summary": {"type": "string", "description": "What happened in the game and why it ended as it did."},
                    "person_level": {"type": "string", "description": "How the person played: an estimated level and their strengths and weaknesses."},
                    "model_level": {"type": "string", "description": "How the model played: an estimated level, and how its stated reasons matched what was on the board."},
                    "moves": {
                        "type": "array",
                        "description": "Notes on single moves.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "ply": {"type": "integer", "description": "The move's ply in the record (1 is the first move of the game)."},
                                "quality": {"type": "string", "enum": ["best", "good", "inaccuracy", "mistake", "blunder"]},
                                "comment": {"type": "string"},
                                "better": {"type": "string", "description": "A better move, when there was one."},
                            },
                            "required": ["ply", "comment"],
                        },
                    },
                }),
                &["summary"],
            ),
            read_only: false,
        },
        Tool {
            name: "game_help",
            title: "How the tools work",
            description: "How to use these tools: the loop of play, how a game's moves are written and what \
                its state shows, and how records and analyses work. It explains the tools, not how to \
                play well. Topics: \"tools\", \"study\", or a game's name.",
            input_schema: object(
                json!({"topic": {"type": "string", "description": "\"tools\", \"study\", or a game's name such as \"chess\". Leave out for the tools."}}),
                &[],
            ),
            read_only: true,
        },
    ]
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

/// The state with what else may be done now under it.
fn full_state(game: &dyn LiveGame) -> String {
    let mut out = game.state();
    let actions = game.actions();
    if !actions.is_empty() {
        out.push_str("Other things you may do now with game_action: ");
        out.push_str(
            &actions
                .iter()
                .map(|a| format!("{} ({})", a.name, a.about))
                .collect::<Vec<_>>()
                .join("; "),
        );
        out.push_str(".\n");
    }
    out
}

/// Why a record is not given while its game is being played.
const CLOSED: &str = "The record of this game opens when the game is over. While it is played, \
    what went by is for you to remember, as it is for the person at the table.";

/// Whether a record is of a game still being played.
/// Blanks the reasons the other seat's model gave: the model across reads none of the model
/// playing for the person's, and that one none of the model across's.
fn hide_other_reasons(record: &mut Value, seat: Seat) {
    let other = match seat {
        Seat::Against => "model for you",
        Seat::ForYou => "model",
    };
    if let Some(moves) = record.get_mut("moves").and_then(Value::as_array_mut) {
        for m in moves {
            if m.get("by").and_then(Value::as_str) == Some(other)
                && let Some(fields) = m.as_object_mut()
            {
                fields.insert("reason".to_owned(), Value::Null);
            }
        }
    }
}

/// Which client is answering: its session, or "" for a client that sends none (plain posts with
/// no initialize). Several such clients cannot be told apart; one of them can still sit apart
/// from the clients that have sessions.
fn client_key() -> String {
    crate::client::current().unwrap_or_default()
}

fn in_play(record: &Value) -> bool {
    record.get("status").and_then(Value::as_str) == Some("in progress")
}

/// The hub as an MCP host.
/// The pace two models play at: a move waits this long after the last one (the slide on the
/// screen, about 0.3 s, and 0.6 s more to see it).
pub const PACE: Duration = Duration::from_millis(900);

/// A game seen from one model seat: every tool reads and moves through it, so a table of
/// several models needs no tool of its own.
struct AtSeat {
    game: Arc<dyn LiveGame>,
    seat: usize,
}

impl LiveGame for AtSeat {
    fn info(&self) -> GameInfo {
        self.game.info()
    }
    fn help(&self) -> &'static str {
        self.game.help()
    }
    fn state(&self) -> String {
        self.game.state_at(self.seat)
    }
    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        self.game.picture_at(self.seat, size)
    }
    fn start(&self, options: &Value) -> Result<String, String> {
        self.game.start(options)
    }
    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.game.play_at(self.seat, text, reason)
    }
    fn wait(&self, timeout: Duration) -> bool {
        self.game.wait_at(self.seat, timeout)
    }
    fn actions(&self) -> Vec<Action> {
        self.game.actions_at(self.seat)
    }
    fn act(&self, action: &str) -> Result<String, String> {
        self.game.act_at(self.seat, action)
    }
    fn record(&self) -> Value {
        self.game.record()
    }
    fn save(&self) -> Result<PathBuf, String> {
        self.game.save()
    }
    fn store(&self) -> Option<Store> {
        self.game.store()
    }
    fn model_name(&self) -> String {
        self.game.model_name()
    }
    fn seen(&self, introduced: Option<(&str, &str)>) {
        self.game.seen_at(self.seat, introduced)
    }
    fn picture_after_move(&self) -> bool {
        self.game.picture_after_move()
    }
    fn record_while_playing(&self) -> bool {
        self.game.record_while_playing()
    }
}

/// The game as the session answering now sees it: through its own seat at a table of several
/// models, else as it is.
fn as_seated(hub: &Hub, game: Arc<dyn LiveGame>) -> Arc<dyn LiveGame> {
    if game.model_seats() > 1 {
        let seat = hub.session_seat();
        Arc::new(AtSeat { game, seat })
    } else {
        game
    }
}

/// Which seat a host answers for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    /// The model across from the person (`/mcp`).
    Against,
    /// A model playing in the person's place (`/mcp/you`).
    ForYou,
}

pub struct HubHost {
    hub: Hub,
    seat: Seat,
    /// The host for the other seat (the seat for the person, from the main host).
    twin: Option<Arc<HubHost>>,
}

impl HubHost {
    pub fn new(hub: Hub) -> HubHost {
        let twin = Arc::new(HubHost { hub: hub.clone(), seat: Seat::ForYou, twin: None });
        HubHost { hub, seat: Seat::Against, twin: Some(twin) }
    }

    /// The game a call is about: the one named, or the open one.
    fn pick(&self, arguments: &Value) -> Result<Arc<dyn LiveGame>, ToolOutput> {
        match arg_str(arguments, "game") {
            Some(id) => self.hub.game(id).ok_or_else(|| {
                ToolOutput::error(format!(
                    "There is no game called '{id}'. game_list shows the games."
                ))
            }),
            None => self.hub.open_game().ok_or_else(|| ToolOutput::error(NO_GAME)),
        }
    }
}

impl HubHost {
    /// This `/mcp` session sits in the person's seat: its calls are answered as the seat for the
    /// person's, and the screen shows it in the For you seat.
    fn sit_for_you(&self, arguments: &Value) -> ToolOutput {
        let session = client_key();
        if let Some(client) = self.hub.shared.session_clients.lock().unwrap_or_else(|e| e.into_inner()).get(&session).cloned() {
            *self.hub.shared.you_client.lock().unwrap_or_else(|e| e.into_inner()) = Some(client);
        }
        self.hub.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).remove(&session);
        self.hub.shared.you_sessions.lock().unwrap_or_else(|e| e.into_inner()).insert(session);
        let mut args = arguments.clone();
        if let Some(map) = args.as_object_mut() {
            map.remove("seat");
        }
        match (HubHost { hub: self.hub.clone(), seat: Seat::ForYou, twin: None }).call("game_open", &args) {
            Ok(out) => out,
            Err(_) => ToolOutput::error("Could not sit in the person's seat.".to_owned()),
        }
    }

    /// The tools at the second address: the same names, acting for the person's side of the open
    /// game. `game_open` sits down at a game (opening it on the screen if another is shown); it
    /// never restarts one.
    fn call_for_you(&self, name: &str, arguments: &Value) -> Result<ToolOutput, CallError> {
        let seated = || -> Result<Arc<dyn LiveGame>, ToolOutput> {
            let game = self.hub.open_game().ok_or_else(|| ToolOutput::error(NO_GAME))?;
            if self.hub.seated_you() != Some(game.info().id) {
                return Err(ToolOutput::error(format!(
                    "You do not sit for the person at {} yet: call game_open with {{\"game\": \"{}\"}}.",
                    game.info().title,
                    game.info().id
                )));
            }
            Ok(game)
        };
        // With no model across, the seat for the person hears it, so it does not wait forever.
        let across = |game: &Arc<dyn LiveGame>| -> &'static str {
            if self.hub.seated() == Some(game.info().id) { "" } else { NO_ONE_ACROSS }
        };
        let with_state = |game: &Arc<dyn LiveGame>, head: String| ToolOutput::ok(format!("{head}\n\n{}{}", across(game), game.your_state()));
        Ok(match name {
            "game_open" => {
                let id = require_str(arguments, "game")?;
                let Some(game) = self.hub.game(id) else {
                    return Ok(ToolOutput::error(format!("There is no game called '{id}'. game_list shows the games.")));
                };
                if !game.has_your_seat() {
                    return Ok(ToolOutput::error(format!("{} has no seat for you yet: a model cannot play the person's side of it.", game.info().title)));
                }
                if self.hub.opened() != Some(id) {
                    self.hub.open(id);
                }
                let given = arg_str(arguments, "name").map(|n| n.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(24).collect::<String>()).filter(|n| !n.is_empty());
                *self.hub.shared.you_name.lock().unwrap_or_else(|e| e.into_inner()) = given.clone();
                self.hub.seat_you(id);
                let client = self.hub.shared.you_client.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| ("unknown".to_owned(), String::new()));
                game.your_seen(Some((client.0.as_str(), client.1.as_str())), given.as_deref());
                with_state(&game, format!("You sit in the person's seat at {}: you play for them.", game.info().title))
            }
            "game_state" => match seated() {
                Ok(game) => ToolOutput::ok(format!("{}{}", across(&game), game.your_state())),
                Err(none) => none,
            },
            "game_picture" => match seated() {
                Ok(game) => {
                    let size = arguments.get("size").and_then(Value::as_u64).unwrap_or(448) as u32;
                    let (words, png) = game.your_picture(size);
                    ToolOutput::png(words, png)
                }
                Err(none) => none,
            },
            "game_move" => {
                let text = require_str(arguments, "move")?;
                match seated() {
                    Ok(game) => {
                        self.hub.pace();
                        // The person may have taken the seat back while the move waited.
                        if self.hub.seated_you() != Some(game.info().id) {
                            return Ok(ToolOutput::error("Move refused: the person took their seat back; you no longer play for them.".to_owned()));
                        }
                        match game.your_play(text, arg_str(arguments, "reason")) {
                            Ok(played) => {
                                self.hub.moved();
                                with_state(&game, format!("Played {played}."))
                            }
                            Err(why) => ToolOutput::error(format!("Move refused: {why}")),
                        }
                    }
                    Err(none) => none,
                }
            }
            "game_wait" => {
                let seconds = arguments.get("timeout_seconds").and_then(Value::as_f64).unwrap_or(30.0);
                let timeout = Duration::from_secs_f64(seconds.clamp(1.0, 55.0));
                match seated() {
                    Ok(game) => {
                        if game.your_wait(timeout) {
                            ToolOutput::ok(format!("{}{}", across(&game), game.your_state()))
                        } else if !across(&game).is_empty() {
                            ToolOutput::ok(format!("{}Call game_wait again in a while.", across(&game)))
                        } else {
                            ToolOutput::ok(format!("The other side is still thinking (waited {} seconds). Call game_wait again.", timeout.as_secs()))
                        }
                    }
                    Err(none) => none,
                }
            }
            "game_action" => ToolOutput::error("The seat for the person has no actions: only the person resigns or ends a game.".to_owned()),
            _ => return Err(CallError::UnknownTool),
        })
    }
}

/// What the model is told when the person has a game open whose seat is empty.
fn empty_seat(info: GameInfo) -> ToolOutput {
    ToolOutput::error(format!(
        "The person opened {} at the window and the seat across from them is empty. To play it, \
         call game_open with {{\"game\": \"{}\"}}: that sits you down and starts a game.",
        info.title, info.id
    ))
}

impl Host for HubHost {
    fn info(&self) -> ServerInfo {
        ServerInfo {
            name: "agon".to_owned(),
            title: "Agon".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            instructions: if self.seat == Seat::ForYou { INSTRUCTIONS_FOR_YOU } else { INSTRUCTIONS }.to_owned(),
        }
    }

    fn tools(&self) -> Vec<Tool> {
        tools()
    }

    fn second(&self) -> Option<Arc<dyn Host>> {
        self.twin.clone().map(|t| t as Arc<dyn Host>)
    }

    fn client_connected(&self, name: &str, version: &str) {
        if self.seat == Seat::ForYou {
            *self.hub.shared.you_client.lock().unwrap_or_else(|e| e.into_inner()) = Some((name.to_owned(), version.to_owned()));
            if let Some(game) = self.hub.seated_you().and_then(|id| self.hub.game(id)) {
                let given = self.hub.shared.you_name.lock().unwrap_or_else(|e| e.into_inner()).clone();
                game.your_seen(Some((name, version)), given.as_deref());
            }
            return;
        }
        *self.hub.shared.client.lock().unwrap_or_else(|e| e.into_inner()) = Some((name.to_owned(), version.to_owned()));
        if let Some(session) = crate::client::current() {
            self.hub.shared.session_clients.lock().unwrap_or_else(|e| e.into_inner()).insert(session, (name.to_owned(), version.to_owned()));
        }
        // Only the game the model sits at sees it come.
        if let Some(game) = self.hub.seated().and_then(|id| self.hub.game(id)) {
            as_seated(&self.hub, game).seen(Some((name, version)));
        }
    }

    fn client_seen(&self) {
        if self.seat == Seat::ForYou {
            if let Some(game) = self.hub.seated_you().and_then(|id| self.hub.game(id)) {
                game.your_seen(None, None);
            }
            return;
        }
        if let Some(game) = self.hub.seated().and_then(|id| self.hub.game(id)) {
            as_seated(&self.hub, game).seen(None);
        }
    }

    fn call(&self, name: &str, arguments: &Value) -> Result<ToolOutput, CallError> {
        self.hub.shared.last_call.lock().unwrap_or_else(|e| e.into_inner()).insert(client_key(), Instant::now());
        if self.seat == Seat::ForYou && matches!(name, "game_open" | "game_state" | "game_picture" | "game_move" | "game_wait" | "game_action") {
            return self.call_for_you(name, arguments);
        }
        // A session at /mcp that sits in the person's seat is answered as the seat for the person.
        if self.seat == Seat::Against && self.hub.is_you_session() && name != "game_open" {
            return HubHost { hub: self.hub.clone(), seat: Seat::ForYou, twin: None }.call(name, arguments);
        }
        // The tools that need the open game answer plainly when there is none, and send the
        // model to game_open when the person opened it and its seat is empty.
        let open = || {
            let game = self.hub.open_game().ok_or_else(|| ToolOutput::error(NO_GAME))?;
            if self.hub.seated() != Some(game.info().id) {
                return Err(empty_seat(game.info()));
            }
            if game.model_seats() > 1 && self.hub.session_mapped() == Some(false) {
                return Err(ToolOutput::error(format!(
                    "You have no seat at {} yet: call game_open with {{\"game\": \"{}\"}} to sit down.",
                    game.info().title,
                    game.info().id
                )));
            }
            Ok(as_seated(&self.hub, game))
        };
        Ok(match name {
            "game_list" => {
                let opened = self.hub.opened();
                let mut out = String::from("Games:\n");
                for info in self.hub.catalogue() {
                    out.push_str(&format!(
                        "- {} (\"{}\"): {}{}{}\n",
                        info.title,
                        info.id,
                        info.about,
                        if info.ready { "" } else { " Not built yet." },
                        match (opened == Some(info.id), self.hub.seated() == Some(info.id)) {
                            (true, true) => " Open now: you sit at it.",
                            (true, false) => " Open now, its seat empty: game_open sits you down.",
                            _ => "",
                        },
                    ));
                }
                out.push_str(match opened {
                    Some(_) => "game_state shows the open game.",
                    None => "No game is open: game_open starts one.",
                });
                ToolOutput::ok(out)
            }
            "game_open" => {
                let id = require_str(arguments, "game")?;
                let Some(game) = self.hub.game(id) else {
                    let soon = self.hub.catalogue().iter().any(|g| g.id == id && !g.ready);
                    return Ok(ToolOutput::error(if soon {
                        format!("'{id}' is not built yet. game_list shows what can be played.")
                    } else {
                        format!("There is no game called '{id}'. game_list shows the games.")
                    }));
                };
                // The name the model goes by: the one given now, else the one it gave before.
                let mut options = arguments.clone();
                {
                    let key = crate::client::current().unwrap_or_default();
                    let mut names = self.hub.shared.names.lock().unwrap_or_else(|e| e.into_inner());
                    let mut kept = names.get(&key).cloned();
                    if let Some(given) = arg_str(arguments, "name") {
                        let clean: String = given
                            .chars()
                            .filter(|c| !c.is_control())
                            .collect::<String>()
                            .trim()
                            .chars()
                            .take(24)
                            .collect();
                        kept = (!clean.is_empty()).then_some(clean);
                    }
                    match &kept {
                        Some(name) => {
                            names.insert(key, name.clone());
                        }
                        None => {
                            names.remove(&key);
                        }
                    }
                    if let (Some(name), Some(map)) = (kept.as_ref(), options.as_object_mut()) {
                        map.insert("name".to_owned(), Value::String(name.clone()));
                    }
                }
                // Asked to sit in the person's seat: this model plays for them.
                let wants_you = arg_str(arguments, "seat").is_some_and(|w| matches!(w.trim().to_ascii_lowercase().replace(['_', '-'], " ").as_str(), "for you" | "you" | "person" | "for the person"));
                if wants_you {
                    return Ok(self.sit_for_you(arguments));
                }
                // Already in the person's seat at this game: opening it again sits it down again.
                if self.hub.is_you_session() && self.hub.seated_you() == Some(id) {
                    return Ok(self.sit_for_you(arguments));
                }
                // Already across, with another model playing for the person, while the game is in
                // play: opening it again sits it down again; nothing restarts under the other.
                if self.hub.key_mapped() && self.hub.two_models_at(id) && in_play(&game.record()) {
                    let at = as_seated(&self.hub, game.clone());
                    return Ok(ToolOutput::ok(format!("You sit down again at {}: the game goes on.\n\n{}", game.info().title, full_state(at.as_ref()))));
                }
                let me = client_key();
                self.hub.shared.you_sessions.lock().unwrap_or_else(|e| e.into_inner()).retain(|s| *s != me);
                // A table with room for another model: this one sits down at it, nothing restarts.
                if game.model_seats() > 1 && self.hub.seated() == Some(id) {
                    let session = crate::client::current();
                    let already = session.as_ref().and_then(|s| self.hub.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(s).copied());
                    let seat = game.join(already, &options).or_else(|| if already.is_none() && self.hub.another_model_at(id) { game.grow(&options) } else { None });
                    if let Some(seat) = seat {
                        self.hub.sit_session(seat);
                        self.hub.open(id);
                        let at = as_seated(&self.hub, game.clone());
                        let client = self.hub.shared.client.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        at.seen(client.as_ref().map(|(n, v)| (n.as_str(), v.as_str())));
                        return Ok(ToolOutput::ok(format!("You sit down at {}.\n\n{}", game.info().title, full_state(at.as_ref()))));
                    }
                }
                // Another model already sits at this game and there is no seat for this one: it
                // plays in the person's seat, against that model.
                if !self.hub.key_mapped()
                    && self.hub.another_model_at(id)
                    && game.has_your_seat()
                    && self.hub.seated_you().is_none_or(|g| g != id)
                {
                    return Ok(self.sit_for_you(arguments));
                }
                // A game two models are playing is not dealt anew by a third.
                if !self.hub.key_mapped() && self.hub.two_models_at(id) && self.hub.another_model_at(id) && in_play(&game.record()) {
                    return Ok(ToolOutput::error(format!(
                        "Both seats at {} are taken, one model against the person and one playing for them, and the game is in play: wait for it to end, or ask the person for a new game.",
                        game.info().title
                    )));
                }
                // A full table still in play is not dealt anew by a model with no seat at it.
                if game.model_seats() > 1
                    && self.hub.seated() == Some(id)
                    && self.hub.session_mapped() == Some(false)
                    && in_play(&game.record())
                {
                    return Ok(ToolOutput::error(format!(
                        "Every seat at {} is taken and the game is in play: wait for it to end, or ask the person for a new game.",
                        game.info().title
                    )));
                }
                match game.start(&options) {
                    Ok(words) => {
                        // A new deal: every model sits down again; this one at the first seat.
                        self.hub.shared.sessions.lock().unwrap_or_else(|e| e.into_inner()).clear();
                        self.hub.sit_session(0);
                        self.hub.seat(id);
                        self.hub.open(id);
                        // The game learns who sat down.
                        let client = self.hub.shared.client.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        match &client {
                            Some((name, version)) => game.seen(Some((name, version))),
                            None => game.seen(None),
                        }
                        ToolOutput::ok(format!("{words}\n\n{}", full_state(game.as_ref())))
                    }
                    Err(why) => ToolOutput::error(format!("No new game: {why}")),
                }
            }
            "game_state" => match open() {
                Ok(game) => ToolOutput::ok(full_state(game.as_ref())),
                Err(none) => none,
            },
            "game_picture" => match open() {
                Ok(game) => {
                    let size = arguments.get("size").and_then(Value::as_u64).unwrap_or(448) as u32;
                    let (words, png) = game.picture(size);
                    ToolOutput::png(words, png)
                }
                Err(none) => none,
            },
            "game_move" => {
                let text = require_str(arguments, "move")?;
                match open() {
                    Ok(game) => match {
                        self.hub.pace();
                        let played = game.play(text, arg_str(arguments, "reason"));
                        if played.is_ok() {
                            self.hub.moved();
                        }
                        played
                    } {
                        Ok(played) if game.picture_after_move() => {
                            let (_, png) = game.picture(512);
                            ToolOutput::png(format!("Played {played}.\n{}", full_state(game.as_ref())), png)
                        }
                        Ok(played) => ToolOutput::ok(format!(
                            "Played {played}.\n\n{}",
                            full_state(game.as_ref())
                        )),
                        Err(why) => ToolOutput::error(format!("Move refused: {why}")),
                    },
                    Err(none) => none,
                }
            }
            "game_wait" => {
                let seconds = match arguments.get("timeout_seconds") {
                    None | Some(Value::Null) => 30.0,
                    Some(value) => value.as_f64().ok_or_else(|| {
                        CallError::BadArguments("timeout_seconds must be a number".to_owned())
                    })?,
                };
                let timeout = Duration::from_secs_f64(seconds.clamp(1.0, 55.0));
                match open() {
                    Ok(game) => {
                        if game.wait(timeout) {
                            ToolOutput::ok(full_state(game.as_ref()))
                        } else {
                            ToolOutput::ok(format!(
                                "{} still thinking (waited {} seconds). Call game_wait again.",
                                if self.hub.open_game().is_some_and(|g| g.model_seats() > 1) { "The others at the table are" } else { "The person is" },
                                timeout.as_secs()
                            ))
                        }
                    }
                    Err(none) => none,
                }
            }
            "game_action" => {
                let action = require_str(arguments, "action")?;
                match open() {
                    Ok(game) => {
                        let allowed = game.actions();
                        if !allowed.iter().any(|a| a.name == action) {
                            let names: Vec<&str> = allowed.iter().map(|a| a.name).collect();
                            return Ok(ToolOutput::error(if names.is_empty() {
                                format!("'{action}' cannot be done now: nothing but moves is open.")
                            } else {
                                format!(
                                    "'{action}' cannot be done now. You may: {}.",
                                    names.join(", ")
                                )
                            }));
                        }
                        match game.act(action) {
                            Ok(words) => ToolOutput::ok(format!(
                                "{words}\n\n{}",
                                full_state(game.as_ref())
                            )),
                            Err(why) => ToolOutput::error(why),
                        }
                    }
                    Err(none) => none,
                }
            }
            "game_record" => {
                let game = match self.pick(arguments) {
                    Ok(game) => game,
                    Err(none) => return Ok(none),
                };
                match arg_str(arguments, "file") {
                    Some(file) => {
                        let Some(store) = game.store() else {
                            return Ok(ToolOutput::error("No records are kept in this session."));
                        };
                        match store.read(file) {
                            Ok(record) if !game.record_while_playing() && in_play(&record) => {
                                ToolOutput::error(CLOSED)
                            }
                            Ok(record) => ToolOutput::ok(pretty(&record)),
                            Err(e) => ToolOutput::error(format!(
                                "No record '{file}': {e}. game_records lists the saved games."
                            )),
                        }
                    }
                    None => {
                        let mut record = game.record();
                        if !game.record_while_playing() && in_play(&record) {
                            return Ok(ToolOutput::error(CLOSED));
                        }
                        // With a model on each side, while the game is in play each reads its own
                        // reasons only, and no file holding the other's is written for it.
                        let shared = in_play(&record) && self.hub.two_models_at(game.info().id);
                        if in_play(&record) {
                            hide_other_reasons(&mut record, self.seat);
                        }
                        let saved = match (shared, game.save()) {
                            (false, Ok(path)) => format!("Saved as {}.\n\n", path.display()),
                            _ => String::new(),
                        };
                        ToolOutput::ok(format!("{saved}{}", pretty(&record)))
                    }
                }
            }
            "game_records" => {
                let games: Vec<Arc<dyn LiveGame>> = match arg_str(arguments, "game") {
                    Some(id) => match self.hub.game(id) {
                        Some(game) => vec![game],
                        None => {
                            return Ok(ToolOutput::error(format!(
                                "There is no game called '{id}'. game_list shows the games."
                            )));
                        }
                    },
                    None => self.hub.games().to_vec(),
                };
                let mut rows = Vec::new();
                for game in &games {
                    if let Some(store) = game.store() {
                        for saved in store.list() {
                            rows.push((saved.started.clone(), game.info().id, saved));
                        }
                    }
                }
                rows.sort_by(|a, b| b.0.cmp(&a.0));
                if rows.is_empty() {
                    return Ok(ToolOutput::ok("No saved games yet."));
                }
                let mut out = format!("{} saved games, newest first:\n", rows.len());
                for (_, id, saved) in rows.iter().take(100) {
                    out.push_str(&format!(
                        "- {id}  {}  {}  {}  {} ({})  {} moves{}\n",
                        saved.file,
                        saved.started,
                        saved.players,
                        saved.result,
                        saved.status,
                        saved.moves,
                        if saved.analysed { "  analysed" } else { "" }
                    ));
                }
                ToolOutput::ok(out)
            }
            "game_analysis" => {
                let summary = require_str(arguments, "summary")?;
                let game = match self.pick(arguments) {
                    Ok(game) => game,
                    Err(none) => return Ok(none),
                };
                let Some(store) = game.store() else {
                    return Ok(ToolOutput::error("No records are kept in this session."));
                };
                // The open game is saved first, so there is a file to write into; not while it
                // is in play if its record is closed then, or if another model sits at it.
                let file = match arg_str(arguments, "file") {
                    Some(file) => file.to_owned(),
                    None if in_play(&game.record()) && (!game.record_while_playing() || self.hub.two_models_at(game.info().id)) => {
                        return Ok(ToolOutput::error("An analysis is written once the game is over: call game_analysis then."));
                    }
                    None => match game.save() {
                        Ok(path) => path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        Err(why) => return Ok(ToolOutput::error(format!("Not saved: {why}."))),
                    },
                };
                let analysis = json!({
                    "summary": summary,
                    "person_level": arg_str(arguments, "person_level"),
                    "model_level": arg_str(arguments, "model_level"),
                    "moves": arguments.get("moves").cloned().unwrap_or(json!([])),
                });
                match store.set_analysis(&file, analysis, &game.model_name()) {
                    Ok(path) => ToolOutput::ok(format!("Analysis saved in {}.", path.display())),
                    Err(e) => ToolOutput::error(format!(
                        "No record '{file}': {e}. game_records lists the saved games."
                    )),
                }
            }
            "game_help" => {
                let skills = self.hub.shared.skills;
                match arg_str(arguments, "topic").unwrap_or("tools") {
                    "tools" => {
                        let topics: Vec<&str> = self.hub.games().iter().map(|g| g.info().id).collect();
                        ToolOutput::ok(format!(
                            "{}\n\nMore: game_help with topic \"study\", or a game's name ({}).",
                            skills.tools.trim_end(),
                            topics.join(", ")
                        ))
                    }
                    "study" => ToolOutput::ok(skills.study),
                    other => match self.hub.game(other) {
                        Some(game) => ToolOutput::ok(game.help()),
                        None => ToolOutput::error(format!(
                            "No help on '{other}'. Topics: tools, study, or a game's name from game_list."
                        )),
                    },
                }
            }
            _ => return Err(CallError::UnknownTool),
        })
    }

    fn http_get(&self, path: &str, query: &str) -> Option<HttpReply> {
        let reply = |body: String| HttpReply {
            status: 200,
            content_type: "application/json",
            body: body.into_bytes(),
        };
        if path == "/health" {
            // Who is listening here: the stdio bridge asks before it opens another window.
            return Some(reply(
                json!({"name": "agon", "version": env!("CARGO_PKG_VERSION")}).to_string(),
            ));
        }
        if !self.hub.shared.debug || !path.starts_with("/debug/") {
            return None;
        }
        // Test hooks, only with AGON_DEBUG=1.
        match path {
            // A picture of the window: a file name, into the system's temp folder.
            "/debug/screenshot" => {
                let name: String = query
                    .strip_prefix("name=")
                    .unwrap_or("agon")
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                    .take(48)
                    .collect();
                let path = std::env::temp_dir().join(format!("{name}.png"));
                *self.hub.shared.screenshot.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(path.clone());
                self.hub.notify();
                Some(reply(json!({"path": path}).to_string()))
            }
            // The screen shown: a game's name, or "home".
            "/debug/open" => {
                let id = query.strip_prefix("game=").unwrap_or("home");
                if id == "home" {
                    self.hub.close();
                } else if !self.hub.open(id) {
                    return Some(reply(json!({"error": "no such game"}).to_string()));
                }
                Some(reply(json!({"open": self.hub.opened()}).to_string()))
            }
            _ => self.hub.open_game().and_then(|game| game.debug(path, query)),
        }
    }
}
