//! Durak as a game the hub serves, to one model or to several, each at its own seat. A model
//! sees what a player at that seat sees now: its hand, the trump, how many cards are in the
//! talon, the discard pile and every other hand, the cards on the table, and what happened since
//! its last move. Nothing older: the cards gone to the discard pile, and the ones picked up, are
//! for it to remember. A model playing for the person sees the same from the person's seat.

use std::path::PathBuf;
use std::time::Duration;

use durak_core::{Card, Move, TableHappening, TableOutcome, Variant};
use game_mcp::hub::{Action as HubAction, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use serde_json::{Value, json};

use crate::session::{PERSON, Session, State, cards_text, count_word, gone};

pub struct DurakGame {
    pub session: Session,
}

impl DurakGame {
    pub fn new(session: Session) -> DurakGame {
        DurakGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "durak",
    title: "Durak",
    about: "Beat, throw in or take; the last one holding cards loses.",
    ready: true,
};

/// Who `seat` is to `me`: "you", "the person" or a model's name. At two players the other is
/// always "the person", as the words for the seat for the person turn it into "your opponent".
fn who(state: &State, me: usize, seat: usize) -> String {
    if seat == me {
        "you".to_owned()
    } else if state.players() == 2 {
        "the person".to_owned()
    } else {
        state.seat_name(seat)
    }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// A move as it was made by `seat`, in words. The hub writes "Played {this}.": it ends bare.
pub fn move_words(state: &State, seat: usize, mv: &Move) -> String {
    let two = state.players() == 2;
    match mv {
        Move::Attack(c) => format!("Laid {c}"),
        Move::Beat { attack, with } => format!("Beat {attack} with {with}"),
        Move::Take if two => "You take: the person may throw in more before you pick up".to_owned(),
        Move::Take => "You take: the others may throw in more before you pick up".to_owned(),
        Move::Transfer(c) if two => format!("Passed the attack back with {c}: the person defends now"),
        Move::Transfer(c) => format!("Laid {c} beside the attack: it passes to {}, who defends now", who(state, seat, state.game.defender)),
        Move::Done => "Done".to_owned(),
    }
}

/// What a happening looks like from `me`'s seat, for its list of what happened since its last
/// move.
pub fn happening_words(h: &TableHappening, me: usize, state: &State) -> Option<String> {
    let who = |s: usize| who(state, me, s);
    let two = state.players() == 2;
    Some(match h {
        TableHappening::Dealt { trump, first } if two => format!("Dealt: six each; the trump card {trump} was turned; {} attack first (the lowest trump).", who(*first)),
        TableHappening::Dealt { trump, first } => {
            let leads = if *first == me { "you lead".to_owned() } else { format!("{} leads", who(*first)) };
            format!("Dealt: six each; the trump card {trump} was turned; {leads} the first attack (the lowest trump).")
        }
        TableHappening::Attacked { seat, card } => format!("{} laid {card}.", cap(&who(*seat))),
        TableHappening::Beaten { seat, attack, with } => format!("{} beat {attack} with {with}.", cap(&who(*seat))),
        TableHappening::Transferred { seat, card, .. } if two => format!("{} passed the attack back with {card}.", cap(&who(*seat))),
        TableHappening::Transferred { seat, card, to } => format!("{} laid {card} beside the attack: it passed to {}.", cap(&who(*seat)), who(*to)),
        TableHappening::Taking { seat } => format!("{} said they take.", cap(&who(*seat))),
        TableHappening::Took { seat, cards } => format!("{} picked up the table: {}.", cap(&who(*seat)), cards_text(cards)),
        TableHappening::Discarded { cards } => format!("Every card was beaten: {} cards went to the discard pile.", cards.len()),
        TableHappening::Drew { seat, cards } if *seat == me => format!("You drew {}.", cards_text(cards)),
        TableHappening::Drew { seat, cards } => format!("{} drew {}.", cap(&who(*seat)), plural(cards.len(), "card")),
        TableHappening::Out { seat } if *seat == me => "You are out of cards with the talon empty: safe.".to_owned(),
        TableHappening::Out { seat } => format!("{} is out of cards with the talon empty: safe.", cap(&who(*seat))),
        TableHappening::Over(_) => return None,
    })
}

fn listed(cards: &[Card]) -> String {
    match cards {
        [] => String::new(),
        [one] => one.to_string(),
        _ => {
            let (last, rest) = cards.split_last().expect("two or more");
            format!("{} or {last}", cards_text(rest).replace(' ', ", "))
        }
    }
}

/// What `me`, the seat to move, may do, in words.
pub fn choices(state: &State, me: usize) -> String {
    let g = &state.game;
    let Some(seat) = g.to_move() else { return String::new() };
    if seat != me {
        return String::new();
    }
    let two = g.players() == 2;
    if seat != g.defender || g.table.is_empty() {
        let attacks = g.attacks();
        if g.table.is_empty() {
            if two {
                return format!("You attack: lead any card from your hand ({}).", cards_text(&attacks));
            }
            return format!("You lead the attack on {}: lay any card from your hand ({}).", who(state, me, g.defender), cards_text(&attacks));
        }
        let lead = match (g.taking, two) {
            (true, true) => "The defender takes. You may throw in".to_owned(),
            (true, false) => format!("{} takes. You may throw in", cap(&who(state, me, g.defender))),
            (false, _) => "Every card is beaten. You may throw in".to_owned(),
        };
        if attacks.is_empty() {
            return "Nothing more may be thrown in: say done.".to_owned();
        }
        return format!("{lead} {}, or say done.", listed(&attacks));
    }
    let mut parts = Vec::new();
    for (attack, beaten) in &g.table {
        if beaten.is_none() {
            let with = g.beaters(*attack);
            if with.is_empty() {
                parts.push(format!("nothing of yours beats {attack}"));
            } else {
                parts.push(format!("beat {attack} with {}", listed(&with)));
            }
        }
    }
    let transfers = g.transfers();
    if !transfers.is_empty() {
        if two {
            parts.push(format!("pass the attack back with {}", listed(&transfers)));
        } else {
            parts.push(format!("pass the attack to {} by laying {} beside it", who(state, me, g.passes_to()), listed(&transfers)));
        }
    }
    parts.push("take".to_owned());
    format!("You defend: {}.", parts.join("; "))
}

/// The state as the first model reads it.
pub fn describe(state: &State) -> String {
    describe_at(state, 0)
}

/// The state as the model at model seat `model` (table seat `model + 1`) reads it.
pub fn describe_at(state: &State, model: usize) -> String {
    if model >= state.models.len() {
        return format!("{}.\n", cap(&gone(state.players())));
    }
    describe_from(state, model + 1)
}

/// The state as the model playing for the person reads it: the same words from the person's
/// seat, the other side called "your opponent" at two players.
pub fn describe_for_you(state: &State) -> String {
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, PERSON)))
}

