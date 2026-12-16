//! Hex as a game the hub serves. Nothing is hidden: the state shows the whole rhombus.

use std::path::PathBuf;
use std::time::Duration;

use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use hex_core::{Cell, Colour, Move, Outcome};
use serde_json::{Value, json};

use crate::session::{Opponent, PERSON, Session, State};

pub struct HexGame {
    pub session: Session,
}

impl HexGame {
    pub fn new(session: Session) -> HexGame {
        HexGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "hex",
    title: "Hex",
    about: "Join your two sides of the board before they join theirs.",
    ready: true,
};

/// What the model's move did, to follow "Played " (the hub adds the period).
pub fn played_words(state: &State, m: Move) -> String {
    played_words_as(state, m, PERSON.other())
}

/// What a move by `me` did, in words for the one who made it.
pub fn played_words_as(state: &State, m: Move, me: Colour) -> String {
    let mut out = match m {
        Move::Place(c) => c.to_string(),
        Move::Swap => {
            let first = state.game.moves().first().and_then(|(_, m)| match m {
                Move::Place(c) => Some(*c),
                Move::Swap => None,
            });
            match first {
                Some(c) => format!("swap: the person's first tile {c} is now yours as {}", c.mirrored()),
                None => "swap".to_owned(),
            }
        }
    };
    match state.game.outcome() {
        Some(Outcome::Won(_)) => out.push_str(if me == Colour::Blue {
            ". You won: your chain joins the left and right sides"
        } else {
            ". You won: your chain joins the top and the bottom"
        }),
        _ => out.push_str("; the person moves next: call game_wait"),
    }
    out
}

/// The column letters, starting `indent` spaces in.
fn letters(n: u8, indent: usize) -> String {
    let mut out = " ".repeat(indent);
    for c in 0..n {
        out.push((b'a' + c) as char);
        out.push(' ');
    }
    out.push('\n');
    out
}

/// The rhombus as text, each row shifted one more space right than the one above; the letters
/// stand over row 1's tiles and again under the last row's.
fn ascii(state: &State) -> String {
    let n = state.game.n();
    let mut out = letters(n, 5);
    for r in 0..n {
        out.push_str(&format!("{:>2}  {}", r + 1, " ".repeat(usize::from(r) + 1)));
        for c in 0..n {
            out.push(match state.game.stone(Cell { col: c, row: r }) {
                Some(Colour::Red) => 'R',
                Some(Colour::Blue) => 'B',
                None => '.',
            });
            out.push(' ');
        }
        out.push('\n');
    }
    out.push_str(&letters(n, 4 + usize::from(n)));
    out
}

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    describe_from(state, state.model_colour())
}

/// The state as the model playing for the person reads it: the same words from red's side, the
/// other side called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    let side = (state.opponent == Opponent::Model).then_some(PERSON);
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, side)))
}

