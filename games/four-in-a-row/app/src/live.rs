//! Four in a row as a game the hub serves.

use std::path::PathBuf;
use std::time::Duration;

use four_in_a_row_core::{Outcome, Side, read_column};
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use serde_json::{Value, json};

use crate::session::{Opponent, Session, State};

pub struct FourGame {
    pub session: Session,
}

impl FourGame {
    pub fn new(session: Session) -> FourGame {
        FourGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "four_in_a_row",
    title: "Four in a row",
    about: "Drop discs into columns, line up four.",
    ready: true,
};

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    describe_from(state, state.model_side())
}

/// The state as the model playing for the person reads it: the same words from the person's
/// side, the other side called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, person_side(state))))
}

/// The person's side when a model sits across from them; none between two people.
fn person_side(state: &State) -> Option<Side> {
    (state.opponent == Opponent::Model).then_some(state.person)
}

/// The state from `side`'s seat; `None` watches a game between two people.
fn describe_from(state: &State, side: Option<Side>) -> String {
    let game = &state.game;
    // The side whose seat the page is written from.
    let reader = side;
    let mark = |side: Side| if side == Side::First { "X" } else { "O" };
    let whose = |side: Side| match reader {
        Some(mine) if mine == side => format!("{} (you, {})", side.name(), mark(side)),
        Some(_) => format!("{} (the person, {})", side.name(), mark(side)),
        None => format!("{} ({})", side.name(), mark(side)),
    };
    let mut out = String::new();
    match game.outcome() {
        Some(Outcome::Line(side, cells)) => {
            let at: Vec<String> = cells.iter().map(ToString::to_string).collect();
            out.push_str(&format!("Game over: {} made four in a line at {}.\n", whose(*side), at.join(", ")));
        }
        Some(Outcome::Full) => out.push_str("Game over: the frame is full with no line of four. A draw.\n"),
        Some(Outcome::Resigned(side)) => out.push_str(&format!("Game over: {} resigned.\n", whose(*side))),
        None if state.stopped => out.push_str("Game stopped in the middle with no result. game_open starts another.\n"),
        None => out.push_str(&format!("Game in progress. {} to move.\n", whose(game.turn()))),
    }
    if let (Some(mine), Some(outcome)) = (reader, game.outcome()) {
        match outcome.winner() {
            Some(w) if w == mine => out.push_str("You won.\n"),
            Some(_) => out.push_str("The person won.\n"),
            None => {}
        }
    }
    match reader {
        Some(mine) => out.push_str(&format!(
            "You play {}, your discs are {}. The person plays {} ({}). First moves first.\n",
            mine.name(),
            mark(mine),
            mine.other().name(),
            mark(mine.other())
        )),
        None => out.push_str("This game is between two people at the frame: you have no side in it.\n"),
    }
    out.push_str(
        "Rules: drop a disc into a column that is not full; it falls to the lowest empty row. Four \
         of your discs in a line, across, up or diagonal, win. A full frame with no line is a draw.\n",
    );
    out.push_str("\nThe frame, top row first (X first's discs, O second's, . empty); columns 1 to 7, rows 1 to 6 from the bottom:\n");
    out.push_str(&game.board().ascii());
    if let Some(last) = game.drops().last() {
        out.push_str(&format!(
            "Last move: {} dropped into column {}, landing on row {}.\n",
            whose(last.side),
            last.cell.col + 1,
            last.cell.row + 1
        ));
    }
    if !state.finished() {
        match reader {
            Some(mine) if mine == game.turn() => {
                let open: Vec<String> = game.open_columns().iter().map(|c| (c + 1).to_string()).collect();
                out.push_str(&format!("You may drop into columns: {}.\nSend one column number.\n", open.join(", ")));
            }
            Some(_) => out.push_str("It is the person's move: call game_wait to wait for it.\n"),
            None => {}
        }
    }
    out
}

/// The words beside the picture, after the state's first `line`; `mine` is the reader's side.
/// The frame is seen from the front by both sides alike.
fn picture_words(line: &str, mine: Option<Side>) -> String {
    let colours = crate::picture::side_words();
    let yours = match mine {
        Some(Side::First) => format!(", so your discs are {}", colours.0),
        Some(Side::Second) => format!(", so your discs are {}", colours.1),
        None => String::new(),
    };
    format!(
        "{line} The frame seen from the front, columns 1 to 7 numbered below it; the first \
         side's discs are {}, the second side's {}{yours}; the last disc is ringed.",
        colours.0, colours.1
    )
}

fn random_side() -> Side {
    let nanos = game_luck::fresh_seed();
    if nanos % 2 == 0 { Side::First } else { Side::Second }
}

impl LiveGame for FourGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/four_in_a_row.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let line = describe(&state).lines().next().unwrap_or_default().to_owned();
        (picture_words(&line, state.model_side()), crate::picture::png(&state, size))
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let model = match arg_str(options, "play_as").unwrap_or("second") {
            "first" => Side::First,
            "second" => Side::Second,
            "random" => random_side(),
            other => return Err(format!("play_as is first, second or random, not '{other}'")),
        };
        if let Some(setup) = arg_str(options, "setup") {
            return Err(format!("four in a row takes no setup, not '{setup}'"));
        }
        let mut state = self.session.lock();
        state.new_game(Opponent::Model, model.other());
        let given = |key: &str| {
            arg_str(options, key)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| l.chars().take(60).collect::<String>())
        };
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok("New game of four in a row started.".to_owned())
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
            about: "you give up; the person wins",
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
            other => Err(format!("Four in a row has no action called '{other}'.")),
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
        (picture_words(&line, side), crate::picture::png(&state, size))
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
                Some(reply(
                    json!({
                        "turn": state.game.turn().name(),
                        "person": state.person.name(),
                        "finished": state.finished(),
                        "open": state.game.open_columns(),
                        "drops": state.game.drops().len(),
                    })
                    .to_string(),
                ))
            }
            // A disc dropped as if by hand: "col=4".
            "/debug/drop" => {
                let col = query.strip_prefix("col=").and_then(read_column);
                let mut state = self.session.lock();
                let done = col.is_some_and(|c| state.board_drop(c));
                Some(reply(json!({"dropped": done}).to_string()))
            }
            _ => None,
        }
    }
}