/// Where a seat sits, from the person: "on the person's left", "across from the person".
fn place(players: usize, seat: usize) -> &'static str {
    match crate::session::seat_key(players, seat) {
        "left" => "on the person's left",
        "across" => "across from the person",
        _ => "on the person's right",
    }
}

/// The table from `me`'s seat: its own hand, only how many cards each other seat holds, and
/// what `me` has seen since its last move.
fn describe_from(state: &State, me: usize) -> String {
    let g = &state.game;
    let n = g.players();
    let two = n == 2;
    let who = |s: usize| who(state, me, s);
    let mut out = String::new();
    if let Some(outcome) = &g.outcome {
        out.push_str(&match outcome {
            TableOutcome::Fool(s) if *s == me => "The game is over: you were left holding cards. You are the fool.\n".to_owned(),
            TableOutcome::Fool(_) if two => "The game is over: the person was left holding cards. You won.\n".to_owned(),
            TableOutcome::Fool(s) => format!("The game is over: {} was left holding cards, the fool. You are safe.\n", who(*s)),
            TableOutcome::Draw if two => "The game is over: you both ran out of cards together. A draw.\n".to_owned(),
            TableOutcome::Draw => "The game is over: the last ones ran out of cards together. No one is the fool.\n".to_owned(),
            TableOutcome::Resigned(s) if *s == me => "The game is over: you resigned.\n".to_owned(),
            TableOutcome::Resigned(_) if two => "The game is over: the person resigned. You won.\n".to_owned(),
            TableOutcome::Resigned(s) => format!("The game is over: {} resigned and is the fool. You are safe.\n", who(*s)),
        });
    } else if state.stopped {
        out.push_str("The game was stopped. game_open starts another.\n");
    }
    if two {
        out.push_str(&format!(
            "Durak for two, you against the person; the program deals. {}\n",
            match g.variant {
                Variant::ThrowIn => "Throw-in durak: no transfers.",
                Variant::Transfer => "Transfer durak: a defender may pass the attack back with a card of its rank before beating anything.",
            }
        ));
    } else {
        out.push_str(&format!(
            "Durak for {}, each for themselves; the program deals. {}\n",
            count_word(n),
            match g.variant {
                Variant::ThrowIn => "Throw-in durak: no passing.",
                Variant::Transfer => "Passing durak: before beating anything, a defender may lay a card of the attack's rank beside it; the attack then passes to the player on their left, who defends every card on the table.",
            }
        ));
        let around: Vec<String> = (1..n)
            .map(|k| (me + k) % n)
            .map(|s| {
                if g.out.contains(&s) {
                    format!("{} (out, safe)", who(s))
                } else {
                    format!("{} ({})", who(s), plural(g.hands[s].len(), "card"))
                }
            })
            .collect();
        let sits = if me == PERSON { String::new() } else { format!("You sit {}. ", place(n, me)) };
        out.push_str(&format!(
            "{sits}Clockwise from you: {}. Each attack goes to the attacker's left, the next in that order.\n",
            around.join(", ")
        ));
    }
    let suit = g.trump.suit.name();
    if g.talon.is_empty() {
        out.push_str(&format!("Trump: {suit} (the turned card was {}, drawn already).\n", g.trump));
    } else {
        out.push_str(&format!("Trump: {suit}. The turned card, {}, lies face up under the talon and is drawn last.\n", g.trump));
    }
    out.push_str(&format!(
        "Talon: {}. Discard pile: {}, face down.\n",
        plural(g.talon.len(), "card"),
        plural(g.discard.len(), "card")
    ));
    let hand = &g.hands[me];
    out.push_str(&format!("Your hand ({}): {}.\n", hand.len(), if hand.is_empty() { "empty".to_owned() } else { cards_text(hand) }));
    if two {
        let them = 1 - me;
        out.push_str(&format!("The person holds {}.\n", plural(g.hands[them].len(), "card")));
    }
    let out_now = g.out.contains(&me);
    if !g.is_over() {
        if out_now {
            out.push_str("You are out of cards with the talon empty: safe. The others play on.\n");
        } else if two {
            out.push_str(if g.leader == me { "You are attacking in this bout.\n" } else { "The person is attacking; you defend.\n" });
        } else if g.leader == me {
            out.push_str(&format!("This bout: you lead the attack on {}.\n", who(g.defender)));
        } else if g.defender == me {
            out.push_str(&format!("This bout: {} leads the attack on you; you defend.\n", who(g.leader)));
        } else {
            out.push_str(&format!("This bout: {} leads the attack on {}; you may throw in when the say comes to you.\n", who(g.leader), who(g.defender)));
        }
    }
    if g.table.is_empty() {
        out.push_str("The table is empty.\n");
    } else {
        let pairs: Vec<String> = g
            .table
            .iter()
            .map(|(a, b)| match b {
                Some(w) => format!("{a} beaten by {w}"),
                None => format!("{a} not beaten"),
            })
            .collect();
        out.push_str(&format!("On the table: {}.\n", pairs.join("; ")));
        if g.taking {
            if g.defender == me {
                out.push_str("You said you take.\n");
            } else {
                out.push_str(&format!("{} said they take.\n", cap(&who(g.defender))));
            }
        }
    }
    let seen = if me == PERSON { &state.seen_for_you } else { &state.models[me - 1].seen };
    if !seen.is_empty() {
        out.push_str(&format!("Since your last move: {}\n", seen.join(" ")));
    }
    match state.to_move() {
        Some(seat) if seat == me => out.push_str(&format!("It is your move. {}\n", choices(state, me))),
        Some(_) if two => out.push_str("It is the person's move: call game_wait.\n"),
        Some(seat) if seat != PERSON && state.models[seat - 1].client.is_none() => {
            out.push_str(&format!("It is {}'s move, and no model sits there yet: the table waits for one. Call game_wait.\n", who(seat)));
        }
        Some(seat) => out.push_str(&format!("It is {}'s move: call game_wait.\n", who(seat))),
        None => {}
    }
    out
}

