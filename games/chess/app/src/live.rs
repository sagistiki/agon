//! Chess as a game the hub serves: its state in words and as a picture, how a move is made,
//! what else may be done, and its record.

use std::path::PathBuf;
use std::time::Duration;

use chess_core::{Color, Game};
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use serde_json::{Value, json};

use crate::session::{Opponent, Session, State};

/// Chess, live: the one game the window and the server share.
pub struct ChessGame {
    pub session: Session,
}

impl ChessGame {
    pub fn new(session: Session) -> ChessGame {
        ChessGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "chess",
    title: "Chess",
    about: "The classic: two armies of sixteen, mate the king.",
    ready: true,
};

/// The moves so far as numbered text: "1. e4 e5 2. Nf3".
pub fn movetext(game: &Game) -> String {
    let mut out = String::new();
    let mut number = game.start_position().fullmove_number;
    for (i, played) in game.history().iter().enumerate() {
        if !out.is_empty() {
            out.push(' ');
        }
        match played.by {
            Color::White => out.push_str(&format!("{number}. ")),
            Color::Black if i == 0 => out.push_str(&format!("{number}... ")),
            Color::Black => {}
        }
        out.push_str(&played.san);
        if played.by == Color::Black {
            number += 1;
        }
    }
    out
}

fn lost(game: &Game, color: Color) -> String {
    let pieces = game.captured(color);
    if pieces.is_empty() {
        "nothing".to_owned()
    } else {
        pieces
            .iter()
            .map(|kind| kind.name())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    describe_from(state, state.model_color())
}

/// The state as the model playing for the person reads it: the same words from the person's
/// side, the other side called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, person_side(state))))
}

/// The person's side when a model sits across from them; none between two people.
fn person_side(state: &State) -> Option<Color> {
    (state.opponent == Opponent::Model).then_some(state.person)
}

/// The state from `side`'s seat; `None` watches a game between two people.
fn describe_from(state: &State, side: Option<Color>) -> String {
    let game = &state.game;
    let position = game.position();
    let mut out = String::new();
    // The side whose seat the page is written from.
    let reader = side;
    // The model across from the person has them at the board; the one playing for them does not.
    let across = if side == state.model_color() { "The person at the board" } else { "The person" };
    let whose = |color: Color| match reader {
        Some(mine) if mine == color => format!("{} (you)", color.name()),
        Some(_) => format!("{} (the person)", color.name()),
        None => color.name().to_owned(),
    };

    match game.outcome() {
        Some(outcome) => {
            out.push_str(&format!(
                "Game over: {}. Result {}.\n",
                outcome.words(),
                outcome.pgn()
            ));
            if let (Some(mine), Some(winner)) = (reader, outcome.winner()) {
                out.push_str(if mine == winner {
                    "You won.\n"
                } else {
                    "The person won.\n"
                });
            }
        }
        None if state.stopped => {
            out.push_str("Game stopped in the middle with no result. game_open starts another.\n");
        }
        None => {
            out.push_str(&format!(
                "Game in progress, move {}. {} to move.",
                position.fullmove_number,
                whose(game.turn())
            ));
            if game.in_check() {
                out.push_str(" The side to move is in check.");
            }
            out.push('\n');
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
    if let Some(last) = game.last_move() {
        out.push_str(&format!(
            "Last move: {} ({}) by {}.\n",
            last.san,
            last.mv.uci(),
            whose(last.by)
        ));
    }
    if let Some(by) = state.draw_offer {
        if Some(by) == reader {
            out.push_str("Your draw offer is waiting for the person's answer.\n");
        } else if reader == state.model_color() {
            out.push_str("The person offers a draw: answer with game_action (accept_draw or decline_draw), or just play on.\n");
        } else {
            // The seat for the person has no actions: the offer is answered at the board.
            out.push_str("The person offers a draw; it is answered at the board. Play on meanwhile.\n");
        }
    }
    out.push_str(&format!(
        "\nBoard (rank 8 on top, White's pieces in capitals):\n{}\n\nFEN: {}\n",
        position.ascii(),
        position.to_fen()
    ));
    let moves = movetext(game);
    out.push_str(&format!(
        "Moves so far: {}\n",
        if moves.is_empty() { "none" } else { &moves }
    ));
    out.push_str(&format!(
        "Pieces lost: White has lost {}; Black has lost {}.\n",
        lost(game, Color::White),
        lost(game, Color::Black)
    ));
    if !state.finished() {
        let sans = game.legal_sans();
        match reader {
            Some(mine) if mine == game.turn() => out.push_str(&format!(
                "Your legal moves ({}): {}\n",
                sans.len(),
                sans.join(", ")
            )),
            Some(_) => out.push_str(
                "It is the person's move: call game_wait to wait for it.\n",
            ),
            None => {}
        }
    }
    out
}

/// "%23" back to "#", as a query carries it.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((high * 16 + low) as u8);
            i += 3;
        } else {
            out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The words beside the picture, after the state's first line. The picture has no side: White
/// is always at the bottom.
fn picture_words(state: &State, line: &str) -> String {
    let last = state.game.last_move().map_or(String::new(), |p| {
        format!(" Last move: {} (tinted yellow).", p.san)
    });
    format!("{line}{last} White is at the bottom; files a to h and ranks 1 to 8 are written around the board.")
}

fn random_color() -> Color {
    let nanos = game_luck::fresh_seed();
    if nanos % 2 == 0 {
        Color::White
    } else {
        Color::Black
    }
}

impl LiveGame for ChessGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/chess.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let line = describe(&state).lines().next().unwrap_or_default().to_owned();
        (picture_words(&state, &line), crate::picture::png(&state, size))
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        // The side the model plays; the person moves first unless told otherwise.
        let model = match arg_str(options, "play_as").unwrap_or("second") {
            "white" | "first" => Color::White,
            "black" | "second" => Color::Black,
            "random" => random_color(),
            other => {
                return Err(format!(
                    "play_as is white, black, first, second or random, not '{other}'"
                ));
            }
        };
        let game = match arg_str(options, "setup") {
            Some(fen) => Game::from_fen(fen).map_err(|e| e.to_string())?,
            None => Game::new(),
        };
        let mut state = self.session.lock();
        state.new_game(Opponent::Model, model.other(), game);
        // The name on the screen: the one the model chose, else its model's name.
        let given = |key: &str| {
            arg_str(options, key)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| l.chars().take(60).collect::<String>())
        };
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok("New game of chess started.".to_owned())
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished() || state.model_color().is_none_or(|mine| state.game.turn() == mine)
        })
    }

    fn actions(&self) -> Vec<Action> {
        let state = self.session.lock();
        let Some(mine) = state.model_color() else {
            return Vec::new();
        };
        if state.finished() {
            return Vec::new();
        }
        let mut actions = vec![Action {
            name: "resign",
            about: "you give up; the person wins",
        }];
        match state.draw_offer {
            Some(by) if by == mine => {}
            Some(_) => {
                actions.push(Action {
                    name: "accept_draw",
                    about: "agree to the draw the person offered",
                });
                actions.push(Action {
                    name: "decline_draw",
                    about: "refuse it and play on",
                });
            }
            None => actions.push(Action {
                name: "offer_draw",
                about: "propose a draw; the person answers on the board",
            }),
        }
        actions
    }

    fn act(&self, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        let Some(mine) = state.model_color() else {
            return Err("You have no side in this game.".to_owned());
        };
        match action {
            "resign" => {
                if state.resign(mine) {
                    Ok("You resigned.".to_owned())
                } else {
                    Err("The game is already over.".to_owned())
                }
            }
            "offer_draw" => {
                state.offer_draw(mine).map_err(|why| format!("No offer made: {why}."))?;
                Ok(if state.game.is_over() {
                    "Draw agreed.".to_owned()
                } else {
                    "Draw offered. The person answers on the board; the game goes on meanwhile.".to_owned()
                })
            }
            "accept_draw" | "decline_draw" => {
                let accept = action == "accept_draw";
                state
                    .answer_draw(mine, accept)
                    .map_err(|why| format!("Nothing answered: {why}."))?;
                Ok(if accept {
                    "Draw agreed.".to_owned()
                } else {
                    "Draw declined. The game goes on.".to_owned()
                })
            }
            other => Err(format!("Chess has no action called '{other}'.")),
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
        let first = describe_from(&state, person_side(&state));
        let line = game_mcp::seat::reword(first.lines().next().unwrap_or_default());
        (picture_words(&state, &line), crate::picture::png(&state, size))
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
            // The 3D view or the flat one.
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
                        "model": state.model_color().is_some(),
                        "finished": state.finished(),
                        "status": state.status_word(),
                        "moves": state.game.history().len(),
                        "fen": state.game.fen(),
                    })
                    .to_string(),
                ))
            }
            // A move made as if by hand on the board.
            "/debug/board" => {
                let text = percent_decode(query.strip_prefix("move=").unwrap_or(""));
                let mut state = self.session.lock();
                let result = match chess_core::parse_move(state.game.position(), &text) {
                    Ok(mv) => state
                        .board_move(mv.from, mv.to, mv.promotion)
                        .map(|()| state.game.last_move().map(|p| p.san.clone()))
                        .map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                };
                Some(reply(match result {
                    Ok(san) => json!({"played": san}).to_string(),
                    Err(why) => json!({"refused": why}).to_string(),
                }))
            }
            _ => None,
        }
    }
}
