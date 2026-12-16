//! Go as a game the hub serves. Nothing is hidden: the state shows the whole board.

use std::path::PathBuf;
use std::time::Duration;

use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use go_core::{LETTERS, Move, Outcome, Point, Score, Stone, fmt_margin, star_points};
use serde_json::{Value, json};

use crate::session::{Opponent, Session, State};

/// Go as the hub serves it, over the shared session.
pub struct GoGame {
    pub session: Session,
}

impl GoGame {
    pub fn new(session: Session) -> GoGame {
        GoGame { session }
    }
}

/// How Go is listed.
pub const INFO: GameInfo = GameInfo {
    id: "go",
    title: "Go",
    about: "Surround more of the board than they do, stone by stone.",
    ready: true,
};

/// "1 stone", "3 stones".
fn stones(k: usize) -> String {
    if k == 1 { "1 stone".to_owned() } else { format!("{k} stones") }
}

/// "1 black stone", "3 white stones".
fn coloured(k: usize, colour: Stone) -> String {
    format!("{k} {} stone{}", colour.name(), if k == 1 { "" } else { "s" })
}

/// Points as a list: "D4 D5 E5", or the first few and how many more.
fn listed(points: &[Point]) -> String {
    let mut names: Vec<String> = points.iter().take(8).map(ToString::to_string).collect();
    if points.len() > 8 {
        names.push(format!("and {} more", points.len() - 8));
    }
    names.join(" ")
}

/// "Black 41, White 40 + 7.5: White wins by 6.5 (W+6.5)".
fn score_words(score: &Score) -> String {
    format!(
        "Black {}, White {} + {} komi = {}: {} wins by {} ({})",
        score.area(Stone::Black),
        score.area(Stone::White),
        score.komi,
        score.total(Stone::White),
        score.winner().title(),
        fmt_margin(score.margin()),
        score.result()
    )
}

/// What the last move, by `me`, did, to follow "Played " (the hub adds the period).
pub fn played_words(state: &State, me: Stone) -> String {
    let Some(played) = state.game.moves().last() else {
        return String::new();
    };
    let mut out = played.mv.to_string();
    if !played.captured.is_empty() {
        out.push_str(&format!(", taking {} ({})", stones(played.captured.len()), listed(&played.captured)));
    }
    if state.game.counting().is_some() {
        out.push_str(": both passed in a row, so play stops for the count. The program has proposed which stones are dead; read the state, then send accept to agree, dead D4 or alive D4 to change the marking, or resume to play on");
    } else if state.game.turn() == Some(me) {
        out.push_str("; it is your move again");
    } else {
        out.push_str("; the person moves next: call game_wait");
    }
    out
}

/// What marking the chain on `p` did.
pub fn marked_words(state: &State, p: Point, chain: &[Point], dead: bool) -> String {
    let colour = state.game.stone(p).map_or("", |s| s.name());
    format!(
        "{} {p}: the {colour} chain on {p} ({}: {}) is marked {}. With this marking: {}; send accept when you agree",
        if dead { "dead" } else { "alive" },
        stones(chain.len()),
        listed(chain),
        if dead { "dead" } else { "alive" },
        score_words(&state.game.score())
    )
}

/// What accepting the count did, for `me`.
pub fn accepted_words(state: &State, me: Stone) -> String {
    match state.game.outcome() {
        Some(Outcome::Counted { winner, by }) => format!(
            "accept: both sides accepted the count. Game over: {} by {} points ({})",
            if winner == me { "you won" } else { "the person won" },
            fmt_margin(by),
            state.game.result()
        ),
        _ => "accept: you accept this marking. The person has not accepted it yet: call game_wait".to_owned(),
    }
}

/// What resuming play did, for `me`.
pub fn resumed_words(state: &State, me: Stone) -> String {
    if state.game.turn() == Some(me) {
        "resume: play goes on and the count is set aside; it is your move, as you did not pass last".to_owned()
    } else {
        "resume: play goes on and the count is set aside; the person moves next, as they did not pass last: call game_wait".to_owned()
    }
}

/// The column letters over the board, each over its points.
fn letters(n: u8) -> String {
    let mut out = "   ".to_owned();
    for c in 0..usize::from(n) {
        out.push(' ');
        out.push(LETTERS[c] as char);
    }
    out.push('\n');
    out
}