fn new_seed() -> u64 {
    game_luck::fresh_seed() ^ 0x2468_ACE0_1357_9BDF
}

/// The number of players a model asked for: 2 (the default), 3 or 4.
fn players_asked(options: &Value) -> Result<Option<usize>, String> {
    let bad = |v: &Value| format!("players is 2, 3 or 4 (the default is 2), not {v}");
    match options.get("players") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let n = v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).ok_or_else(|| bad(v))?;
            if (2..=4).contains(&n) { Ok(Some(n as usize)) } else { Err(bad(v)) }
        }
    }
}

/// The way of playing, and the number of players when it names one: "throw-in" (the default),
/// "transfer" or "passing", and 2, 3 or 4 ("passing 4", "throw-in, 3 players").
fn read_setup(setup: &str) -> Result<(Variant, Option<usize>), String> {
    let bad = || format!("setup is \"throw-in\" (the default) or \"transfer\" (also \"passing\"), and may name the players, 2 to 4 (\"passing 4\"); not '{}'", setup.trim());
    let mut variant = Variant::ThrowIn;
    let mut players = None;
    let words = setup.to_ascii_lowercase();
    for word in words.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()) {
        match word {
            "throw-in" | "throwin" | "podkidnoy" | "classic" => variant = Variant::ThrowIn,
            "transfer" | "perevodnoy" | "passing" => variant = Variant::Transfer,
            "players" | "for" => {}
            n => match n.parse::<usize>() {
                Ok(n) if (2..=4).contains(&n) => players = Some(n),
                _ => return Err(bad()),
            },
        }
    }
    Ok((variant, players))
}

