//! Backgammon as a game the hub serves.

use std::path::PathBuf;
use std::time::Duration;

use backgammon_core::{Board, Game, Place, Side, Step};
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use serde_json::{Value, json};

use crate::picture::Extras;
use crate::session::{Opponent, Session, State};

pub struct BackgammonGame {
    pub session: Session,
}

impl BackgammonGame {
    pub fn new(session: Session) -> BackgammonGame {
        BackgammonGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "backgammon",
    title: "Backgammon",
    about: "A race of fifteen checkers, decided by two dice.",
    ready: true,
};

/// A side's checkers in `counter`'s point numbers: "24: 2, 13: 5, 8: 3, 6: 5".
fn where_they_stand(board: &Board, of: Side, counter: Side) -> String {
    let places: Vec<String> = (1..=24u8)
        .rev()
        .filter_map(|p| match board.at(counter, p) {
            Some((side, n)) if side == of => Some(format!("{p}: {n}")),
            _ => None,
        })
        .collect();
    if places.is_empty() {
        "none on the board".to_owned()
    } else {
        places.join(", ")
    }
}

pub fn step_names(steps: &[Step]) -> Vec<String> {
    let mut names: Vec<String> = steps.iter().map(Step::to_string).collect();
    names.sort_by_key(|n| {
        // Highest starting point first, the bar before everything.
        let from = n.split('/').next().unwrap_or("");
        std::cmp::Reverse(if from == "bar" { 25 } else { from.parse::<u8>().unwrap_or(0) })
    });
    names.dedup();
    names
}

/// The dice of the roll under way, for a picture.
pub fn extras(state: &State) -> Extras {
    if state.finished() {
        return Extras::default();
    }
    let dice = state.game.dice();
    Extras {
        dice: Some((dice.0, dice.1, state.game.dice_left().len())),
        roller: Some(state.game.turn()),
    }
}

/// The state as the model reads it. Everything is in the reader's own point numbers.
pub fn describe(state: &State) -> String {
    describe_from(state, state.model_side())
}

/// The state as the model playing for the person reads it: the same words from the person's
/// side, in the person's point numbers, the other side called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, person_side(state))))
}

/// The person's side when a model sits across from them; none between two people.
fn person_side(state: &State) -> Option<Side> {
    (state.opponent == Opponent::Model).then_some(state.person)
}

/// The state from `side`'s seat, in its point numbers; `None` watches a game between two people.
fn describe_from(state: &State, side: Option<Side>) -> String {
    let game = &state.game;
    let board = game.board();
    // The side whose seat the page is written from.
    let reader = side;
    // Whose numbers the page is written in: the reader's, or White's when it has no side.
    let me = reader.unwrap_or(Side::White);
    // The model across from the person has them at the board; the one playing for them does not.
    let across = if side == state.model_side() { "The person at the board" } else { "The person" };
    let whose = |side: Side| match reader {
        Some(mine) if mine == side => format!("{} (you)", side.name()),
        Some(_) => format!("{} (the person)", side.name()),
        None => side.name().to_owned(),
    };
    let mut out = String::new();
    match game.outcome() {
        Some(outcome) => {
            out.push_str(&format!(
                "Game over: {}, worth {} point{}.\n",
                outcome.words(),
                outcome.points(),
                if outcome.points() == 1 { "" } else { "s" }
            ));
            if let Some(mine) = reader {
                out.push_str(if mine == outcome.winner { "You won.\n" } else { "The person won.\n" });
            }
        }
        None if state.stopped => {
            out.push_str("Game stopped in the middle with no result. game_open starts another.\n");
        }
        None => {
            let dice = game.dice();
            let left: Vec<String> = game.dice_left().iter().map(u8::to_string).collect();
            out.push_str(&format!(
                "Game in progress. {} to move, with a roll of {} and {}; still to play: {}.\n",
                whose(game.turn()),
                dice.0,
                dice.1,
                left.join(", ")
            ));
        }
    }
    match reader {
        Some(mine) => out.push_str(&format!(
            "You play {}. {across} plays {}.\n",
            mine.name(),
            mine.other().name()
        )),
        None => out.push_str(
            "This game is between two people at the board: you have no side in it. \
             game_open starts one against you.\n",
        ),
    }
    out.push_str(&format!(
        "\nPoints are numbered as {} them, 24 down to 1: {} from high numbers to low, come in from \
         the bar on 24 to 19, and bear off from 6 to 1.\n",
        if reader.is_some() { "you count" } else { "white counts" },
        if reader.is_some() { "you move" } else { "white moves" },
    ));
    for (side, label) in [(me, if reader.is_some() { "Your" } else { "White's" }), (me.other(), if reader.is_some() { "Their" } else { "Black's" })] {
        out.push_str(&format!(
            "{label} checkers ({}): {}. On the bar: {}. Borne off: {}. Pips left: {}.\n",
            side.name(),
            where_they_stand(board, side, me),
            board.bar(side),
            board.off(side),
            board.pips(side)
        ));
    }
    if let Some(last) = game.turns().last() {
        out.push_str(&format!(
            "Last turn: {} rolled {} and {} and played {}{}.\n",
            whose(last.side),
            last.dice.0,
            last.dice.1,
            last.notation(),
            // The other side's turn is written as that side counts the points.
            if last.side != me && !last.steps.is_empty() {
                format!(" (in {}'s own point numbers)", last.side.name())
            } else {
                String::new()
            }
        ));
    }
    if !state.finished() {
        match reader {
            Some(mine) if mine == game.turn() => {
                let played: Vec<String> = game.steps_this_turn().iter().map(Step::to_string).collect();
                if !played.is_empty() {
                    out.push_str(&format!("Played so far this turn: {}.\n", played.join(" ")));
                }
                out.push_str(&format!(
                    "You may play now: {}.\nSend one of them, or a whole turn at once (\"24/18 13/11\").\n",
                    step_names(&game.legal_steps()).join(", ")
                ));
            }
            Some(_) => out.push_str("It is the person's move: call game_wait to wait for it.\n"),
            None => {}
        }
    }
    out
}