/// The board as text, row `n` at the top: `cell` gives each point's character, the last
/// stone placed is bracketed.
fn grid(n: u8, last: Option<Point>, cell: impl Fn(Point) -> char) -> String {
    let mut out = letters(n);
    for row in (0..n).rev() {
        out.push_str(&format!("{:>3}", row + 1));
        for col in 0..n {
            let open = last == Some(Point { col, row });
            let closes = col > 0 && last == Some(Point { col: col - 1, row });
            out.push(if open { '[' } else if closes { ']' } else { ' ' });
            out.push(cell(Point { col, row }));
        }
        out.push(if last == Some(Point { col: n - 1, row }) { ']' } else { ' ' });
        out.push_str(&format!(" {}\n", row + 1));
    }
    out.push_str(&letters(n));
    out
}

/// The board in play: `X`, `O`, `.`, `+` on the empty star points.
fn board_text(state: &State) -> String {
    let game = &state.game;
    let n = game.n();
    let stars = star_points(n);
    grid(n, game.last(), |p| match game.stone(p) {
        Some(s) => s.letter(),
        None if stars.contains(&p) => '+',
        None => '.',
    })
}

/// The board with the count's marking: `x` `o` dead stones, `b` `w` each side's empty points.
fn count_text(state: &State) -> String {
    let game = &state.game;
    let score = game.score();
    let dead = game.count().map(|c| c.dead.clone()).unwrap_or_default();
    grid(game.n(), None, |p| match game.stone(p) {
        Some(s) if dead.contains(&p) => s.letter().to_ascii_lowercase(),
        Some(s) => s.letter(),
        None => match score.owner(p) {
            Some(Stone::Black) => 'b',
            Some(Stone::White) => 'w',
            None => '.',
        },
    })
}

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    describe_from(state, state.model_colour())
}

/// The state as the model playing for the person reads it: the same words from the person's
/// side, the other side called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    let side = (state.opponent == Opponent::Model).then_some(state.person);
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, side)))
}

