//! Dots and Boxes as a game the hub serves. Nothing is hidden: the state shows the whole
//! board, the lines still open, and each side's last turn.

use std::path::PathBuf;
use std::time::Duration;

use dots_core::{BoxAt, Drawn, Line, Outcome, Side};
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use serde_json::{Value, json};

use crate::session::{Opponent, Session, State};

pub struct DotsGame {
    pub session: Session,
}

impl DotsGame {
    pub fn new(session: Session) -> DotsGame {
        DotsGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "dots_and_boxes",
    title: "Dots and Boxes",
    about: "Draw lines, close boxes, claim the most.",
    ready: true,
};

/// "b1", "b1 and c1", "a1, b1 and c1".
fn names(boxes: &[BoxAt]) -> String {
    let all: Vec<String> = boxes.iter().map(ToString::to_string).collect();
    match all.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// What the model's line did, to follow "Played " (the hub adds the period).
pub fn drawn_words(state: &State, drawn: &Drawn) -> String {
    let me = drawn.side;
    let mut out = drawn.line.to_string();
    if drawn.boxes.is_empty() {
        out.push_str(": it closes no box");
    } else {
        out.push_str(&format!(": closes {} (yours, {} now)", names(&drawn.boxes), state.game.score(me)));
    }
    match state.game.outcome() {
        Some(_) => {
            let (mine, theirs) = (state.game.score(me), state.game.score(me.other()));
            let verdict = match mine.cmp(&theirs) {
                std::cmp::Ordering::Greater => "you won",
                std::cmp::Ordering::Less => "the person won",
                std::cmp::Ordering::Equal => "a draw",
            };
            out.push_str(&format!(". The game is over: {verdict}, {mine} boxes to {theirs}"));
        }
        None if drawn.again => out.push_str(". Draw again"),
        None => out.push_str("; the person draws next: call game_wait"),
    }
    out
}

/// The board as text: dots `+`, lines `---` and `|`, boxes marked by owner.
fn ascii(state: &State, mark: impl Fn(Option<Side>) -> char) -> String {
    let game = &state.game;
    let n = game.n();
    let mut out = String::from("    ");
    for c in 0..=n {
        out.push((b'a' + c) as char);
        if c < n {
            out.push_str("   ");
        }
    }
    out.push('\n');
    for r in 0..=n {
        out.push_str(&format!("{:>2}  ", r + 1));
        for c in 0..=n {
            out.push('+');
            if c < n {
                let across = Line { from: dots_core::Dot { col: c, row: r }, down: false };
                out.push_str(if game.is_drawn(across) { "---" } else { "   " });
            }
        }
        out.push('\n');
        if r < n {
            out.push_str("    ");
            for c in 0..=n {
                let down = Line { from: dots_core::Dot { col: c, row: r }, down: true };
                out.push(if game.is_drawn(down) { '|' } else { ' ' });
                if c < n {
                    out.push_str(&format!(" {} ", mark(game.owner(BoxAt { col: c, row: r }))));
                }
            }
            out.push('\n');
        }
    }
    out
}

/// A side's last turn in words: its lines in order, and what they closed.
fn last_turn(state: &State, side: Side) -> Option<String> {
    let moves = state.game.moves();
    let end = moves.iter().rposition(|d| d.side == side)?;
    let start = moves[..end].iter().rposition(|d| d.side != side).map_or(0, |i| i + 1);
    let lines: Vec<String> = moves[start..=end].iter().map(|d| d.line.to_string()).collect();
    let boxes: Vec<BoxAt> = moves[start..=end].iter().flat_map(|d| d.boxes.clone()).collect();
    let closed = if boxes.is_empty() { String::new() } else { format!(" (closed {})", names(&boxes)) };
    Some(format!("{}{closed}", lines.join(", ")))
}

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    describe_from(state, state.model_side())
}

/// The state as the model playing for the person reads it: the same words from the person's
/// side, the other side called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    let side = (state.opponent == crate::session::Opponent::Model).then_some(state.person);
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, side)))
}

