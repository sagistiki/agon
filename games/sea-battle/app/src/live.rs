//! Sea battle as a game the hub serves. Each seat reads its own fleet and only the shots on
//! the other's: the model never sees the person's ships, nor a model playing for the person
//! the model's.

use std::path::PathBuf;
use std::time::Duration;

use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use sea_battle_core::{Fleet, Outcome, ShotResult, Side, Square, Waters};
use serde_json::{Value, json};

use crate::session::{Session, State};

pub struct SeaBattleGame {
    pub session: Session,
}

impl SeaBattleGame {
    pub fn new(session: Session) -> SeaBattleGame {
        SeaBattleGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "sea_battle",
    title: "Sea battle",
    about: "Hidden fleets: find theirs before they find yours.",
    ready: true,
};

pub fn fleet_words(fleet: Fleet) -> &'static str {
    match fleet {
        Fleet::Classic => {
            "the classic fleet: carrier 5 squares, battleship 4, cruiser 3, submarine 3, destroyer 2. \
             Ships lie straight, across or down; they may touch but not overlap. One shot a turn, hit or miss"
        }
        Fleet::Ten => {
            "ten ships: one of 4 squares, two of 3, three of 2, four of 1. Ships lie straight, across \
             or down, and do not touch, not even at a corner. A hit earns another shot"
        }
    }
}

/// What a shot did, in words for the model.
pub fn result_words(state: &State, side: Side, at: Square, result: ShotResult) -> String {
    let target = state.game.waters(side.other());
    let again = result.is_hit() && state.game.fleet().hit_shoots_again() && !state.game.is_over();
    let mut out = match result {
        ShotResult::Miss => format!("{at}: a miss"),
        ShotResult::Hit => format!("{at}: a hit"),
        ShotResult::Sunk(i) => {
            let ship = target.ships[i];
            format!("{at}: a hit, and it sank the {} ({} squares)", ship.kind.name(), ship.kind.len())
        }
    };
    if again {
        out.push_str("; it earns another shot");
    }
    out
}

pub fn outcome_words(state: &State, outcome: Outcome) -> String {
    let model_won = outcome.winner == state.model_side();
    match (outcome.resigned, model_won) {
        (true, true) => "the person resigned; the model wins".to_owned(),
        (true, false) => "the model resigned; the person wins".to_owned(),
        (false, true) => "the model sank the person's whole fleet".to_owned(),
        (false, false) => "the person sank the model's whole fleet".to_owned(),
    }
}

/// How the game ended, from `me`'s seat ("the person" being the other side). The model's own
/// seat keeps the words of [`outcome_words`].
pub fn outcome_from(state: &State, outcome: Outcome, me: Side) -> String {
    if me == state.model_side() {
        return outcome_words(state, outcome);
    }
    match (outcome.resigned, outcome.winner == me) {
        (true, true) => "the person resigned; you win".to_owned(),
        (true, false) => "you resigned; the person wins".to_owned(),
        (false, true) => "you sank the person's whole fleet".to_owned(),
        (false, false) => "the person sank your whole fleet".to_owned(),
    }
}

/// A ship's squares as written: `a1-a5`, or one square.
pub fn span(ship: &sea_battle_core::Ship) -> String {
    let squares = ship.squares();
    if squares.len() == 1 {
        squares[0].to_string()
    } else {
        format!("{}-{}", squares[0], squares[squares.len() - 1])
    }
}

/// A fleet written out in full, as an example of how to lay one out.
pub fn fleet_example(fleet: Fleet) -> &'static str {
    match fleet {
        Fleet::Classic => "fleet a1-a5, c3-f3, h2-h4, e8-g8, j9-j10",
        Fleet::Ten => "fleet a1-d1, a3-c3, f3-h3, a5-b5, d5-e5, g5-h5, a7, c7, e7, g7",
    }
}

/// How the model lays out its fleet, in a sentence.
pub fn fleet_how(fleet: Fleet) -> String {
    format!(
        "send game_move `fleet` and one span per ship, its two end squares, like `{}`; or `fleet random` to have it laid out for you",
        fleet_example(fleet)
    )
}