/// The state from `side`'s seat; `None` watches a game between two people.
fn describe_from(state: &State, side: Option<Stone>) -> String {
    let game = &state.game;
    let n = game.n();
    let last = LETTERS[usize::from(n) - 1] as char;
    let watching = side.is_none();
    let me = side.unwrap_or(Stone::White);
    let them = me.other();
    let mut out = format!("Go on a {n} by {n} board under Chinese rules: area scoring, komi {}, positional superko, no suicide.\n", game.komi());
    if game.handicap() > 0 {
        out.push_str(&format!("Black began with {} handicap stones on the star points, so White moved first and the komi is {}.\n", game.handicap(), game.komi()));
    }
    let who = |c: Stone| if watching { c.title().to_owned() } else if c == me { "you".to_owned() } else { "the person".to_owned() };
    match game.outcome() {
        Some(Outcome::Counted { winner, by }) => {
            let verb = if watching { format!("{} won", winner.title()) } else if winner == me { "you won".to_owned() } else { "the person won".to_owned() };
            out.push_str(&format!("Game over, counted and agreed: {verb} by {} points ({}).\n", fmt_margin(by), game.result()));
        }
        Some(Outcome::Resigned(c)) => {
            let line = if watching {
                format!("Game over: {} resigned ({}).", c.title(), game.result())
            } else if c == me {
                format!("Game over: you resigned ({}).", game.result())
            } else {
                format!("Game over: the person resigned. You won ({}).", game.result())
            };
            out.push_str(&line);
            out.push('\n');
        }
        None if state.stopped => out.push_str("Game stopped with no result. game_open starts another.\n"),
        None => {}
    }
    if watching {
        out.push_str("This game is between two people at the board; you have no side in it.\n");
    } else {
        out.push_str(&format!(
            "You are {} ({}); the person is {} ({}). {} moved first.\n",
            me.title(),
            me.letter(),
            them.title(),
            them.letter(),
            if game.first() == me { "You" } else { "The person" }
        ));
    }
    let counting = game.counting().is_some();
    let counted = matches!(game.outcome(), Some(Outcome::Counted { .. }));
    if counting || counted {
        if counting {
            out.push_str("Play has stopped: both passed in a row. Now the count: the stones marked dead come off, and their points count for the side around them. Both sides must accept the same marking; the program proposed this one from many quick playouts, never marking dead a chain that lives unconditionally.\n");
        }
        out.push_str("The board with the marking (X O living stones, x o stones marked dead, b w empty points in Black's or White's area, . points neither side has: dame or seki):\n");
        out.push_str(&count_text(state));
        let dead = game.count().map(|c| c.dead.clone()).unwrap_or_default();
        let of = |colour: Stone| dead.iter().copied().filter(|p| game.stone(*p) == Some(colour)).collect::<Vec<Point>>();
        let (xs, os) = (of(Stone::Black), of(Stone::White));
        let mut parts = Vec::new();
        if !xs.is_empty() {
            parts.push(format!("x at {} ({})", listed(&xs), coloured(xs.len(), Stone::Black)));
        }
        if !os.is_empty() {
            parts.push(format!("o at {} ({})", listed(&os), coloured(os.len(), Stone::White)));
        }
        if parts.is_empty() {
            out.push_str("Nothing is marked dead.\n");
        } else {
            out.push_str(&format!("Marked dead: {}.\n", parts.join("; ")));
        }
        out.push_str(&format!("With this marking: {}.\n", score_words(&game.score())));
        if let Some(count) = game.counting() {
            let (mine, theirs) = (count.accepted[me.index()], count.accepted[them.index()]);
            if !watching {
                out.push_str(match (mine, theirs) {
                    (false, false) => "Neither side has accepted this marking yet.\n",
                    (false, true) => "The person has accepted this marking; you have not yet.\n",
                    (true, false) => "You have accepted this marking; the person has not yet: call game_wait.\n",
                    (true, true) => "",
                });
                out.push_str(&format!(
                    "What you may send with game_move: accept, to agree; dead D4 or alive D4, to mark the whole chain on that point the other way (any change asks both sides to accept again); or resume, to play on instead, and then {} first, not having passed last.\n",
                    if game.to_move() == me { "you move" } else { "the person moves" }
                ));
            }
        }
        return out;
    }
    out.push_str(&format!(
        "The board (X Black, O White, . empty, + an empty star point; the last stone placed in brackets; columns A to {last} without I, rows 1 at the bottom to {n} at the top):\n"
    ));
    out.push_str(&board_text(state));
    out.push_str(&format!(
        "Captures: {} taken {}, {} {}.\n",
        if watching { "Black has".to_owned() } else { "you have".to_owned() },
        stones(game.captures(me) as usize),
        if watching { "White" } else { "the person" },
        game.captures(them)
    ));
    if !watching {
        let last_of = |c: Stone| game.moves().iter().rev().find(|m| m.colour == c).map(|m| m.mv.to_string());
        if let Some(m) = last_of(them) {
            out.push_str(&format!("The person's last move: {m}.\n"));
        }
        if let Some(m) = last_of(me) {
            out.push_str(&format!("Your last move: {m}.\n"));
        }
    }
    if let Some(at) = game.ko() {
        let line = match game.turn() {
            Some(c) if !watching && c == me => format!("Ko: you may not take back at {at} at once, as it would repeat the position: play elsewhere first.\n"),
            Some(c) => format!("Ko: {} may not take back at {at} at once.\n", who(c)),
            None => String::new(),
        };
        out.push_str(&line);
    }
    let atari = game.atari();
    if !atari.is_empty() {
        let words: Vec<String> = atari
            .iter()
            .map(|chain| {
                let whose = if watching {
                    chain.colour.name().to_owned()
                } else if chain.colour == me {
                    "yours".to_owned()
                } else {
                    "the person's".to_owned()
                };
                format!("{whose} at {} ({}, last liberty {})", chain.stones[0], stones(chain.stones.len()), chain.liberties[0])
            })
            .collect();
        out.push_str(&format!("In atari (one liberty left): {}.\n", words.join("; ")));
    }
    out.push_str(&format!("Moves played: {}{}.\n", game.moves().len(), if game.passes() > 0 { ", the last one a pass" } else { "" }));
    if game.outcome().is_none() && !state.stopped && !watching {
        if game.turn() == Some(me) {
            let legal = game.legal_points(me).len();
            out.push_str(&format!(
                "It is your move: {legal} points are legal for you. Name an empty point by its column letter (A to {last}, there is no I) and row number (1 at the bottom to {n} at the top), like D4; or pass. Two passes in a row stop play for the count.\n"
            ));
        } else {
            out.push_str("It is the person's move: call game_wait.\n");
        }
    }
    out
}

/// "19", "13 h3", "9 handicap 2", "h4" (19 with four stones).
fn read_setup(text: &str) -> Result<(u8, u8), String> {
    let t = text.trim().to_lowercase();
    let bad = || format!("setup is the board's size, 9, 13 or 19, and a handicap of 2 to 9 stones if wanted (like \"19\" or \"13 h3\"), not '{}'", text.trim());
    let words: Vec<&str> = t.split_whitespace().collect();
    let (mut n, mut h) = (None, 0u8);
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        if let Ok(k) = w.parse::<u8>() {
            if n.is_some() {
                return Err(bad());
            }
            n = Some(k);
        } else if w == "handicap" || w == "h" {
            h = words.get(i + 1).and_then(|k| k.parse().ok()).ok_or_else(bad)?;
            i += 1;
        } else if let Some(k) = w.strip_prefix('h').and_then(|k| k.parse::<u8>().ok()) {
            h = k;
        } else {
            return Err(bad());
        }
        i += 1;
    }
    let n = n.unwrap_or(19);
    if ![9, 13, 19].contains(&n) {
        return Err(format!("a board is 9, 13 or 19 lines a side, not {n}"));
    }
    if h == 1 || h > 9 {
        return Err(format!("a handicap is 2 to 9 stones (or none), not {h}"));
    }
    Ok((n, h))
}

