//! Hold'em as a game the hub serves, at a table of two to six. Each model reads the table from
//! its own seat, as a player there sees it now: its own two cards, the board, the pots, every
//! seat's stack and bet, who folded or is all-in, the actions since it last acted, and how the
//! hand before ended. Nothing older: what went by is for it to remember. A model playing for
//! the person reads the same from the person's seat. Another seat's cards show only as a
//! showdown shows them.

use std::path::PathBuf;
use std::time::Duration;

use game_mcp::hub::{Action as HubAction, GameInfo, LiveGame};
use game_mcp::records::Store;
use game_mcp::{HttpReply, arg_str};
use poker_core::{Action, Legal, RingEnded, Settings, Street};
use serde_json::{Value, json};

use crate::session::{Session, State, cards_text, hand_pots};

pub struct PokerGame {
    pub session: Session,
}

impl PokerGame {
    pub fn new(session: Session) -> PokerGame {
        PokerGame { session }
    }
}

pub const INFO: GameInfo = GameInfo {
    id: "poker",
    title: "Poker",
    about: "Hold'em for two to six, the last stack standing.",
    ready: true,
};

/// An action as it was made, in words: "call 40", "bet 60", "raise to 120", "all-in, 980 in this
/// round".
pub fn action_words(action: Action, legal: &Legal) -> String {
    match action {
        Action::Fold => "fold".to_owned(),
        Action::Check => "check".to_owned(),
        Action::Call => format!("call {}", legal.call.unwrap_or(0)),
        Action::To(n) if legal.raise.is_some_and(|r| r.1 == n) => format!("all-in, {n} in this round"),
        Action::To(n) if legal.is_bet => format!("bet {n}"),
        Action::To(n) => format!("raise to {n}"),
    }
}

/// What the seat to act may do, in words.
pub fn choices(state: &State) -> String {
    let legal = state.game.legal();
    let mut parts = Vec::new();
    if legal.fold {
        parts.push("fold".to_owned());
    }
    if legal.check {
        parts.push("check".to_owned());
    }
    if let Some(cost) = legal.call {
        parts.push(format!("call {cost}"));
    }
    if let Some((least, most)) = legal.raise {
        let word = if legal.is_bet { "bet" } else { "raise to" };
        if least == most {
            parts.push(format!("{word} {most} (all-in)"));
        } else {
            parts.push(format!("{word} {least} up to {most} (all-in)"));
        }
    }
    format!("You may: {}.", parts.join(", "))
}

/// A seat as the player at `me` reads it: "you"; heads-up the other is "the person" (for the
/// model playing for the person this becomes "your opponent"); at a larger table each by name
/// and seat number, "the person (seat 1)", "Gemini (seat 3)", "seat 4 (empty)".
pub fn who(state: &State, me: usize, seat: usize) -> String {
    if seat == me {
        "you".to_owned()
    } else if state.players() == 2 {
        "the person".to_owned()
    } else if seat == state.person {
        format!("the person (seat {})", seat + 1)
    } else if state.model_at(seat).is_none_or(|m| !m.seated()) {
        format!("seat {} (empty)", seat + 1)
    } else {
        format!("{} (seat {})", state.name_of(seat), seat + 1)
    }
}

/// What a model holding a seat the table no longer has hears.
pub fn no_seat(state: &State) -> String {
    format!(
        "You have no seat at this table: the match now is for {} players. game_open sits you down if a seat is free.",
        state.players()
    )
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + chars.as_str())
}

/// Names in a list: "a", "a and b", "a, b and c".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn street_words(street: Street) -> &'static str {
    match street {
        Street::Preflop => "before the flop",
        Street::Flop => "the flop",
        Street::Turn => "the turn",
        Street::River => "the river",
    }
}