/// The name and model a model gave at game_open, trimmed.
fn given(options: &Value, key: &str) -> Option<String> {
    arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect())
}

/// What a model hears on sitting down at a table in progress.
fn sat_down(state: &State, model: usize) -> String {
    let n = state.players();
    format!(
        "You sit down at the person's table of {}, {}, in a game of {} durak in progress. The table waits for no one but the seat to move.",
        count_word(n),
        place(n, model + 1),
        if state.game.variant == Variant::Transfer { "passing" } else { "throw-in" }
    )
}

impl DurakGame {
    /// The model seat a call with no seat of its own is for: the asking session's own, else the
    /// first; a session that lost its seat when the person dealt a smaller table reads that it
    /// has none.
    fn seat_here(&self) -> usize {
        let state = self.session.lock();
        if state.unseated_here() { state.models.len() } else { state.session_seat().unwrap_or(0) }
    }
}

impl LiveGame for DurakGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/durak.md")
    }

    fn state(&self) -> String {
        self.state_at(self.seat_here())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        self.picture_at(self.seat_here(), size)
    }

    /// A new game; or, at the person's table of three or four in progress with its first model
    /// seat free and no other number of players asked, a seat at it.
    fn start(&self, options: &Value) -> Result<String, String> {
        let (variant, in_setup) = read_setup(arg_str(options, "setup").unwrap_or(""))?;
        // The seats are alike: the lowest trump leads. play_as is read and changes nothing.
        match arg_str(options, "play_as").unwrap_or("second") {
            "first" | "second" | "random" => {}
            other => return Err(format!("play_as is first, second or random, not '{other}'")),
        }
        let asked = players_asked(options)?.or(in_setup);
        let mut state = self.session.lock();
        let table = state.players();
        // A table of three or four in progress is not dealt again by a model: it sits down at
        // the first seat, the one the hub gives whoever starts a game, or nowhere.
        if !state.finished() && table > 2 && asked.is_none_or(|n| n == table) {
            if state.models[0].client.is_none() {
                state.sit(0, given(options, "name"), given(options, "model"));
                return Ok(sat_down(&state, 0));
            }
            return Err(format!(
                "every seat you may take at the person's table of {} is taken, and the game is in progress. It ends, or the person deals again, before you sit down",
                count_word(table)
            ));
        }
        let players = asked.unwrap_or(2);
        state.new_game(players, variant, new_seed());
        // The one who opened it sits at the first model seat, and nowhere else.
        if let Some(session) = game_mcp::client::current() {
            for seat in state.models.iter_mut().skip(1).filter(|m| m.session.as_deref() == Some(session.as_str())) {
                *seat = Default::default();
            }
        }
        state.sit(0, given(options, "name"), given(options, "model"));
        let g = &state.game;
        let first = match (g.leader, players) {
            (1, 2) => "You attack first".to_owned(),
            (_, 2) => "The person attacks first".to_owned(),
            (1, _) => "You lead the first attack".to_owned(),
            (s, _) => format!("{} leads the first attack", cap(&state.seat_name(s))),
        };
        let table = if players == 2 {
            String::new()
        } else {
            " You sit on the person's left; the other seats wait for models to open durak too.".to_owned()
        };
        Ok(format!(
            "New game of {} durak{}: six cards each, trump {} ({} turned under the talon). {first}, holding the lowest trump.{table}",
            variant.name(),
            if players == 2 { String::new() } else { format!(" for {}", count_word(players)) },
            g.trump.suit.name(),
            g.trump
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.play_at(self.seat_here(), text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.wait_at(self.seat_here(), timeout)
    }

    fn actions(&self) -> Vec<HubAction> {
        self.actions_at(self.seat_here())
    }

    fn act(&self, action: &str) -> Result<String, String> {
        self.act_at(self.seat_here(), action)
    }

    fn record(&self) -> Value {
        self.session.lock().record()
    }

    /// The record lists every hand as dealt and every card played: closed while playing.
    fn record_while_playing(&self) -> bool {
        false
    }

    fn save(&self) -> Result<PathBuf, String> {
        self.session.lock().save_record()
    }

    fn store(&self) -> Option<Store> {
        self.session.lock().store.clone()
    }

    /// The name of the model asking: its own seat's, else the first model's.
    fn model_name(&self) -> String {
        let state = self.session.lock();
        state.model_name_at(state.session_seat().unwrap_or(0))
    }

    /// A client spoke. Its session tells which seat; with none (or at two players, where every
    /// client is the one model) it is the first model's.
    fn seen(&self, introduced: Option<(&str, &str)>) {
        let mut state = self.session.lock();
        let session = game_mcp::client::current();
        if let (Some(session), Some((name, version))) = (&session, introduced) {
            state.introduce(session, name, version);
        }
        let seat = if session.is_none() || state.models.len() == 1 { Some(0) } else { state.session_seat() };
        if let Some(seat) = seat {
            state.seat_seen(seat, introduced);
        }
    }

    fn model_seats(&self) -> usize {
        self.session.lock().models.len()
    }

    fn state_at(&self, seat: usize) -> String {
        describe_at(&self.session.lock(), seat)
    }

    fn picture_at(&self, seat: usize, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        if seat >= state.models.len() {
            // No seat: the table with every hand face down.
            return (cap(&gone(state.players())), crate::picture::png_from(&state, state.players(), size));
        }
        (crate::picture::caption(&state, seat + 1), crate::picture::png_from(&state, seat + 1, size))
    }

    fn play_at(&self, seat: usize, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_plays_at(seat, text, reason)
    }

    fn wait_at(&self, seat: usize, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.to_move() == Some(seat + 1) || seat >= state.models.len())
    }

    fn actions_at(&self, seat: usize) -> Vec<HubAction> {
        let state = self.session.lock();
        if state.finished() || seat >= state.models.len() {
            return Vec::new();
        }
        if state.players() == 2 {
            vec![HubAction { name: "resign", about: "you give up the game; the person wins" }]
        } else {
            vec![HubAction { name: "resign", about: "you give up: you are the fool, and the game ends" }]
        }
    }

    fn act_at(&self, seat: usize, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        if seat >= state.models.len() {
            return Err(cap(&gone(state.players())));
        }
        match action {
            "resign" if state.resign(seat + 1) => Ok("You resigned the game.".to_owned()),
            "resign" => Err("The game is already over.".to_owned()),
            other => Err(format!("Durak has no action called '{other}'. Laying, beating, taking and done go through game_move.")),
        }
    }

    fn seen_at(&self, seat: usize, introduced: Option<(&str, &str)>) {
        self.session.seat_seen(seat, introduced);
    }

    /// A model opening durak at a table of three or four in progress takes its own seat again,
    /// or the first free one; at a full table, none.
    fn join(&self, already: Option<usize>, options: &Value) -> Option<usize> {
        let mut state = self.session.lock();
        if state.finished() || state.models.len() < 2 {
            return None;
        }
        let seat = match already {
            Some(k) if k < state.models.len() && (state.models[k].client.is_none() || state.models[k].session == game_mcp::client::current()) => k,
            _ => state.free_seat()?,
        };
        state.sit(seat, given(options, "name"), given(options, "model"));
        Some(seat)
    }

    /// A model opening a full table before the first card: the table deals again with one more
    /// seat (up to four), the models sitting keep theirs, and this one takes the new one.
    fn grow(&self, options: &Value) -> Option<usize> {
        let mut state = self.session.lock();
        if state.finished() || !state.game.moves.is_empty() || state.players() >= 4 {
            return None;
        }
        let (players, variant) = (state.players() + 1, state.game.variant);
        state.new_game(players, variant, new_seed());
        let seat = state.free_seat()?;
        state.sit(seat, given(options, "name"), given(options, "model"));
        Some(seat)
    }

    fn has_your_seat(&self) -> bool {
        true
    }

    fn your_state(&self) -> String {
        describe_for_you(&self.session.lock())
    }

    fn your_picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        (crate::picture::caption(&state, PERSON), crate::picture::png_from(&state, PERSON, size))
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.to_move() == Some(PERSON))
    }

    fn your_seen(&self, introduced: Option<(&str, &str)>, name: Option<&str>) {
        self.session.you_seen(introduced, name);
    }

    fn your_leave(&self) {
        self.session.you_leave();
    }

    /// The person entered this game from the menu, or let the models go: who was playing it is
    /// forgotten, so the screen offers to connect models again. The game stays.
    fn forget(&self) {
        self.session.lock().forget();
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
                let legal: Vec<String> = if state.person_may_move() { state.game.legal().iter().map(ToString::to_string).collect() } else { Vec::new() };
                Some(reply(json!({"person_to_move": state.person_may_move(), "finished": state.finished(), "legal": legal}).to_string()))
            }
            // A move made as if at the table: "move=7s", "move=9h%20on%207h", "move=take".
            "/debug/move" => {
                let text = query.strip_prefix("move=").unwrap_or("").replace("%20", " ");
                let mut state = self.session.lock();
                let done = state.game.read(&text).ok().is_some_and(|m| state.person_plays(m));
                Some(reply(json!({"moved": done}).to_string()))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    /// The state the model reads in the middle of a game: the table now, what happened since
    /// its last move, and no list of the discard pile.
    #[test]
    fn the_state_in_words() {
        let session = Session::new();
        let mut state = session.lock();
        state.new_game(2, Variant::ThrowIn, 21);
        let mut steps = 0;
        while steps < 30 {
            let Some(seat) = state.to_move() else { break };
            let legal = state.game.legal();
            let mv = legal.iter().find(|m| matches!(m, Move::Beat { .. })).or_else(|| legal.iter().find(|m| matches!(m, Move::Attack(_)))).copied().unwrap_or(legal[0]);
            if seat == PERSON {
                state.person_plays(mv);
            } else {
                if steps > 10 {
                    break;
                }
                state.model_plays(&mv.to_string(), None).unwrap();
            }
            steps += 1;
        }
        let text = describe(&state);
        println!("{text}");
        assert!(text.contains("Trump: ") && text.contains("Your hand ("));
        assert!(!text.contains("discard pile:"), "the discard pile is a count, not a list");
    }

    /// At a table of four, a seat reads the others clockwise from it, and whose move it is.
    #[test]
    fn a_seat_at_four_reads_the_table_around_it() {
        let session = Session::new();
        let mut state = session.lock();
        state.new_game(4, Variant::Transfer, 3);
        let text = describe_at(&state, 1);
        println!("{text}");
        assert!(text.contains("You sit across from the person") && text.contains("Clockwise from you: Seat 3 (6 cards), the person (6 cards), Seat 1 (6 cards)"), "{text}");
        assert!(text.contains("Passing durak") && text.contains("This bout:"), "{text}");
    }
}