impl LiveGame for GoGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/go.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let mut words = if state.model_colour().is_some() {
            format!(
                "The Go board: column letters along the top (A to T without I), row numbers down the left (1 at the bottom). Your stones are {}, the person's {}; a small red ring marks the last stone placed.",
                state.person.other().name(),
                state.person.name()
            )
        } else {
            "The Go board between two people: column letters along the top (A to T without I), row numbers down the left (1 at the bottom); a small red ring marks the last stone placed.".to_owned()
        };
        if state.game.count().is_some() {
            words.push_str(" The count: faded stones are marked dead, and a small square on each point shows whose area it is.");
        }
        (words, crate::picture::png(&state, size))
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let model = match arg_str(options, "play_as").unwrap_or("white") {
            "black" | "first" => Stone::Black,
            "white" | "second" => Stone::White,
            "random" => {
                if game_luck::coin() {
                    Stone::Black
                } else {
                    Stone::White
                }
            }
            other => return Err(format!("play_as is black, white, first, second or random, not '{other}'")),
        };
        let (n, h) = match arg_str(options, "setup").map(str::trim) {
            None | Some("") => (19, 0),
            Some(t) => read_setup(t)?,
        };
        let mut state = self.session.lock();
        state.new_game(Opponent::Model, model.other(), n, h);
        let given = |key: &str| arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect::<String>());
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        let handicap = if h > 0 { format!(", Black with {h} handicap stones") } else { String::new() };
        Ok(format!(
            "New game of Go started: {n} by {n}, Chinese rules, komi {}{handicap}. You are {} ({}); the person is {} ({}). {}",
            state.game.komi(),
            model.title(),
            model.letter(),
            model.other().title(),
            model.other().letter(),
            if state.game.to_move() == model { "You move first." } else { "The person moves first." }
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            let Some(mine) = state.model_colour() else {
                return true;
            };
            state.finished() || state.game.turn() == Some(mine) || state.game.counting().is_some_and(|c| !c.accepted[mine.index()])
        })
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
            other => Err(format!("Go has no action called '{other}'.")),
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
            format!(
                "The Go board: column letters along the top (A to T without I), row numbers down the left (1 at the bottom). Your stones (the person's side, which you play) are {}, your opponent's {}; a small red ring marks the last stone placed.",
                state.person.name(),
                state.person.other().name()
            ),
            crate::picture::png(&state, size),
        )
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished() || state.game.turn() == Some(state.person) || state.game.counting().is_some_and(|c| !c.accepted[state.person.index()])
        })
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
        let point = |state: &State| query.strip_prefix("point=").and_then(|t| Point::parse(t, state.game.n()).ok());
        match path {
            "/debug/view" => {
                let mut state = self.session.lock();
                state.want_three_d = Some(query.contains("three_d=1"));
                state.version += 1;
                Some(reply(json!({"three_d": state.want_three_d}).to_string()))
            }
            "/debug/state" => {
                let state = self.session.lock();
                Some(reply(json!({"finished": state.finished(), "moves": state.game.moves().len(), "counting": state.game.counting().is_some()}).to_string()))
            }
            // A move as if by hand: "move=D4" or "move=pass".
            "/debug/play" => {
                let mut state = self.session.lock();
                let n = state.game.n();
                let m = query.strip_prefix("move=").and_then(|t| Move::parse(t, n).ok());
                let done = m.is_some_and(|m| state.board_play(m));
                Some(reply(json!({"played": done}).to_string()))
            }
            // A chain clicked during the count: "point=D4".
            "/debug/mark" => {
                let mut state = self.session.lock();
                let done = point(&state).is_some_and(|p| state.board_mark(p));
                Some(reply(json!({"marked": done}).to_string()))
            }
            "/debug/accept" => {
                let done = self.session.lock().board_accept();
                Some(reply(json!({"accepted": done}).to_string()))
            }
            "/debug/resume" => {
                let done = self.session.lock().board_resume();
                Some(reply(json!({"resumed": done}).to_string()))
            }
            _ => None,
        }
    }
}