/// The picture drawn from `side`'s seat (White's when it has none), in its point numbers, and
/// its words after the state's first `line`.
fn picture_from(state: &State, side: Option<Side>, line: &str, size: u32) -> (String, Vec<u8>) {
    let below = side.unwrap_or(Side::White);
    (
        format!(
            "{line} The board is drawn from {}'s side, with {} point numbers along its edges; \
             white checkers are light, black dark; the dice already played are faded.",
            below.name(),
            if side.is_some() { "your" } else { "white's" }
        ),
        crate::picture::png(state.game.board(), below, &extras(state), size),
    )
}

fn random_side() -> Side {
    let nanos = game_luck::fresh_seed();
    if nanos % 2 == 0 { Side::White } else { Side::Black }
}

fn new_seed() -> u64 {
    game_luck::fresh_seed()
        ^ 0x51ED_2701_93AC_B5E3
}

impl LiveGame for BackgammonGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/backgammon.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let line = describe(&state).lines().next().unwrap_or_default().to_owned();
        picture_from(&state, state.model_side(), &line, size)
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        // Colours only: who moves first is decided by the opening roll.
        let model = match arg_str(options, "play_as").unwrap_or("second") {
            "white" | "first" => Side::White,
            "black" | "second" => Side::Black,
            "random" => random_side(),
            other => {
                return Err(format!(
                    "play_as is white, black, first, second or random, not '{other}'"
                ));
            }
        };
        let seed = match arg_str(options, "setup") {
            // A number: the seed of the dice, to play the same rolls again.
            Some(text) => text
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("setup is the seed of the dice, a whole number, not '{text}'"))?,
            None => new_seed(),
        };
        let mut state = self.session.lock();
        state.new_game(Opponent::Model, model.other(), Game::new(seed));
        // The name on the screen: the one the model chose, else its model's name.
        let given = |key: &str| {
            arg_str(options, key)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| l.chars().take(60).collect::<String>())
        };
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        let opening = state.game.dice();
        Ok(format!(
            "New game of backgammon started. Opening roll: white {}, black {}, so {} moves first.",
            opening.0,
            opening.1,
            state.game.turn().name()
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished() || state.model_side().is_none_or(|mine| state.game.turn() == mine)
        })
    }

    fn actions(&self) -> Vec<Action> {
        let state = self.session.lock();
        if state.finished() || state.model_side().is_none() {
            return Vec::new();
        }
        vec![Action {
            name: "resign",
            about: "you give up; the person wins one point",
        }]
    }

    fn act(&self, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        let Some(mine) = state.model_side() else {
            return Err("You have no side in this game.".to_owned());
        };
        match action {
            "resign" if state.resign(mine) => Ok("You resigned.".to_owned()),
            "resign" => Err("The game is already over.".to_owned()),
            other => Err(format!("Backgammon has no action called '{other}'.")),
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
        let side = person_side(&state);
        let first = describe_from(&state, side);
        let line = game_mcp::seat::reword(first.lines().next().unwrap_or_default());
        picture_from(&state, side, &line, size)
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    /// The game rolls for each side as its turn begins and passes a roll that allows nothing,
    /// so the person's side to move means their dice are on the board and something can be played.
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
        let reply = |body: String| HttpReply {
            status: 200,
            content_type: "application/json",
            body: body.into_bytes(),
        };
        match path {
            "/debug/view" => {
                let mut state = self.session.lock();
                state.want_three_d = Some(query.contains("three_d=1"));
                state.version += 1;
                Some(reply(json!({"three_d": state.want_three_d}).to_string()))
            }
            "/debug/state" => {
                let state = self.session.lock();
                let mut steps: Vec<String> = state.game.legal_steps().iter().map(Step::to_string).collect();
                steps.dedup();
                Some(reply(
                    json!({
                        "turn": state.game.turn().name(),
                        "person": state.person.name(),
                        "model": state.model_side().is_some(),
                        "finished": state.finished(),
                        "status": state.status_word(),
                        "turns": state.game.turns().len(),
                        "steps": steps,
                    })
                    .to_string(),
                ))
            }
            // A press on the board, through the window's own handling: "place=13", bar, off.
            "/debug/press" => {
                let place = match query.strip_prefix("place=") {
                    Some("bar") => Some(Place::Bar),
                    Some("off") => Some(Place::Off),
                    Some(n) => n.parse().ok().map(Place::Point),
                    None => None,
                };
                let mut state = self.session.lock();
                state.want_press = place;
                state.version += 1;
                Some(reply(json!({"pressed": place.is_some()}).to_string()))
            }
            // A step made as if by hand on the board: "from=24&to=18" (bar and off by name).
            "/debug/board" => {
                let place = |key: &str| -> Option<Place> {
                    let value = query.split('&').find_map(|kv| kv.strip_prefix(key))?;
                    match value {
                        "bar" => Some(Place::Bar),
                        "off" => Some(Place::Off),
                        n => n.parse().ok().map(Place::Point),
                    }
                };
                let mut state = self.session.lock();
                let done = match (place("from="), place("to=")) {
                    (Some(from), Some(to)) => state.board_step(from, to),
                    _ => false,
                };
                Some(reply(json!({"played": done}).to_string()))
            }
            _ => None,
        }
    }
}