/// The state from `side`'s seat; `None` watches a game between two people.
fn describe_from(state: &State, side: Option<Colour>) -> String {
    let game = &state.game;
    let n = game.n();
    let last = (b'a' + n - 1) as char;
    let watching = side.is_none();
    let me = side.unwrap_or(Colour::Blue);
    let mut out = format!("Hex on a rhombus of {n} by {n} tiles.\n");
    match game.outcome() {
        Some(Outcome::Won(w)) if !watching => out.push_str(if w == me { "Game over: you won.\n" } else { "Game over: the person won.\n" }),
        Some(Outcome::Resigned(c)) if !watching => {
            out.push_str(if c == me { "Game over: you resigned.\n" } else { "Game over: the person resigned. You won.\n" })
        }
        Some(_) => out.push_str("Game over.\n"),
        None if state.stopped => out.push_str("Game stopped with no result. game_open starts another.\n"),
        None => {}
    }
    if watching {
        out.push_str("This game is between two people at the board; you have no side in it.\n");
    } else {
        let blue = format!("join the left side, column a, to the right side, column {last}");
        let red = format!("join the top row, 1, to the bottom row, {n}");
        out.push_str(&if me == Colour::Blue {
            format!("You are blue (B): {blue}. The person is red (R): they {red}. ")
        } else {
            format!("You are red (R): {red}. The person is blue (B): they {blue}. ")
        });
        out.push_str(&format!("{} moved first.\n", if game.first() == me { "You" } else { "The person" }));
    }
    out.push_str("The board (row 1 at the top; each row shifted half a tile right of the one above, so a tile touches two above, two beside and two below):\n");
    out.push_str(&ascii(state));
    out.push_str(&format!("{} empty tiles. The swap rule is {} in this game.\n", game.empty(), if game.swap_rule() { "on" } else { "off" }));
    // A move in words; a swap says whose first tile became whose, and where.
    let words = |colour: Colour, m: Move| -> String {
        match (m, game.moves().first()) {
            (Move::Swap, Some((first_colour, Move::Place(c)))) => {
                let (whose, whom) = if *first_colour == me { ("your", "theirs") } else { ("their", "yours") };
                format!("swap ({whose} first tile {c} is now {whom} as {})", c.mirrored())
            }
            _ => {
                // A first tile swapped away no longer stands: say so.
                let swapped = matches!(game.moves().get(1), Some((_, Move::Swap)));
                match m {
                    Move::Place(c) if swapped && game.moves().first() == Some(&(colour, m)) => {
                        format!("{} first tile {c}, swapped away", if colour == me { "your" } else { "their" })
                    }
                    _ => m.to_string(),
                }
            }
        }
    };
    let last_of = |colour: Colour| game.moves().iter().rev().find(|(c, _)| *c == colour).map(|(c, m)| words(*c, *m));
    if !watching {
        if let Some(m) = last_of(me.other()) {
            out.push_str(&format!("The person's last move: {m}.\n"));
        }
        if let Some(m) = last_of(me) {
            out.push_str(&format!("Your last move: {m}.\n"));
        }
    }
    if game.outcome().is_none() && !state.stopped && !watching {
        if game.turn() == Some(me) {
            out.push_str(&format!("It is your move: name an empty tile, like f6 (column a to {last}, row 1 to {n})."));
            if game.may_swap() {
                out.push_str(" Or answer the person's first tile with swap: it becomes yours, mirrored across the long diagonal, and the person moves next.");
            }
            out.push('\n');
        } else {
            out.push_str("It is the person's move: call game_wait.\n");
        }
    }
    out
}

/// "11", "9 noswap", "13 no swap", "11 swap off", "noswap" (11).
fn read_setup(text: &str) -> Result<(u8, bool), String> {
    let t = text.trim().to_lowercase();
    let bad = || format!("setup is the board's size, 9, 11 or 13, with 'noswap' to play without the swap rule (like \"11\" or \"9 noswap\"), not '{}'", text.trim());
    let swap = !(t.contains("noswap") || t.contains("no swap") || t.contains("no-swap") || t.contains("off"));
    let n: u8 = match t.split(|c: char| !c.is_ascii_digit()).find(|w| !w.is_empty()) {
        Some(w) => w.parse().map_err(|_| bad())?,
        None if t.contains("swap") => 11,
        None => return Err(bad()),
    };
    if ![9, 11, 13].contains(&n) {
        return Err(bad());
    }
    Ok((n, swap))
}