/// The ships of some waters afloat and sunk, in words.
fn ships_words(waters: &Waters, show_afloat_squares: bool) -> String {
    let (mut afloat, mut sunk) = (Vec::new(), Vec::new());
    for (i, ship) in waters.ships.iter().enumerate() {
        let squares = ship.squares();
        let span = if squares.len() == 1 {
            squares[0].to_string()
        } else {
            format!("{}-{}", squares[0], squares[squares.len() - 1])
        };
        if waters.is_sunk(i) {
            sunk.push(format!("{} at {span}", ship.kind.name()));
        } else if show_afloat_squares {
            afloat.push(format!("{} at {span}", ship.kind.name()));
        } else {
            afloat.push(format!("{} ({})", ship.kind.name(), ship.kind.len()));
        }
    }
    let list = |v: &Vec<String>| if v.is_empty() { "none".to_owned() } else { v.join(", ") };
    format!("afloat: {}; sunk: {}", list(&afloat), list(&sunk))
}

/// The state as the model reads it. The person's fleet is never shown, only the shots on it.
pub fn describe(state: &State) -> String {
    describe_from(state, state.model_side())
}

/// The state as the model playing for the person reads it: the same words from the person's
/// side, the other side called "your opponent". The model's fleet is never shown.
pub fn describe_for_you(state: &State) -> String {
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, state.person)))
}

/// The state from `me`'s seat, "the person" being the other side: its own fleet, and only the
/// shots on the other's.
fn describe_from(state: &State, me: Side) -> String {
    let game = &state.game;
    let them = me.other();
    let (ready, theirs_ready) = (game.is_ready(me), game.is_ready(them));
    let mut out = String::new();
    match game.outcome() {
        Some(outcome) => {
            out.push_str(&format!("Game over: {}.\n", outcome_from(state, outcome, me)));
            out.push_str(if outcome.winner == me { "You won.\n" } else { "The person won.\n" });
        }
        None if state.stopped => {
            out.push_str("Game stopped in the middle with no result. game_open starts another.\n");
        }
        None if !ready => out.push_str(if !theirs_ready {
            "Lay out your fleet now; the person is laying out theirs at the same time.\n"
        } else {
            "Lay out your fleet now; the person's fleet is ready.\n"
        }),
        None if !theirs_ready => out.push_str(
            "Your fleet is laid out. The person is laying out theirs. Call game_wait: it returns when the shooting begins.\n",
        ),
        None if game.turn() == me => out.push_str("Game in progress. It is your shot.\n"),
        None => out.push_str("Game in progress. It is the person's shot: call game_wait.\n"),
    }
    out.push_str(&format!(
        "You play against the person. {} first.\n",
        if game.first() == me { "You shoot" } else { "The person shoots" }
    ));
    out.push_str(&format!("Fleet: {}.\n", fleet_words(game.fleet())));
    out.push_str("Columns a to j, rows 1 to 10; a square is written like e5.\n");
    let theirs = game.waters(them);
    let mine = game.waters(me);
    out.push_str(
        "\nTheir waters, where you shoot (. not shot yet, o a miss, X a hit, # a square of a sunk ship):\n",
    );
    out.push_str(&theirs.ascii(false));
    out.push_str(&format!("Their ships {}.\n", ships_words(theirs, false)));
    out.push_str("\nYour waters (S your ship, o their miss, X their hit, # your sunk ship):\n");
    out.push_str(&mine.ascii(true));
    out.push_str(&format!("Your ships {}.\n", ships_words(mine, true)));
    let last = |side: Side| game.shots().iter().rev().find(|s| s.side == side);
    if let Some(shot) = last(me) {
        out.push_str(&format!("Your last shot: {}.\n", result_words(state, me, shot.at, shot.result)));
    }
    if let Some(shot) = last(them) {
        out.push_str(&format!(
            "The person's last shot: {}.\n",
            result_words(state, them, shot.at, shot.result)
        ));
    }
    let count = |side: Side| {
        let all: Vec<_> = game.shots().iter().filter(|s| s.side == side).collect();
        (all.len(), all.iter().filter(|s| s.result.is_hit()).count())
    };
    let (mine_n, mine_h) = count(me);
    let (theirs_n, theirs_h) = count(them);
    out.push_str(&format!(
        "Shots so far: you {mine_n} ({mine_h} hits), the person {theirs_n} ({theirs_h} hits).\n"
    ));
    if !state.finished() && !ready {
        out.push_str(&format!(
            "To lay out your fleet, {}. Your waters above show the layout you have now; if you shoot first, your first shot keeps it.\n",
            fleet_how(game.fleet())
        ));
    } else if !state.finished() && theirs_ready && game.turn() == me {
        out.push_str("Send one square of their waters you have not shot yet, written like e5.\n");
    }
    out
}

