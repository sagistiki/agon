//! Bulls and Cows as a game the hub serves. The model reads both columns and its own code;
//! never the person's code. A model playing for the person reads the person's code, never
//! the model's.

use std::path::PathBuf;
use std::time::Duration;

use bulls_core::{Outcome, Side};
use game_mcp::arg_str;
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use serde_json::Value;

use crate::session::{Session, State};

pub const INFO: GameInfo = GameInfo {
    id: "bulls_and_cows",
    title: "Bulls and Cows",
    about: "Crack the other's secret code of different digits.",
    ready: true,
};

pub struct BullsGame {
    pub session: Session,
}

impl BullsGame {
    pub fn new(session: Session) -> BullsGame {
        BullsGame { session }
    }
}

/// A column of guesses as lines: "1) 1234: 1 bull, 2 cows".
fn column(state: &State, side: Side) -> String {
    let lines: Vec<String> = state
        .game
        .guesses()
        .iter()
        .filter(|g| g.side == side)
        .enumerate()
        .map(|(i, g)| format!("  {}) {}: {}", i + 1, g.code, g.answer))
        .collect();
    if lines.is_empty() { "  none yet".to_owned() } else { lines.join("\n") }
}

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    describe_from(state, Side::Model)
}

/// The state as the model playing for the person reads it: the same words from the person's
/// side, the other side called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, Side::Person)))
}

/// The state from `me`'s seat, "the person" being the other side: its own code and both
/// columns, never the other side's code.
fn describe_from(state: &State, me: Side) -> String {
    let them = me.other();
    let n = state.game.n();
    let mut out = format!("Bulls and Cows, codes of {n} different digits (0 to 9).\n");
    if state.stopped {
        out.push_str("The game was stopped with no result.\n");
    }
    match state.game.outcome() {
        Some(Outcome::Won(side)) if side == me => out.push_str("Game over: you cracked their code. You win.\n"),
        Some(Outcome::Won(_)) => out.push_str("Game over: the person cracked your code. They win.\n"),
        Some(Outcome::Draw) => out.push_str("Game over: a draw.\n"),
        Some(Outcome::Resigned(side)) if side == me => out.push_str("Game over: you resigned.\n"),
        Some(Outcome::Resigned(_)) => out.push_str("Game over: the person resigned. You win.\n"),
        None => {}
    }
    match state.game.code(me) {
        Some(code) => out.push_str(&format!("Your code: {code} (only you know it).\n")),
        None => out.push_str("You have not chosen your secret code yet.\n"),
    }
    out.push_str(&format!("Your guesses at their code:\n{}\n", column(state, me)));
    out.push_str(&format!("Their guesses at your code:\n{}\n", column(state, them)));
    match state.game.last_guess() {
        Some(side) if side == me => out.push_str(
            "The person cracked your code. You have one last guess: cracking theirs too makes a draw.\n",
        ),
        Some(_) => {
            out.push_str("You cracked their code. The person has one last guess: if it cracks yours, a draw.\n")
        }
        None => {}
    }
    if !state.finished() {
        let now = if !state.game.has_code(me) {
            format!("Now: choose your secret code, as code 4721 ({n} different digits)")
        } else if !state.game.has_code(them) {
            "Now: the person is writing their code. Call game_wait".to_owned()
        } else if state.game.turn() == Some(me) {
            format!("Now: your guess, as guess 5630 ({n} different digits)")
        } else {
            "Now: the person is guessing. Call game_wait".to_owned()
        };
        out.push_str(&format!("{now}.\n"));
        out.push_str(&format!(
            "{} first. Bulls are digits in the right place; cows are digits of the code in another place. \
             If the first to guess cracks the code, the other gets one last guess: cracking it too is a draw. \
             After {} guesses each with no crack, a draw.\n",
            if state.game.first() == me { "You guess" } else { "The person guesses" },
            bulls_core::MOST_GUESSES
        ));
    }
    out
}

impl LiveGame for BullsGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/bulls_and_cows.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        (
            "The notebook page from your side: your guesses at their code on the left, theirs at yours on the right, \
             each with its answer (a filled green dot for a bull, a ring for a cow); your code at the bottom in red, \
             theirs as blank lines."
                .to_owned(),
            crate::picture::png(&state, size),
        )
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let first = match arg_str(options, "play_as").unwrap_or("second") {
            "first" => Side::Model,
            "second" => Side::Person,
            "random" => {
                if game_luck::coin() {
                    Side::Model
                } else {
                    Side::Person
                }
            }
            other => return Err(format!("play_as is first, second or random, not '{other}'")),
        };
        let n = match arg_str(options, "setup").map(str::trim) {
            None | Some("") => 4,
            Some(t) => t
                .trim_end_matches("digits")
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|n| (3..=5).contains(n))
                .ok_or_else(|| format!("setup is how many digits a code has, 3, 4 or 5, not '{t}'"))?,
        };
        let mut state = self.session.lock();
        state.new_game(n, first);
        let given = |key: &str| arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect::<String>());
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok(format!(
            "New game of Bulls and Cows: codes of {n} different digits. Choose your secret code first, as game_move \"code 4721\"; \
             the person writes theirs at the window. {} guesses first.",
            if first == Side::Model { "You" } else { "The person" }
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.models_turn())
    }

    fn actions(&self) -> Vec<Action> {
        if self.session.lock().finished() {
            return Vec::new();
        }
        vec![Action { name: "resign", about: "you give up; the person wins" }]
    }

    fn act(&self, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        match action {
            "resign" if state.resign(Side::Model) => Ok("You resigned.".to_owned()),
            "resign" => Err("The game is already over.".to_owned()),
            other => Err(format!("Bulls and Cows has no action called '{other}'.")),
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
            "The notebook page from your side (the person's, which you play): your guesses at your opponent's code on the \
             left, theirs at yours on the right, each with its answer (a filled green dot for a bull, a ring for a cow); \
             your code at the bottom in red, theirs as blank lines."
                .to_owned(),
            crate::picture::png_from(&state, Side::Person, size),
        )
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished() || !state.game.has_code(Side::Person) || state.game.turn() == Some(Side::Person)
        })
    }

    fn your_seen(&self, introduced: Option<(&str, &str)>, name: Option<&str>) {
        self.session.you_seen(introduced, name);
    }

    fn your_leave(&self) {
        self.session.you_leave();
    }

    fn forget(&self) {
        let mut state = self.session.lock();
        state.client = None;
        state.model_label = None;
        state.model_id = None;
        state.version += 1;
    }

    /// The record opens when the game is over: the codes are each side's own until then.
    fn record_while_playing(&self) -> bool {
        false
    }
}
