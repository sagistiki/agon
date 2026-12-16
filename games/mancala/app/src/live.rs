//! Mancala as a game the hub serves. Everything is on the board for both to see, so the
//! state shows the whole board, and the sowings since the model last moved.

use std::path::PathBuf;
use std::time::Duration;

use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use mancala_core::{Outcome, PITS, Side, Sown, Spot, read_pit};
use serde_json::{Value, json};

use crate::session::{Opponent, Session, State};

pub struct MancalaGame {
    pub session: Session,
}

impl MancalaGame {
    pub fn new(session: Session) -> MancalaGame {
        MancalaGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "mancala",
    title: "Mancala",
    about: "Sow stones around the pits, gather the most.",
    ready: true,
};

/// A sowing in words, seen by `me` (the model's side).
pub fn sown_words(s: &Sown, me: Side) -> String {
    sown_words_by(s, me, "The person")
}

/// A sowing in words, seen by `me`, the other side called `other` ("The person", "Your opponent").
pub fn sown_words_by(s: &Sown, me: Side, other: &str) -> String {
    let mine = s.side == me;
    let other_low = lower(other);
    let (who, whose) = if mine { ("You", "your") } else { (other, "their") };
    let mut out = format!("{who} sowed {} stone{} from {whose} pit {}", s.path.len(), if s.path.len() == 1 { "" } else { "s" }, s.pit + 1);
    match s.path.last() {
        Some(Spot::Store(side)) if *side == s.side => out.push_str(&format!(", the last into {whose} store")),
        Some(Spot::Pit(side, i)) => out.push_str(&format!(
            ", the last into {} pit {}",
            if *side == me { "your" } else { "their" },
            i + 1
        )),
        _ => {}
    }
    if let Some((_, Spot::Pit(_, j), n)) = s.capture {
        out.push_str(&format!(
            ", capturing it and the {n} stone{} opposite in {} pit {}",
            if n == 1 { "" } else { "s" },
            if mine { "their" } else { "your" },
            j + 1
        ));
    }
    if s.again {
        out.push_str(if mine { "; you move again" } else { "; they move again" });
    }
    if let Some(left) = s.swept {
        out.push_str(&format!(
            ". A row was empty: the stones left in the pits went to their owners' stores ({} to you, {} to {other_low})",
            left[me as usize],
            left[me.other() as usize]
        ));
    }
    out.push('.');
    out
}

fn lower(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().collect::<String>() + c.as_str())
}

/// Whose eyes the state is written for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// The model across from the person.
    Against,
    /// The model playing for the person.
    ForYou,
}

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    describe_as(state, View::Against)
}

/// The state as the model playing for the person reads it.
pub fn describe_for_you(state: &State) -> String {
    describe_as(state, View::ForYou)
}

fn describe_as(state: &State, view: View) -> String {
    let game = &state.game;
    let board = game.board();
    let (me, watching, other) = match view {
        View::Against => (state.model_side().unwrap_or(Side::First), state.model_side().is_none(), "The person"),
        View::ForYou => (state.person, state.opponent == Opponent::Person, "Your opponent"),
    };
    let them = me.other();
    let low = lower(other);
    let mut out = String::new();
    if view == View::ForYou {
        out.push_str("You play for the person: you make their moves at their board, against the model across from them.\n");
    }
    match game.outcome() {
        Some(Outcome::Stores { winner, first, second }) => {
            let (mine, theirs) = if me == Side::First { (first, second) } else { (second, first) };
            out.push_str(&format!("Game over: stores {mine} (you) to {theirs} ({low}). "));
            out.push_str(&match winner {
                Some(w) if *w == me => "You won.\n".to_owned(),
                Some(_) => format!("{other} won.\n"),
                None => "A draw.\n".to_owned(),
            });
        }
        Some(Outcome::Resigned(side)) => out.push_str(&if *side == me {
            "Game over: you resigned.\n".to_owned()
        } else {
            format!("Game over: {low} resigned. You won.\n")
        }),
        None if state.stopped => out.push_str("Game stopped with no result.\n"),
        None => {}
    }
    if watching {
        out.push_str(match view {
            View::Against => "This game is between two people at the board; you have no side in it.\n",
            View::ForYou => "This game is between two people at the board; no one plays for the person in it.\n",
        });
    }
    out.push_str(&format!(
        "Mancala (Kalah), {} stones a pit at the start. You play {}; {} moved first.\n",
        game.stones,
        me.name(),
        if me == Side::First { "you".to_owned() } else { low.clone() }
    ));
    out.push_str(&format!("The board from your side ({low}'s row on top, as it lies across from you; your row below):\n"));
    out.push_str(&board.ascii(me));
    let row = |side: Side| (0..PITS).map(|i| board.pits[side as usize][i].to_string()).collect::<Vec<_>>().join(" ");
    out.push_str(&format!("Your pits 1 to 6 from your left: {}. Your store (on your right): {}.\n", row(me), board.stores[me as usize]));
    out.push_str(&format!(
        "{other}'s pits 1 to 6 from their left: {}. Their store (on your left): {}.\n",
        row(them),
        board.stores[them as usize]
    ));
    out.push_str("Your pit n lies opposite their pit 7 - n.\n");
    // The sowings since this side last moved: what it saw happen.
    let moves = game.moves();
    let since = moves.iter().rposition(|m| m.side == me).map_or(0, |i| i + 1);
    let recent: Vec<String> = moves[since..].iter().map(|s| sown_words_by(s, me, other)).collect();
    if !recent.is_empty() && !watching {
        out.push_str(&format!("Since your last move: {}\n", recent.join(" ")));
    } else if let Some(last) = moves.last() {
        out.push_str(&format!("Last move: {}\n", sown_words_by(last, me, other)));
    }
    if !game.is_over() && !state.stopped && !watching {
        if game.turn() == me {
            let legal: Vec<String> = game.legal().iter().map(|p| (p + 1).to_string()).collect();
            out.push_str(&format!("It is your move: sow from pit {}.\n", legal.join(", ")));
        } else {
            out.push_str(&format!("It is {low}'s move: call game_wait.\n"));
        }
    }
    out
}