/// Who won what at the end of a hand, at a table of three or more: "Gemini (seat 3) won the main
/// pot of 300; you won the side pot of 400".
fn pots_won(state: &State, me: usize, ended: &RingEnded) -> String {
    let many = ended.pots.len() > 1;
    ended
        .pots
        .iter()
        .enumerate()
        .map(|(i, pot)| {
            let name = match (i, many, ended.pots.len()) {
                (_, false, _) => "the pot".to_owned(),
                (0, true, _) => "the main pot".to_owned(),
                (_, true, 2) => "the side pot".to_owned(),
                (i, true, _) => format!("side pot {i}"),
            };
            let winners: Vec<String> = pot.winners.iter().map(|w| who(state, me, *w)).collect();
            if winners.len() == 1 {
                format!("{} won {name} of {}", winners[0], pot.amount)
            } else {
                format!("{} split {name} of {}", listed(&winners), pot.amount)
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The state as the first model reads it: heads-up, the model's.
pub fn describe(state: &State) -> String {
    describe_at(state, 0)
}

/// The state as the model at model seat `k` reads it.
pub fn describe_at(state: &State, k: usize) -> String {
    if k >= state.models.len() {
        return format!("{}\n", no_seat(state));
    }
    describe_from(state, state.seat_of_model(k))
}

/// The state as the model playing for the person reads it: the same words from the person's
/// seat, the other side heads-up called "your opponent".
pub fn describe_for_you(state: &State) -> String {
    format!("{}{}", game_mcp::seat::HEADER, game_mcp::seat::reword(&describe_from(state, state.person)))
}

/// The table from seat `me`: its own two cards, the others' only as a showdown showed them.
/// Heads-up it reads as it always has, the other side being "the person".
pub fn describe_from(state: &State, me: usize) -> String {
    let game = &state.game;
    let n = state.players();
    let heads_up = n == 2;
    let hand = game.hand();
    let who = |seat: usize| who(state, me, seat);
    let other = (me + 1) % n;
    let mut out = String::new();
    if let Some(winner) = game.winner {
        out.push_str(&match game.resigned {
            Some(seat) if game.out.last() == Some(&seat) => format!("The match is over: {} resigned.\n", who(seat)),
            _ => format!("The match is over: {} won every chip.\n", who(winner)),
        });
        out.push_str(&format!("{} won.\n", capital(&who(winner))));
    } else if state.stopped {
        out.push_str("The match was stopped. game_open starts another.\n");
    }
    if heads_up {
        out.push_str(
            "Heads-up no-limit hold'em, you against the person; the program deals. A bet or raise is \
             written as your total for the current round.\n",
        );
    } else {
        out.push_str(&format!(
            "No-limit hold'em at a table of {n}, everyone for himself; the program deals. You sit at seat {}; \
             the seats go clockwise and the button moves one seat to the left each hand. A bet or raise is \
             written as your total for the current round.\n",
            me + 1
        ));
    }
    let (small, big) = (hand.small, hand.big);
    let every = game.settings.double_every;
    let next_doubling = match (hand.number - 1).checked_div(every) {
        Some(done) => format!("; they double every {every} hands, next at hand {}", done * every + every + 1),
        None => String::new(),
    };
    out.push_str(&format!("Hand {}. Blinds {small}/{big}{next_doubling}.\n", hand.number));
    let has = |seat: usize| if seat == me { "you have".to_owned() } else { format!("{} has", who(seat)) };
    if heads_up {
        out.push_str(&format!(
            "{} the dealer button and posted the small blind; {} posted the big blind.\n",
            if hand.button == me { "You have" } else { "The person has" },
            who(hand.big_seat)
        ));
    } else {
        out.push_str(&format!(
            "{} the dealer button; {} posted the small blind and {} the big blind.\n",
            capital(&has(hand.button)),
            who(hand.small_seat),
            who(hand.big_seat)
        ));
    }
    // How the hand before ended, until you act in this one: what you would just have seen.
    let acted_here = hand.actions.iter().any(|(_, seat, _, _)| *seat == me);
    if !acted_here
        && hand.ended.is_none()
        && let Some(last) = game.history.last()
        && let Some(ended) = &last.ended
    {
        let shown = |seat: usize| ended.shown.iter().find(|(s, _, _)| *s == seat).map(|(_, v, _)| v.words());
        if heads_up {
            let pot: u32 = ended.pots.iter().map(|p| p.amount).sum();
            let won = match ended.pots.first().map(|p| p.winners.as_slice()) {
                Some([w]) => format!("{} won the pot of {pot}", who(*w)),
                _ => format!("the pot of {pot} was split"),
            };
            let how = if ended.by_fold {
                let winner = ended.pots.first().and_then(|p| p.winners.first()).copied().unwrap_or(other);
                format!(", {} folded", who((winner + 1) % n))
            } else if let (Some(mine), Some(theirs)) = (shown(me), shown(other)) {
                format!(
                    ". At the showdown you had {mine} ({}), the person {theirs} ({})",
                    cards_text(&last.holes[me]),
                    cards_text(&last.holes[other])
                )
            } else {
                String::new()
            };
            out.push_str(&format!("The hand before (hand {}): {won}{how}.\n", last.number));
        } else {
            let how = if ended.by_fold {
                ", everyone else folded".to_owned()
            } else {
                let hands: Vec<String> = ended
                    .shown
                    .iter()
                    .map(|(seat, value, _)| {
                        let verb = if *seat == me { " had" } else { "" };
                        format!("{}{verb} {} ({})", who(*seat), value.words(), cards_text(&last.holes[*seat]))
                    })
                    .collect();
                format!(". At the showdown: {}", hands.join(", "))
            };
            out.push_str(&format!("The hand before (hand {}): {}{how}.\n", last.number, pots_won(state, me, ended)));
        }
    }
    let gone = game.out.contains(&me);
    if gone {
        out.push_str("You have no chips left: you are out of this match. game_wait returns when it is over.\n");
    } else {
        out.push_str(&format!("Your cards: {}.\n", cards_text(&hand.holes[me])));
    }
    if hand.board.is_empty() {
        out.push_str("Board: no cards yet (before the flop).\n");
    } else {
        out.push_str(&format!("Board: {} ({}).\n", cards_text(&hand.board), street_words(hand.street)));
    }
    if let Some(ended) = &hand.ended {
        if heads_up {
            let pot: u32 = ended.pots.iter().map(|p| p.amount).sum();
            out.push_str(&format!(
                "This hand is over: {}.\n",
                match ended.pots.first().map(|p| p.winners.as_slice()) {
                    Some([w]) => format!("{} won {pot}", who(*w)),
                    _ => "the pot was split".to_owned(),
                }
            ));
        } else {
            out.push_str(&format!("This hand is over: {}.\n", pots_won(state, me, ended)));
        }
    } else if heads_up {
        out.push_str(&format!(
            "Pot: {} in the middle; in this round you have put in {}, the person {}.\n",
            hand.pot, hand.bets[me], hand.bets[other]
        ));
    } else {
        out.push_str(&format!("Pot: {} in the middle.\n", hand.pot));
    }
    if heads_up {
        out.push_str(&format!("Stacks: you {}, the person {}.\n", game.stacks[me], game.stacks[other]));
    } else {
        out.push_str("The table, clockwise from you:\n");
        for seat in (0..n).map(|k| (me + k) % n) {
            let stack = game.stacks[seat];
            let line = if game.out.contains(&seat) || !hand.dealt[seat] {
                "out of chips, left the table".to_owned()
            } else if hand.folded[seat] {
                format!("folded, {stack} chips")
            } else if stack == 0 && hand.ended.is_none() {
                format!("all-in, {} in this hand", hand.put[seat])
            } else if hand.bets[seat] > 0 {
                format!("{stack} chips, {} in this round", hand.bets[seat])
            } else {
                format!("{stack} chips")
            };
            out.push_str(&format!("- {}: {line}.\n", capital(&who(seat))));
        }
        let pots = hand_pots(hand, &game.stacks);
        if hand.ended.is_none() && pots.len() > 1 {
            let words: Vec<String> = pots
                .iter()
                .enumerate()
                .map(|(i, (amount, open))| {
                    let name = if i == 0 { "the main pot".to_owned() } else if pots.len() == 2 { "a side pot".to_owned() } else { format!("side pot {i}") };
                    let open: Vec<String> = open.iter().map(|s| who(*s)).collect();
                    format!("{name} of {amount} for {}", listed(&open))
                })
                .collect();
            out.push_str(&format!("The pots with this round's bets: {}.\n", words.join("; ")));
        }
    }
    // What the others did: heads-up the person's last action; at a larger table, every action
    // since yours in this hand.
    if heads_up {
        if let Some((street, seat, action, put_in)) = hand.actions.last()
            && *seat == other
        {
            out.push_str(&format!("The person's last action, {}: {}.\n", street.name(), done_words(*action, *put_in)));
        }
    } else {
        let mine = hand.actions.iter().rposition(|(_, seat, _, _)| *seat == me);
        let since: Vec<String> = hand.actions[mine.map_or(0, |i| i + 1)..]
            .iter()
            .map(|(_, seat, action, put_in)| format!("{} {}", who(*seat), done_words(*action, *put_in)))
            .collect();
        if !since.is_empty() {
            let head = if mine.is_some() { "Since your last action" } else { "This hand so far" };
            out.push_str(&format!("{head}: {}.\n", since.join(", ")));
        }
    }
    match state.to_act() {
        Some(seat) if seat == me => out.push_str(&format!("It is your move. {}\n", choices(state))),
        Some(_) if heads_up => out.push_str("It is the person's move: call game_wait.\n"),
        Some(seat) if seat != state.person && state.model_at(seat).is_none_or(|m| !m.seated()) => out.push_str(&format!(
            "It is the move of {}, and no model sits there yet: the table waits for one. Call game_wait.\n",
            who(seat)
        )),
        Some(seat) => out.push_str(&format!("It is the move of {}: call game_wait.\n", who(seat))),
        None => {}
    }
    out
}

/// What a seat did, in words: "folded", "called 40", "made it 120 for the round".
fn done_words(action: Action, put_in: u32) -> String {
    match action {
        Action::Fold => "folded".to_owned(),
        Action::Check => "checked".to_owned(),
        Action::Call => format!("called {put_in}"),
        Action::To(n) => format!("made it {n} for the round"),
    }
}

fn new_seed() -> u64 {
    game_luck::fresh_seed() ^ 0x1234_5678_9ABC_DEF1
}

/// The players a `game_open` asks for, from `players` (2 to 6) or `setup` ("4 players").
fn players_asked(options: &Value) -> Result<Option<usize>, String> {
    let given = options.get("players").filter(|v| !v.is_null());
    let from_setup = arg_str(options, "setup").and_then(|s| {
        let words: Vec<String> = s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_ascii_lowercase).collect();
        words.windows(2).find(|w| w[1].starts_with("player")).and_then(|w| w[0].parse::<u64>().ok())
    });
    let n = match given {
        Some(v) => Some(v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).ok_or_else(|| format!("players is a number from 2 to 6, not {v}"))?),
        None => from_setup,
    };
    match n {
        None => Ok(None),
        Some(n @ 2..=6) => Ok(Some(n as usize)),
        Some(n) => Err(format!("players is a number from 2 to 6, not {n}")),
    }
}

/// The starting stack a `setup` gives: a number on its own ("2000", or "4 players, 2000").
fn stack_asked(options: &Value) -> Result<Option<u32>, String> {
    let Some(text) = arg_str(options, "setup") else { return Ok(None) };
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
    let mut stack = None;
    for (i, word) in words.iter().enumerate() {
        if word.to_ascii_lowercase().starts_with("player") {
            continue;
        }
        if words.get(i + 1).is_some_and(|next| next.to_ascii_lowercase().starts_with("player")) {
            continue;
        }
        stack = Some(word.parse::<u32>().ok().filter(|n| (100..=1_000_000).contains(n)).ok_or_else(|| {
            format!("setup is the starting stack, a number from 100 up, and may say how many play (\"4 players\"), not '{text}'")
        })?);
    }
    Ok(stack)
}

impl PokerGame {
    /// The model seat of the client session answering now, if it holds one.
    fn session_seat(&self) -> Option<usize> {
        let session = game_mcp::client::current()?;
        self.session.lock().model_of_session(&session)
    }
}

impl LiveGame for PokerGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/poker.md")
    }

    fn state(&self) -> String {
        self.state_at(0)
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        self.picture_at(0, size)
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let players = players_asked(options)?;
        let stack = stack_asked(options)?;
        let mut settings = Settings::default();
        if let Some(stack) = stack {
            settings.stack = stack;
            settings.small = (stack / 100).max(1);
        }
        let mut state = self.session.lock();
        // Left out, the count is the table's as it stands (two, or what the person set at New match).
        let n = players.unwrap_or(state.players());
        // The first hand's button: seat 0. "first" puts the model opening the game there, on the
        // person's left, so the person sits at the last seat.
        let person = match arg_str(options, "play_as").unwrap_or("second") {
            "first" => n - 1,
            "second" => 0,
            "random" => (game_luck::fresh_seed() % n as u64) as usize,
            other => return Err(format!("play_as is first, second or random, not '{other}'")),
        };
        state.new_match(person, n, settings, new_seed());
        state.models[0] = Default::default();
        state.sit(0, game_mcp::client::current(), options);
        let (small, big) = (settings.small, settings.small * 2);
        Ok(if n == 2 {
            format!("New match of heads-up hold'em started: {} chips each, blinds {small}/{big}.", settings.stack)
        } else {
            format!(
                "New match of hold'em for {n} started: {} chips each, blinds {small}/{big}. You sit at seat {}; each other model seat waits for a model to open poker and sit down.",
                settings.stack,
                state.seat_of_model(0) + 1
            )
        })
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.play_at(0, text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.wait_at(0, timeout)
    }

    fn actions(&self) -> Vec<HubAction> {
        self.actions_at(0)
    }

    fn act(&self, action: &str) -> Result<String, String> {
        self.act_at(0, action)
    }

    fn record(&self) -> Value {
        self.session.lock().record()
    }

    /// The record shows every player's cards: closed while the match is played.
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
        let k = self.session_seat().unwrap_or(0);
        self.session.lock().model_name_at(k)
    }

    /// A client spoke. Heads-up (or with no session) it is the model; at a larger table, the
    /// model whose session sits at a seat (a client not seated yet is named when it sits down).
    fn seen(&self, introduced: Option<(&str, &str)>) {
        let seat = match game_mcp::client::current() {
            Some(session) => {
                let state = self.session.lock();
                state.model_of_session(&session).or_else(|| (state.players() == 2).then_some(0))
            }
            None => Some(0),
        };
        if let Some(k) = seat {
            self.session.client_seen_at(k, introduced);
        }
    }

    fn model_seats(&self) -> usize {
        self.session.lock().players() - 1
    }

    fn state_at(&self, seat: usize) -> String {
        describe_at(&self.session.lock(), seat)
    }

    fn picture_at(&self, seat: usize, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let line = describe_at(&state, seat).lines().find(|l| l.starts_with("Hand ")).unwrap_or_default().to_owned();
        let me = state.seat_of_model(seat.min(state.models.len().saturating_sub(1)));
        let words = if state.players() == 2 {
            "The table seen from your seat: your two cards at the bottom, the person's face down at the top, the board in the middle with the pot under it; each seat's stack under its cards and its bet in front of it; the dealer button by its owner."
        } else {
            "The table seen from your seat: your two cards at the bottom, the others' clockwise from your left, each with its stack under its cards and its bet in front of it toward the middle; the board in the middle with the pot under it; the dealer button by its owner."
        };
        (format!("{line} {words}"), crate::picture::png_from(&state, me, size))
    }

    fn play_at(&self, seat: usize, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_acts_at(seat, text, reason)
    }

    fn wait_at(&self, seat: usize, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| {
            state.finished() || seat >= state.models.len() || state.to_act() == Some(state.seat_of_model(seat))
        })
    }

    fn actions_at(&self, seat: usize) -> Vec<HubAction> {
        let state = self.session.lock();
        if state.finished() || seat >= state.models.len() || state.game.out.contains(&state.seat_of_model(seat)) {
            return Vec::new();
        }
        vec![HubAction {
            name: "resign",
            about: if state.players() == 2 {
                "you give up the match; the person wins"
            } else {
                "you give up the match: your hand is folded and you leave the table with nothing"
            },
        }]
    }

    fn act_at(&self, seat: usize, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        if seat >= state.models.len() {
            return Err(no_seat(&state));
        }
        let me = state.seat_of_model(seat);
        match action {
            "resign" if state.resign(me) => Ok("You resigned the match.".to_owned()),
            "resign" => Err("The match is already over for you.".to_owned()),
            other => Err(format!("Poker has no action called '{other}'. Fold, check, call, bet and raise go through game_move.")),
        }
    }

    fn seen_at(&self, seat: usize, introduced: Option<(&str, &str)>) {
        self.session.client_seen_at(seat, introduced);
    }

    fn join(&self, already: Option<usize>, options: &Value) -> Option<usize> {
        self.session.lock().join(game_mcp::client::current(), already, options)
    }

    /// A model opening a full table before the first action: the match deals again with one
    /// more seat (up to six), the models sitting keep theirs, and this one takes the new one.
    fn grow(&self, options: &Value) -> Option<usize> {
        let mut state = self.session.lock();
        let fresh = state.game.history.is_empty() && state.game.hand().actions.is_empty();
        if state.finished() || !fresh || state.players() >= 6 {
            return None;
        }
        let (person, players, settings) = (state.person, state.players() + 1, state.game.settings);
        state.new_match(person, players, settings, new_seed());
        drop(state);
        self.session.lock().join(game_mcp::client::current(), None, options)
    }

    /// The person entered this game from the menu: who was playing it is forgotten, so the
    /// screen offers to connect models again.
    fn forget(&self) {
        let mut state = self.session.lock();
        for model in &mut state.models {
            *model = Default::default();
        }
        state.version += 1;
    }

    fn has_your_seat(&self) -> bool {
        true
    }

    fn your_state(&self) -> String {
        describe_for_you(&self.session.lock())
    }

    fn your_picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let line = describe_for_you(&state).lines().find(|l| l.starts_with("Hand ")).unwrap_or_default().to_owned();
        let words = if state.players() == 2 {
            "The table seen from your seat (the person's, which you play): your two cards at the bottom, your opponent's face down at the top, the board in the middle with the pot under it; each seat's stack under its cards; the dealer button by its owner."
        } else {
            "The table seen from your seat (the person's, which you play): your two cards at the bottom, the others' clockwise from your left with their stacks and bets; the board in the middle with the pot under it; the dealer button by its owner."
        };
        (format!("{line} {words}"), crate::picture::png_from(&state, state.person, size))
    }

    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().you_move(text, reason)
    }

    fn your_wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.to_act() == Some(state.person))
    }

    fn your_seen(&self, introduced: Option<(&str, &str)>, name: Option<&str>) {
        self.session.you_seen(introduced, name);
    }

    fn your_leave(&self) {
        self.session.you_leave();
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
                let legal = state.game.legal();
                Some(reply(
                    json!({
                        "hand": state.game.hand().number,
                        "players": state.players(),
                        "to_act": state.to_act(),
                        "person_to_act": state.person_may_act(),
                        "finished": state.finished(),
                        "call": legal.call,
                        "raise": legal.raise,
                        "check": legal.check,
                    })
                    .to_string(),
                ))
            }
            // An action made as if at the table: "act=call", "act=raise%20120".
            "/debug/act" => {
                let text = query.strip_prefix("act=").unwrap_or("").replace("%20", " ");
                let mut state = self.session.lock();
                let done = state.game.read(&text).ok().is_some_and(|a| state.person_acts(a));
                Some(reply(json!({"acted": done}).to_string()))
            }
            _ => None,
        }
    }
}
