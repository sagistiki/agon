//! Checkers as a game the hub serves.

use std::path::PathBuf;
use std::time::Duration;

use checkers_core::{Game, Rules, Side, Square};
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use serde_json::{Value, json};

use crate::picture::View;
use crate::session::{Opponent, Session, State};

pub struct CheckersGame {
    pub session: Session,
}

impl CheckersGame {
    pub fn new(session: Session) -> CheckersGame {
        CheckersGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "checkers",
    title: "Checkers",
    about: "Jump over their pieces, crown your own.",
    ready: true,
};

/// Every move the side to move may make, written out, in order.
pub fn move_names(game: &Game) -> Vec<String> {
    let mut names: Vec<String> = game.legal_moves().iter().map(ToString::to_string).collect();
    names.sort();
    names.dedup();
    names
}

/// A side's pieces: "men a3, c3; kings d4".
fn pieces_of(game: &Game, side: Side) -> String {
    let (mut men, mut kings) = (Vec::new(), Vec::new());
    for (sq, piece) in game.board().pieces().filter(|(_, p)| p.side == side) {
        if piece.king { kings.push(sq.to_string()) } else { men.push(sq.to_string()) }
    }
    let list = |v: &Vec<String>| if v.is_empty() { "none".to_owned() } else { v.join(" ") };
    format!("men {}; kings {}", list(&men), list(&kings))
}

pub fn rules_words(rules: Rules) -> &'static str {
    match rules {
        Rules::Flying => {
            "flying kings: a man moves one square diagonally forward and takes forward or backward; \
             a king moves and takes along a whole diagonal; a man that reaches the far row while \
             taking becomes a king at once and goes on taking"
        }
        Rules::English => {
            "English checkers: a man moves and takes diagonally forward only; a king moves and takes \
             one square in any diagonal direction; a man that reaches the far row is crowned and its \
             move ends there"
        }
    }
}

/// The last move's first and last squares, for the picture.
pub fn view_of(state: &State) -> View {
    View {
        last: state.game.history().last().map(|p| (p.mv.from(), p.mv.to())),
        hidden: Vec::new(),
    }
}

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
            out.push_str(&format!("Game over: {}.\n", outcome.words()));
            if let (Some(mine), Some(winner)) = (reader, outcome.winner) {
                out.push_str(if mine == winner { "You won.\n" } else { "The person won.\n" });
            }
        }
        None if state.stopped => {
            out.push_str("Game stopped in the middle with no result. game_open starts another.\n");
        }
        None => out.push_str(&format!("Game in progress. {} to move.\n", whose(game.turn()))),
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
        "Rules: {}. Taking is compulsory; any capture may be chosen; a capture goes on while it can. \
         A side with no move loses.\n",
        rules_words(game.rules())
    ));
    out.push_str(
        "\nThe board, white's first row at the bottom (w and b are men, W and B kings, . an empty \
         dark square; pieces stand on the dark squares only):\n",
    );
    out.push_str(&game.board().ascii());
    for side in [Side::White, Side::Black] {
        let (men, kings) = game.board().count(side);
        out.push_str(&format!(
            "{} pieces ({} men, {} kings): {}.\n",
            whose(side),
            men,
            kings,
            pieces_of(game, side)
        ));
    }
    if let Some(last) = game.history().last() {
        let took = match last.took.len() {
            0 => String::new(),
            1 => ", taking one piece".to_owned(),
            n => format!(", taking {n} pieces"),
        };
        let crowned = if last.mv.crowns { ", and was crowned" } else { "" };
        out.push_str(&format!("Last move: {} played {}{took}{crowned}.\n", whose(last.side), last.mv));
    }
    if game.quiet() >= 40 && !game.is_over() {
        out.push_str(&format!(
            "Moves in a row with no capture and no man moved: {} (a draw at 80).\n",
            game.quiet()
        ));
    }
    if !state.finished() {
        match reader {
            Some(mine) if mine == game.turn() => {
                let names = move_names(game);
                let must_take = game.legal_moves().first().is_some_and(|m| m.is_capture());
                out.push_str(&format!(
                    "{} {}.\nSend one, written as above (a capture may give just its first and last squares when only one fits).\n",
                    if must_take { "You must take. Your captures:" } else { "You may play:" },
                    names.join(", ")
                ));
            }
            Some(_) => out.push_str("It is the person's move: call game_wait to wait for it.\n"),
            None => {}
        }
    }
    out
}

/// The picture drawn from `below`'s side, and its words after the state's first `line`.
fn picture_from(state: &State, below: Side, line: &str, size: u32) -> (String, Vec<u8>) {
    (
        format!(
            "{line} The board is drawn from {}'s side, with the files a to h and the rows 1 to 8 \
             on its frame; white pieces are light, black dark; a king wears a gold crown; the last \
             move's two squares are tinted.",
            below.name()
        ),
        crate::picture::png(state.game.board(), below, &view_of(state), size),
    )
}

fn random_side() -> Side {
    let nanos = game_luck::fresh_seed();
    if nanos % 2 == 0 { Side::White } else { Side::Black }
}

impl LiveGame for CheckersGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/checkers.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let line = describe(&state).lines().next().unwrap_or_default().to_owned();
        picture_from(&state, state.model_side().unwrap_or(Side::White), &line, size)
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let rules = match arg_str(options, "setup") {
            Some(text) => Rules::parse(text)
                .ok_or_else(|| format!("setup is the way of playing, \"flying\" or \"english\", not '{text}'"))?,
            None => Rules::Flying,
        };
        let model = match arg_str(options, "play_as").unwrap_or("second") {
            "white" => Side::White,
            "black" => Side::Black,
            "first" => rules.first(),
            "second" => rules.first().other(),
            "random" => random_side(),
            other => {
                return Err(format!(
                    "play_as is white, black, first, second or random, not '{other}'"
                ));
            }
        };
        let mut state = self.session.lock();
        state.new_game(Opponent::Model, model.other(), Game::new(rules));
        let given = |key: &str| {
            arg_str(options, key)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| l.chars().take(60).collect::<String>())
        };
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok(format!(
            "New game of checkers started, {} rules; {} moves first.",
            if rules == Rules::Flying { "flying kings" } else { "English" },
            rules.first().name()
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
            other => Err(format!("Checkers has no action called '{other}'.")),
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
        picture_from(&state, side.unwrap_or(Side::White), &line, size)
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
        let value = |key: &str| {
            query
                .split('&')
                .find_map(|kv| kv.strip_prefix(key))
                .map(|v| v.replace("%20", " "))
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
                        "model": state.model_side().is_some(),
                        "finished": state.finished(),
                        "status": state.status_word(),
                        "moves": move_names(&state.game),
                        "played": state.game.history().len(),
                    })
                    .to_string(),
                ))
            }
            // A move made as if by hand on the board: "move=c3-d4".
            "/debug/board" => {
                let mut state = self.session.lock();
                let read = value("move=").and_then(|text| state.game.read(&text).ok());
                let done = read.is_some_and(|mv| state.board_move(&mv));
                Some(reply(json!({"played": done}).to_string()))
            }
            // A press on a square, through the window's own handling: "square=c3".
            "/debug/press" => {
                let square = value("square=").and_then(|s| Square::parse(&s));
                let mut state = self.session.lock();
                state.want_press = square;
                state.version += 1;
                Some(reply(json!({"pressed": square.is_some()}).to_string()))
            }
            _ => None,
        }
    }
}