fn random_side() -> Side {
    let nanos = game_luck::fresh_seed();
    if nanos % 2 == 0 { Side::One } else { Side::Two }
}

fn new_seed() -> u64 {
    game_luck::fresh_seed()
        ^ 0x2D35_8DCC_AA6C_78A5
}

impl LiveGame for SeaBattleGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/sea_battle.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let me = state.model_side();
        let line = describe(&state).lines().next().unwrap_or_default().to_owned();
        (
            format!(
                "{line} Left: their waters, where you shoot (white peg a miss, red peg a hit, a sunk \
                 ship outlined). Right: your fleet with their shots on it. Columns a to j, rows 1 to 10."
            ),
            crate::picture::png(state.game.waters(me.other()), state.game.waters(me), size),
        )
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let fleet = match arg_str(options, "setup") {
            Some(text) => Fleet::parse(text)
                .ok_or_else(|| format!("setup is the fleet, \"classic\" or \"ten\", not '{text}'"))?,
            None => Fleet::Classic,
        };
        let model_first = match arg_str(options, "play_as").unwrap_or("second") {
            "first" => true,
            "second" => false,
            "random" => random_side() == Side::One,
            other => return Err(format!("play_as is first, second or random, not '{other}'")),
        };
        let mut state = self.session.lock();
        // The model is always the second side in the game's own terms; who shoots first is set apart.
        let person = Side::One;
        let first = if model_first { person.other() } else { person };
        state.new_game(person, fleet, first, new_seed());
        let given = |key: &str| {
            arg_str(options, key)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| l.chars().take(60).collect::<String>())
        };
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok(format!(
            "New game of sea battle started with {}. Lay out your fleet while the person lays out theirs. {} first.",
            if fleet == Fleet::Classic { "the classic fleet" } else { "ten ships" },
            if model_first { "You shoot" } else { "The person shoots" }
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_shoots(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished()
                || !state.model_ready()
                || (!state.placing() && state.game.turn() == state.model_side())
        })
    }

    fn actions(&self) -> Vec<Action> {
        let state = self.session.lock();
        if state.finished() {
            return Vec::new();
        }
        vec![Action {
            name: "resign",
            about: "you give up; the person wins",
        }]
    }

    fn act(&self, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        let me = state.model_side();
        match action {
            "resign" if state.resign(me) => Ok("You resigned.".to_owned()),
            "resign" => Err("The game is already over.".to_owned()),
            other => Err(format!("Sea battle has no action called '{other}'.")),
        }
    }

    fn record(&self) -> Value {
        self.session.lock().record()
    }

    /// The record shows both fleets: closed while the game is played.
    fn record_while_playing(&self) -> bool {
        false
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
        let me = state.person;
        let line = describe_for_you(&state).lines().nth(1).unwrap_or_default().to_owned();
        (
            format!(
                "{line} Left: your opponent's waters, where you shoot (white peg a miss, red peg a hit, a sunk \
                 ship outlined). Right: your fleet (the person's, which you play) with their shots on it. Columns a to j, rows 1 to 10."
            ),
            crate::picture::png(state.game.waters(me.other()), state.game.waters(me), size),
        )
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished() || state.placing() || (state.model_ready() && state.game.turn() == state.person)
        })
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
                        "placing": state.placing(),
                        "person_turn": state.person_may_shoot(),
                        "finished": state.finished(),
                        "shots": state.game.shots().len(),
                        "open": state.game.open_squares(state.person).iter().map(ToString::to_string).collect::<Vec<_>>(),
                    })
                    .to_string(),
                ))
            }
            // A shot made as if by hand: "at=e5".
            "/debug/shoot" => {
                let at = query.strip_prefix("at=").and_then(Square::parse);
                let mut state = self.session.lock();
                let done = at.is_some_and(|at| state.person_shoots(at));
                Some(reply(json!({"shot": done}).to_string()))
            }
            "/debug/ready" => {
                let done = self.session.lock().ready();
                Some(reply(json!({"ready": done}).to_string()))
            }
            "/debug/shuffle" => {
                let done = self.session.lock().shuffle();
                Some(reply(json!({"shuffled": done}).to_string()))
            }
            _ => None,
        }
    }
}