/// The state from `side`'s seat; `None` watches a game between two people.
fn describe_from(state: &State, side: Option<Side>) -> String {
    let game = &state.game;
    let n = game.n();
    let watching = side.is_none();
    let me = side.unwrap_or(Side::Second);
    let them = me.other();
    let mut out = format!("Dots and Boxes, {n} by {n} boxes ({} by {} dots).\n", n + 1, n + 1);
    match game.outcome() {
        Some(Outcome::Won(w)) if !watching => out.push_str(if w == me { "Game over: you won.\n" } else { "Game over: the person won.\n" }),
        Some(Outcome::Draw) => out.push_str("Game over: a draw.\n"),
        Some(Outcome::Resigned(side)) if !watching => {
            out.push_str(if side == me { "Game over: you resigned.\n" } else { "Game over: the person resigned. You won.\n" })
        }
        Some(_) => out.push_str("Game over.\n"),
        None if state.stopped => out.push_str("Game stopped with no result. game_open starts another.\n"),
        None => {}
    }
    if watching {
        out.push_str("This game is between two people at the board; you have no side in it.\n");
        out.push_str("The board (dots +, lines --- across and | down, boxes B for blue and R for red, row 1 at the top):\n");
        let blue = state.blue();
        out.push_str(&ascii(state, |o| match o {
            Some(s) if s == blue => 'B',
            Some(_) => 'R',
            None => ' ',
        }));
        return out;
    }
    out.push_str(&format!(
        "You play {}; the person plays {}. {} drew first.\n",
        if me == state.blue() { "blue" } else { "red" },
        if me == state.blue() { "red" } else { "blue" },
        if game.first() == me { "You" } else { "The person" }
    ));
    out.push_str("The board (dots +, lines --- across and | down, your boxes M, the person's P, row 1 at the top):\n");
    out.push_str(&ascii(state, |o| match o {
        Some(s) if s == me => 'M',
        Some(_) => 'P',
        None => ' ',
    }));
    let open = game.open_lines();
    let left = usize::from(n) * usize::from(n) - usize::from(game.score(me)) - usize::from(game.score(them));
    out.push_str(&format!(
        "Boxes: you {}, the person {}; {left} still open. Lines drawn: {} of {}.\n",
        game.score(me),
        game.score(them),
        game.moves().len(),
        game.moves().len() + open.len()
    ));
    if let Some(turn) = last_turn(state, them) {
        out.push_str(&format!("The person's last turn: {turn}.\n"));
    }
    if let Some(turn) = last_turn(state, me) {
        out.push_str(&format!("Your last turn: {turn}.\n"));
    }
    if game.outcome().is_none() && !state.stopped {
        if game.turn() == Some(me) {
            let again = game.moves().last().is_some_and(|d| d.side == me && d.again);
            out.push_str(if again {
                "It is your turn again: you closed a box, so draw another line.\n"
            } else {
                "It is your turn: draw one line, written by its two dots, like a1-b1 (across) or a1-a2 (down). A line that closes a box claims it and you draw again.\n"
            });
            let list: Vec<String> = open.iter().map(ToString::to_string).collect();
            out.push_str(&format!("Lines still open: {}.\n", list.join(", ")));
        } else {
            out.push_str("It is the person's turn: call game_wait.\n");
        }
    }
    out
}

fn random_side() -> Side {
    if game_luck::coin() { Side::First } else { Side::Second }
}

/// "5x5", "5 x 5", "5": the boxes a side.
fn read_size(text: &str) -> Result<u8, String> {
    let t = text.trim().to_lowercase();
    let first = t.split(|c: char| c == 'x' || c == '×' || c.is_whitespace()).find(|w| !w.is_empty()).unwrap_or("");
    first
        .parse::<u8>()
        .ok()
        .filter(|n| (3..=7).contains(n))
        .ok_or_else(|| format!("setup is the board's size, 3 to 7 boxes a side (like 5x5), not '{}'", text.trim()))
}

impl LiveGame for DotsGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/dots_and_boxes.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        (
            "The board: brass dots in rows and columns, column letters on top, row numbers on the left (row 1 at the top). Blue sticks and tiles are the person's, red ones yours; the last line is outlined in gold.".to_owned(),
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
        let n = match arg_str(options, "setup").map(str::trim) {
            None | Some("") => 5,
            Some(t) => read_size(t)?,
        };
        let mut state = self.session.lock();
        state.new_game_from(Opponent::Model, model.other(), n, Side::First);
        let given = |key: &str| arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect::<String>());
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok(format!(
            "New game of Dots and Boxes started: {n} by {n} boxes. You are red. {}",
            if model == Side::First { "You draw first." } else { "The person draws first." }
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished() || state.model_side().is_none_or(|mine| state.game.turn() == Some(mine))
        })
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
            other => Err(format!("Dots and Boxes has no action called '{other}'.")),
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
            "The board: brass dots in rows and columns, column letters on top, row numbers on the left (row 1 at the top). Blue sticks and tiles are yours (the person's side, which you play), red ones your opponent's; the last line is outlined in gold.".to_owned(),
            crate::picture::png(&state, size),
        )
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.game.turn() == Some(state.person))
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
                let open: Vec<String> = state.game.open_lines().iter().map(ToString::to_string).collect();
                Some(reply(json!({"finished": state.finished(), "open": open}).to_string()))
            }
            // A line drawn as if by hand: "line=a1-b1".
            "/debug/draw" => {
                let mut state = self.session.lock();
                let n = state.game.n();
                let line = query.strip_prefix("line=").and_then(|t| Line::parse(t, n).ok());
                let done = line.is_some_and(|l| state.board_draw(l));
                Some(reply(json!({"drawn": done}).to_string()))
            }
            _ => None,
        }
    }
}