fn random_side() -> Side {
    let nanos = game_luck::fresh_seed();
    if nanos.is_multiple_of(2) { Side::First } else { Side::Second }
}

impl LiveGame for MancalaGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/mancala.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        (
            "The board from your side: your six pits along the bottom, numbered 1 to 6 from your left, your store on the right; the person's row on top with their store on the left. Each pit's count is written beside it.".to_owned(),
            crate::picture::png(&state, size),
        )
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let model = match arg_str(options, "play_as").unwrap_or("second") {
            "first" => Side::First,
            "second" => Side::Second,
            "random" => random_side(),
            other => return Err(format!("play_as is first, second or random, not '{other}'")),
        };
        let stones = match arg_str(options, "setup").map(str::trim) {
            None | Some("") => 4,
            Some(t) => t
                .trim_end_matches(" stones")
                .parse::<u8>()
                .ok()
                .filter(|n| (3..=6).contains(n))
                .ok_or_else(|| format!("setup is the stones in each pit at the start, 3 to 6, not '{t}'"))?,
        };
        let mut state = self.session.lock();
        state.new_game(Opponent::Model, model.other(), stones);
        let given = |key: &str| arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect::<String>());
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok(format!(
            "New game of mancala started: {stones} stones in each pit. {}",
            if model == Side::First { "You move first." } else { "The person moves first." }
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.model_side().is_none_or(|mine| state.game.turn() == mine))
    }

    fn actions(&self) -> Vec<Action> {
        let state = self.session.lock();
        if state.finished() || state.model_side().is_none() {
            return Vec::new();
        }
        vec![Action { name: "resign", about: "you give up; the person wins" }]
    }

    fn act(&self, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        let Some(mine) = state.model_side() else {
            return Err("You have no side in this game.".to_owned());
        };
        match action {
            "resign" if state.resign(mine) => Ok("You resigned.".to_owned()),
            "resign" => Err("The game is already over.".to_owned()),
            other => Err(format!("Mancala has no action called '{other}'.")),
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
            "The board from the person's side, which you play: their six pits along the bottom, numbered 1 to 6 from the left, their store on the right; the opponent's row on top. Each pit's count is written beside it.".to_owned(),
            crate::picture::png_from(&state, state.person, size),
        )
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.game.turn() == state.person)
    }

    fn your_seen(&self, introduced: Option<(&str, &str)>, name: Option<&str>) {
        self.session.you_seen(introduced, name);
    }

    fn your_leave(&self) {
        self.session.you_leave();
    }

    /// The person entered this game from the menu: who was playing it is forgotten, so the
    /// screen offers to connect a model again.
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
                Some(reply(json!({"turn": state.game.turn().name(), "person": state.person.name(), "finished": state.finished(), "legal": state.game.legal()}).to_string()))
            }
            // A pit sown as if by hand: "pit=3".
            "/debug/sow" => {
                let pit = query.strip_prefix("pit=").and_then(read_pit);
                let mut state = self.session.lock();
                let done = pit.is_some_and(|p| state.board_sow(p));
                Some(reply(json!({"sown": done}).to_string()))
            }
            _ => None,
        }
    }
}