impl LiveGame for HexGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/hex.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        (
            if state.model_colour().is_some() {
                "The rhombus of tiles: column letters along the top, row numbers down the left (row 1 at the top). Red tiles are the person's (joining top and bottom, the pale red rows), blue tiles yours (joining left and right, the pale blue columns); a white dot marks the last move.".to_owned()
            } else {
                "The rhombus of tiles between two people: red joins top and bottom (the pale red rows), blue joins left and right (the pale blue columns); a white dot marks the last move.".to_owned()
            },
            crate::picture::png(&state, size),
        )
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let model_first = match arg_str(options, "play_as").unwrap_or("second") {
            "first" => true,
            "second" => false,
            "random" => game_luck::coin(),
            other => return Err(format!("play_as is first, second or random, not '{other}'")),
        };
        let (n, swap) = match arg_str(options, "setup").map(str::trim) {
            None | Some("") => (11, true),
            Some(t) => read_setup(t)?,
        };
        let mut state = self.session.lock();
        let first = if model_first { PERSON.other() } else { PERSON };
        state.new_game(Opponent::Model, first, n, swap);
        let given = |key: &str| arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect::<String>());
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok(format!(
            "New game of Hex started: {n} by {n}, the swap rule {}. You are blue, joining left and right. {}",
            if swap { "on" } else { "off" },
            if model_first { "You move first." } else { "The person moves first." }
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.model_colour().is_none_or(|mine| state.game.turn() == Some(mine)))
    }

    fn actions(&self) -> Vec<Action> {
        let state = self.session.lock();
        if state.finished() || state.model_colour().is_none() {
            return Vec::new();
        }
        vec![Action { name: "resign", about: "you give up; the person wins" }]
    }

    fn act(&self, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        let Some(mine) = state.model_colour() else {
            return Err("You have no side in this game.".to_owned());
        };
        match action {
            "resign" if state.resign(mine) => Ok("You resigned.".to_owned()),
            "resign" => Err("The game is already over.".to_owned()),
            other => Err(format!("Hex has no action called '{other}'.")),
        }
    }

    fn record(&self) -> Value {
        self.session.lock().record()
    }

    fn save(&self) -> Result<PathBuf, String> {
        self.session.lock().save_record()
    }

    fn store(&self) -> Option<Store> {
        self.session.lock().store.clone()
    }

    fn model_name(&self) -> String {
        self.session.lock().model_name()
    }

    fn seen(&self, introduced: Option<(&str, &str)>) {
        self.session.client_seen(introduced);
    }

    fn has_your_seat(&self) -> bool {
        true
    }

    fn your_state(&self) -> String {
        describe_for_you(&self.session.lock())
    }

    fn your_picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        (
            "The rhombus of tiles: column letters along the top, row numbers down the left (row 1 at the top). Red tiles are yours (the person's side, which you play: join top and bottom, the pale red rows), blue tiles your opponent's (joining left and right, the pale blue columns); a white dot marks the last move.".to_owned(),
            crate::picture::png(&state, size),
        )
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.game.turn() == Some(PERSON))
    }

    fn your_seen(&self, introduced: Option<(&str, &str)>, name: Option<&str>) {
        self.session.you_seen(introduced, name);
    }

    fn your_leave(&self) {
        self.session.you_leave();
    }

    /// The person entered this game from the menu: who was playing it is forgotten.
    fn forget(&self) {
        let mut state = self.session.lock();
        state.client = None;
        state.model_label = None;
        state.model_id = None;
        state.version += 1;
    }

    fn debug(&self, path: &str, query: &str) -> Option<HttpReply> {
        let reply = |body: String| HttpReply { status: 200, content_type: "application/json", body: body.into_bytes() };
        match path {
            "/debug/view" => {
                let mut state = self.session.lock();
                state.want_three_d = Some(query.contains("three_d=1"));
                state.version += 1;
                Some(reply(json!({"three_d": state.want_three_d}).to_string()))
            }
            "/debug/state" => {
                let state = self.session.lock();
                Some(reply(json!({"finished": state.finished(), "empty": state.game.empty()}).to_string()))
            }
            // A move as if by hand: "move=f6" or "move=swap".
            "/debug/play" => {
                let mut state = self.session.lock();
                let n = state.game.n();
                let m = query.strip_prefix("move=").and_then(|t| Move::parse(t, n).ok());
                let done = m.is_some_and(|m| state.board_play(m));
                Some(reply(json!({"played": done}).to_string()))
            }
            _ => None,
        }
    }
}
