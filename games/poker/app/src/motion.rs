//! What the table shows: the match a moment behind, so the dealing and the betting are seen
//! happening. The dealer deals card after card from the middle; chips slide from a seat to the
//! bet in front of it and from the bets to the pot; the board's cards turn; at a showdown the
//! cards still in turn over; each pot slides to its winners. Whatever the table did in one
//! instant waits in a line and is shown in order. Nothing here draws.

use game_motion::{Line, carry, hop, smooth};
use poker_core::{Action, Card, Ring, RingEnded, RingHand, RingHappening};

use crate::layout;

/// How long things take, in seconds: quick, crisp, readable.
pub mod pace {
    /// Dealing two cards to two players; each two more add `DEAL_MORE`.
    pub const DEAL: f32 = 0.9;
    pub const DEAL_MORE: f32 = 0.2;
    /// The pot sliding over after a fold, and a moment to see it.
    pub const AWARD_FOLD: f32 = 1.1;
    pub const BET: f32 = 0.3;
    pub const CHECK: f32 = 0.22;
    pub const FOLD: f32 = 0.36;
    pub const GATHER: f32 = 0.3;
    pub const CARD: f32 = 0.24;
    pub const SHOW: f32 = 0.4;
    /// The pots sliding to their winners, and time to read the hands before the next deal.
    pub const AWARD: f32 = 2.6;
    pub const OUT: f32 = 0.3;
}

/// The table as it is shown: one entry per seat in each list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub hand: u32,
    pub button: Option<usize>,
    /// Each seat's two cards (none before the first deal).
    pub holes: Vec<[Card; 2]>,
    /// How many of each seat's cards lie in front of it.
    pub dealt: Vec<u8>,
    /// Whose cards lie face up (the viewer's always).
    pub up: Vec<bool>,
    /// The seats dealt into this hand.
    pub in_hand: Vec<bool>,
    pub folded: Vec<bool>,
    pub board: Vec<Card>,
    pub bets: Vec<u32>,
    /// What each seat put into the pot in the rounds before this one.
    pub gathered: Vec<u32>,
    pub pot: u32,
    pub stacks: Vec<u32>,
    /// The seats that left the table.
    pub out: Vec<bool>,
    /// How the hand ended, in words, while it is shown.
    pub result: Option<String>,
    /// The five cards that won the main pot, lit.
    pub best: Vec<Card>,
    /// The last thing each seat did this round: "check", "call 40", "raise to 120".
    pub said: Vec<Option<String>>,
    pub over: bool,
}

impl View {
    /// An empty table of `stacks.len()` seats.
    fn with(stacks: Vec<u32>, out: Vec<bool>) -> View {
        let n = stacks.len();
        View {
            dealt: vec![0; n],
            up: vec![false; n],
            in_hand: vec![false; n],
            folded: vec![false; n],
            bets: vec![0; n],
            gathered: vec![0; n],
            said: vec![None; n],
            out: if out.len() == n { out } else { vec![false; n] },
            stacks,
            ..Default::default()
        }
    }

    pub fn players(&self) -> usize {
        self.stacks.len()
    }

    /// Still in the hand: dealt in and not folded.
    pub fn live(&self, seat: usize) -> bool {
        self.in_hand.get(seat).copied().unwrap_or(false) && !self.folded.get(seat).copied().unwrap_or(false)
    }

    /// Still in the hand with nothing left to bet.
    pub fn all_in(&self, seat: usize) -> bool {
        self.live(seat) && self.stacks[seat] == 0 && !self.out.get(seat).copied().unwrap_or(false) && !self.over
    }

    /// The pots in the middle, from the chips gathered (this round's bets still lie in front of
    /// the seats): the main pot first, then the side pots made by an all-in for less.
    pub fn pots(&self) -> Vec<u32> {
        let n = self.players();
        let live: Vec<bool> = (0..n).map(|s| self.live(s)).collect();
        let all_in: Vec<bool> = (0..n).map(|s| self.all_in(s)).collect();
        crate::session::pots(&self.gathered, &live, &all_in).into_iter().map(|(amount, _)| amount).collect()
    }
}

/// Something to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Deal { hand: u32, button: usize, small_seat: usize, big_seat: usize, holes: Vec<[Card; 2]>, dealt: Vec<bool>, small: u32, big: u32 },
    Bet { seat: usize, put_in: u32, words: String },
    Check { seat: usize },
    Fold { seat: usize },
    Gather,
    Board { cards: Vec<Card> },
    /// The cards of these seats turn over.
    Show { seats: Vec<usize> },
    Award { ended: RingEnded, words: String },
    /// A seat left the table.
    Out { seat: usize },
    Over,
}

impl Act {
    pub fn seconds(&self) -> f32 {
        match self {
            Act::Deal { dealt, .. } => {
                let players = dealt.iter().filter(|d| **d).count().max(2) as f32;
                pace::DEAL + (players - 2.0) * pace::DEAL_MORE
            }
            Act::Bet { .. } => pace::BET,
            Act::Check { .. } => pace::CHECK,
            Act::Fold { .. } => pace::FOLD,
            Act::Gather => pace::GATHER,
            Act::Board { cards } => pace::CARD * cards.len() as f32 * 0.75 + 0.1,
            Act::Show { .. } => pace::SHOW,
            Act::Award { ended, .. } if ended.by_fold => pace::AWARD_FOLD,
            Act::Award { .. } => pace::AWARD,
            Act::Out { .. } => pace::OUT,
            Act::Over => 0.1,
        }
    }
}

/// Something in the air now, in table units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flight {
    /// A card: its face (none for a back), from, to, how far (eased), how high, how far through
    /// turning over (0 to 1; at 0.5 it is edge-on) for a card that turns, how solid, its size and
    /// how far it is turned on the table (radians).
    Card { card: Option<Card>, from: (f32, f32), to: (f32, f32), t: f32, lift: f32, turn: Option<f32>, fade: f32, scale: f32, lean: f32 },
    Chips { amount: u32, from: (f32, f32), to: (f32, f32), t: f32 },
}

/// Something for the ear, at the moment it is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Shuffle,
    Slide { after: f32 },
    Place { after: f32 },
    Chips { after: f32 },
    Pot { after: f32 },
}

pub struct Shown {
    pub view: View,
    line: Line<Act>,
    pub revision: u64,
}

impl Default for Shown {
    fn default() -> Self {
        Shown::new()
    }
}

/// A round's bets split into what goes to the pot and what nobody matched, which goes back: the
/// part of a single highest bet above the next one.
fn matched(bets: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let mut order: Vec<(u32, usize)> = bets.iter().copied().enumerate().map(|(s, b)| (b, s)).collect();
    order.sort_by(|a, b| b.cmp(a));
    let mut to_pot = bets.to_vec();
    let mut back = vec![0; bets.len()];
    if let [(top, seat), (second, _), ..] = order.as_slice()
        && top > second
    {
        back[*seat] = top - second;
        to_pot[*seat] = *second;
    }
    (to_pot, back)
}

/// The deal's order: two rounds, the seat left of the button first, the button last.
fn deal_order(button: usize, dealt: &[bool]) -> Vec<(usize, usize)> {
    let n = dealt.len();
    let seats: Vec<usize> = (1..=n).map(|k| (button + k) % n).filter(|s| dealt[*s]).collect();
    (0..2).flat_map(|i| seats.iter().map(move |s| (*s, i))).collect()
}

impl Shown {
    /// A new match: the stacks as they start, nothing dealt.
    pub fn restart(&mut self, stacks: Vec<u32>) {
        self.line.clear();
        self.view = View::with(stacks, Vec::new());
        self.revision += 1;
    }

    pub fn new() -> Shown {
        Shown { view: View::default(), line: Line::new(), revision: 1 }
    }

    /// The table as the match stands now, with nothing to play: for a window just opened.
    pub fn catch_up(&mut self, game: &Ring, viewer: usize) {
        self.line.clear();
        let hand = game.hand();
        let n = game.players();
        let showdown = hand.ended.as_ref().is_some_and(|e| !e.by_fold);
        let mut view = View::with(game.stacks.clone(), (0..n).map(|s| game.out.contains(&s)).collect());
        view.hand = hand.number;
        view.button = Some(hand.button);
        view.holes = hand.holes.clone();
        view.in_hand = hand.dealt.clone();
        view.dealt = hand.dealt.iter().map(|d| if *d { 2 } else { 0 }).collect();
        view.folded = (0..n).map(|s| hand.dealt[s] && hand.folded[s]).collect();
        view.up = (0..n).map(|s| s == viewer || (showdown && hand.dealt[s] && !hand.folded[s])).collect();
        view.board = hand.board.clone();
        view.bets = hand.bets.clone();
        view.gathered = (0..n).map(|s| hand.put[s] - hand.bets[s]).collect();
        view.pot = hand.pot;
        view.over = game.is_over();
        // What each did this round, as the bets show it: later actions over earlier ones.
        let mut opened = hand.street == poker_core::Street::Preflop;
        for (street, seat, action, put_in) in &hand.actions {
            if *street != hand.street {
                continue;
            }
            let all_in = game.stacks[*seat] == 0 && !hand.folded[*seat];
            view.said[*seat] = Some(match action {
                Action::Fold => "fold".to_owned(),
                Action::Check => "check".to_owned(),
                Action::Call if all_in => format!("all-in {}", hand.bets[*seat]),
                Action::Call => format!("call {put_in}"),
                Action::To(n) if all_in => format!("all-in {n}"),
                Action::To(n) if !opened => format!("bet {n}"),
                Action::To(n) => format!("raise to {n}"),
            });
            opened |= matches!(action, Action::To(_));
        }
        self.view = view;
        self.revision += 1;
    }

    pub fn push(&mut self, act: Act, scale: f32) {
        let seconds = act.seconds() * scale;
        self.line.push(act, seconds);
    }

    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    /// Turns what the table did into things to show. `names`: what each seat is called in the
    /// words of a result ("You" for the viewer).
    pub fn hear(&mut self, happening: &RingHappening, game: &Ring, viewer: usize, names: &[String], scale: f32) {
        let hand_of = |n: u32| -> Option<&RingHand> {
            if game.hand().number == n { Some(game.hand()) } else { game.history.iter().find(|h| h.number == n) }
        };
        match happening {
            RingHappening::Dealt { hand, button, small_seat, big_seat, small, big } => {
                if let Some(h) = hand_of(*hand) {
                    let act = Act::Deal {
                        hand: *hand,
                        button: *button,
                        small_seat: *small_seat,
                        big_seat: *big_seat,
                        holes: h.holes.clone(),
                        dealt: h.dealt.clone(),
                        small: *small,
                        big: *big,
                    };
                    self.push(act, scale);
                }
            }
            RingHappening::Acted { seat, action, put_in } => {
                let act = match action {
                    Action::Fold => Act::Fold { seat: *seat },
                    Action::Check => Act::Check { seat: *seat },
                    Action::Call => Act::Bet { seat: *seat, put_in: *put_in, words: format!("call {put_in}") },
                    Action::To(n) => Act::Bet { seat: *seat, put_in: *put_in, words: format!("to {n}") },
                };
                self.push(act, scale);
            }
            RingHappening::Board { cards, .. } => {
                self.push(Act::Gather, scale);
                self.push(Act::Board { cards: cards.clone() }, scale);
            }
            RingHappening::Won(ended) => {
                self.push(Act::Gather, scale);
                let seats: Vec<usize> = ended.shown.iter().map(|(s, _, _)| *s).filter(|s| *s != viewer).collect();
                if !ended.by_fold && !seats.is_empty() {
                    self.push(Act::Show { seats }, scale);
                }
                let name = |s: usize| names.get(s).cloned().unwrap_or_else(|| format!("Seat {}", s + 1));
                let verb = |s: usize| if s == viewer { "win" } else { "wins" };
                let value = |s: usize| ended.shown.iter().find(|(w, _, _)| *w == s).map(|(_, v, _)| v.words());
                let parts: Vec<String> = ended
                    .pots
                    .iter()
                    .enumerate()
                    .map(|(i, pot)| {
                        let what = if i == 0 { grouped(pot.amount) } else { format!("the side pot of {}", grouped(pot.amount)) };
                        match pot.winners.as_slice() {
                            [w] => match value(*w).filter(|_| i == 0) {
                                Some(words) => format!("{} {} {what} with {words}", name(*w), verb(*w)),
                                None => format!("{} {} {what}", name(*w), verb(*w)),
                            },
                            many => format!("Split pot, {} each", grouped(pot.amount / many.len() as u32)),
                        }
                    })
                    .collect();
                self.push(Act::Award { ended: ended.clone(), words: parts.join(" · ") }, scale);
            }
            RingHappening::Out { seat } => self.push(Act::Out { seat: *seat }, scale),
            RingHappening::MatchOver { .. } => self.push(Act::Over, scale),
        }
    }

    /// Moves the show on; returns what should be heard.
    pub fn advance(&mut self, now: f64) -> Vec<Cue> {
        let mut cues = Vec::new();
        for _ in 0..256 {
            let hurry = match self.line.waiting() {
                0..=2 => 1.0,
                3..=6 => 1.6,
                _ => 2.8,
            };
            let stepped = self.line.step(now, hurry);
            for act in stepped.ended {
                self.finish(&act);
                self.revision += 1;
            }
            if !stepped.began {
                break;
            }
            let seconds = self.line.playing_seconds().unwrap_or(0.0);
            if let Some((act, _)) = self.line.playing(now) {
                let act = act.clone();
                self.begin(&act, seconds, &mut cues);
                self.revision += 1;
            }
            if seconds > 0.0 {
                break;
            }
        }
        cues
    }

    fn begin(&mut self, act: &Act, seconds: f32, cues: &mut Vec<Cue>) {
        let v = &mut self.view;
        match act {
            Act::Deal { hand, button, holes, dealt, .. } => {
                let mut fresh = View::with(v.stacks.clone(), v.out.clone());
                fresh.hand = *hand;
                fresh.button = Some(*button);
                fresh.holes = holes.clone();
                fresh.in_hand = dealt.clone();
                *v = fresh;
                cues.push(Cue::Shuffle);
                let cards = deal_order(*button, dealt).len().min(8);
                for k in 0..cards {
                    cues.push(Cue::Slide { after: seconds * (0.2 + 0.56 * k as f32 / cards.max(1) as f32) });
                }
                cues.push(Cue::Chips { after: seconds * 0.85 });
            }
            Act::Bet { seat, put_in, .. } => {
                v.stacks[*seat] = v.stacks[*seat].saturating_sub(*put_in);
                cues.push(Cue::Chips { after: seconds * 0.75 });
            }
            Act::Check { .. } => cues.push(Cue::Place { after: 0.0 }),
            Act::Fold { .. } => cues.push(Cue::Slide { after: 0.0 }),
            Act::Gather => {
                if v.bets.iter().any(|b| *b > 0) {
                    cues.push(Cue::Chips { after: seconds * 0.7 });
                }
            }
            Act::Board { cards } => {
                for k in 0..cards.len() {
                    cues.push(Cue::Slide { after: seconds * (0.05 + 0.25 * k as f32) });
                }
                cues.push(Cue::Place { after: seconds * 0.9 });
            }
            Act::Show { .. } => cues.push(Cue::Place { after: seconds * 0.5 }),
            Act::Award { ended, words } => {
                cues.push(Cue::Pot { after: 0.05 });
                v.result = Some(words.clone());
                let first = ended.pots.first().and_then(|p| p.winners.first()).copied();
                v.best = match first.and_then(|w| ended.shown.iter().find(|(s, _, _)| *s == w)) {
                    Some((_, _, five)) if !ended.by_fold => five.to_vec(),
                    _ => Vec::new(),
                };
            }
            Act::Out { .. } | Act::Over => {}
        }
    }

    fn finish(&mut self, act: &Act) {
        let v = &mut self.view;
        match act {
            Act::Deal { small_seat, big_seat, small, big, .. } => {
                v.dealt = v.in_hand.iter().map(|d| if *d { 2 } else { 0 }).collect();
                for (seat, blind) in [(*small_seat, *small), (*big_seat, *big)] {
                    let put = blind.min(v.stacks[seat]);
                    v.bets[seat] = put;
                    v.stacks[seat] -= put;
                }
                v.said = vec![None; v.players()];
            }
            Act::Bet { seat, put_in, words } => {
                let me = *seat;
                // "to N" becomes a bet when nothing was in the round, a raise otherwise; all of a
                // stack is all-in.
                let words = match words.strip_prefix("to ") {
                    Some(n) if v.stacks[me] == 0 => format!("all-in {n}"),
                    Some(n) if v.bets.iter().all(|b| *b == 0) => format!("bet {n}"),
                    Some(n) => format!("raise to {n}"),
                    None if v.stacks[me] == 0 => format!("all-in {}", v.bets[me] + put_in),
                    None => words.clone(),
                };
                v.bets[me] += put_in;
                v.said[me] = Some(words);
            }
            Act::Check { seat } => v.said[*seat] = Some("check".to_owned()),
            Act::Fold { seat } => {
                v.folded[*seat] = true;
                v.said[*seat] = Some("fold".to_owned());
            }
            Act::Gather => {
                let (to_pot, back) = matched(&v.bets);
                for s in 0..v.players() {
                    v.gathered[s] += to_pot[s];
                    v.pot += to_pot[s];
                    v.stacks[s] += back[s];
                }
                v.bets = vec![0; v.players()];
                v.said = vec![None; v.players()];
            }
            Act::Board { cards } => v.board.extend(cards.iter().copied()),
            Act::Show { seats } => {
                for s in seats {
                    v.up[*s] = true;
                }
            }
            Act::Award { ended, .. } => {
                if ended.by_fold {
                    // The pot as shown: any bet nobody matched went back to its stack already.
                    if let Some(w) = ended.pots.first().and_then(|p| p.winners.first()) {
                        v.stacks[*w] += v.pot;
                    }
                } else {
                    for pot in &ended.pots {
                        let share = pot.amount / pot.winners.len().max(1) as u32;
                        for w in &pot.winners {
                            v.stacks[*w] += share;
                        }
                        // Odd chips to the first winner left of the button.
                        if let Some(first) = pot.winners.first() {
                            v.stacks[*first] += pot.amount - share * pot.winners.len() as u32;
                        }
                    }
                }
                v.pot = 0;
                v.gathered = vec![0; v.players()];
            }
            Act::Out { seat } => {
                v.out[*seat] = true;
                v.stacks[*seat] = 0;
            }
            Act::Over => v.over = true,
        }
    }

    /// What is in the air now, seen from `viewer`.
    pub fn flights(&self, now: f64, viewer: usize) -> Vec<Flight> {
        let Some((act, t)) = self.line.playing(now) else {
            return Vec::new();
        };
        let v = &self.view;
        let n = v.players();
        let mut out = Vec::new();
        match act {
            Act::Deal { button, holes, dealt, small_seat, big_seat, small, big, .. } => {
                // One card each in turn, left of the button first; the viewer's turn over as they land.
                let order = deal_order(*button, dealt);
                let m = order.len().max(1) as f32;
                let fly = (0.3 * pace::DEAL / act.seconds()).clamp(0.12, 0.3);
                let gap = ((0.72 - 0.12 - fly) / (m - 1.0).max(1.0)).max(0.0);
                for (k, (seat, i)) in order.iter().enumerate() {
                    let start = 0.12 + k as f32 * gap;
                    if t < start {
                        continue;
                    }
                    let local = ((t - start) / fly).clamp(0.0, 1.0);
                    let mine = *seat == viewer;
                    let (to, lean, scale) = layout::hole(*seat, viewer, n, *i, false);
                    out.push(Flight::Card {
                        card: mine.then_some(holes[*seat][*i]),
                        from: layout::DECK,
                        to,
                        t: carry(local),
                        lift: hop(carry(local)),
                        turn: mine.then_some(((local - 0.55) / 0.45).clamp(0.0, 1.0)),
                        fade: 1.0,
                        scale: layout::SMALL + (scale - layout::SMALL) * carry(local),
                        lean: lean * carry(local),
                    });
                }
                // The blinds go in at the end.
                if t > 0.72 {
                    let local = ((t - 0.72) / 0.28).clamp(0.0, 1.0);
                    for (seat, blind) in [(*small_seat, *small), (*big_seat, *big)] {
                        out.push(Flight::Chips {
                            amount: blind.min(v.stacks[seat]),
                            from: layout::purse(seat, viewer, n),
                            to: layout::bet(seat, viewer, n),
                            t: carry(local),
                        });
                    }
                }
            }
            Act::Bet { seat, put_in, .. } => out.push(Flight::Chips {
                amount: *put_in,
                from: layout::purse(*seat, viewer, n),
                to: layout::bet(*seat, viewer, n),
                t: carry(t),
            }),
            Act::Fold { seat } => {
                for i in 0..2 {
                    let (from, lean, scale) = layout::hole(*seat, viewer, n, i, false);
                    out.push(Flight::Card {
                        card: if *seat == viewer { v.holes.get(*seat).map(|h| h[i]) } else { None },
                        from,
                        to: (layout::DECK.0 + (i as f32 - 0.5) * 0.3, layout::DECK.1),
                        t: carry(t),
                        lift: 0.0,
                        turn: None,
                        fade: 1.0 - smooth(((t - 0.5) / 0.5).clamp(0.0, 1.0)),
                        scale,
                        lean: lean * (1.0 - carry(t)),
                    });
                }
            }
            Act::Gather => {
                let (to_pot, back) = matched(&v.bets);
                for seat in 0..n {
                    let from = layout::bet(seat, viewer, n);
                    if to_pot[seat] > 0 {
                        out.push(Flight::Chips { amount: to_pot[seat], from, to: layout::POT, t: carry(t) });
                    }
                    if back[seat] > 0 {
                        out.push(Flight::Chips { amount: back[seat], from, to: layout::purse(seat, viewer, n), t: carry(t) });
                    }
                }
            }
            Act::Board { cards } => {
                let count = cards.len();
                for (k, c) in cards.iter().enumerate() {
                    let start = k as f32 * 0.25;
                    if t < start {
                        continue;
                    }
                    let local = ((t - start) / (1.0 - 0.25 * (count as f32 - 1.0)).max(0.4)).clamp(0.0, 1.0);
                    out.push(Flight::Card {
                        card: Some(*c),
                        from: layout::DECK,
                        to: layout::board(v.board.len() + k),
                        t: carry(local),
                        lift: hop(carry(local)) * 0.6,
                        turn: Some(((local - 0.5) / 0.5).clamp(0.0, 1.0)),
                        fade: 1.0,
                        scale: layout::SMALL + (layout::BOARD - layout::SMALL) * carry(local),
                        lean: 0.0,
                    });
                }
            }
            Act::Show { seats } => {
                // The cards still in turn over where they lie, and grow a little to be read.
                for seat in seats {
                    let Some(holes) = v.holes.get(*seat) else { continue };
                    for (i, card) in holes.iter().enumerate() {
                        let (from, lean, small) = layout::hole(*seat, viewer, n, i, false);
                        let (to, _, large) = layout::hole(*seat, viewer, n, i, true);
                        out.push(Flight::Card {
                            card: Some(*card),
                            from,
                            to,
                            t: smooth(t),
                            lift: hop(t) * 0.3,
                            turn: Some(smooth(t)),
                            fade: 1.0,
                            scale: small + (large - small) * smooth(t),
                            lean,
                        });
                    }
                }
            }
            Act::Award { ended, .. } => {
                let local = (t / 0.35).clamp(0.0, 1.0);
                if ended.by_fold {
                    if let Some(w) = ended.pots.first().and_then(|p| p.winners.first()) {
                        out.push(Flight::Chips { amount: v.pot, from: layout::POT, to: layout::purse(*w, viewer, n), t: carry(local) });
                    }
                } else {
                    for pot in &ended.pots {
                        let share = pot.amount / pot.winners.len().max(1) as u32;
                        for w in &pot.winners {
                            out.push(Flight::Chips { amount: share, from: layout::POT, to: layout::purse(*w, viewer, n), t: carry(local) });
                        }
                    }
                }
            }
            Act::Check { .. } | Act::Out { .. } | Act::Over => {}
        }
        out
    }

    /// How many of each seat's cards are drawn at rest now (the rest are in the air or gone).
    pub fn resting_holes(&self, now: f64) -> Vec<u8> {
        let mut dealt = self.view.dealt.clone();
        for (s, d) in dealt.iter_mut().enumerate() {
            if self.view.folded.get(s).copied().unwrap_or(false) {
                *d = 0;
            }
        }
        match self.line.playing(now) {
            Some((Act::Deal { .. }, _)) => vec![0; dealt.len()],
            Some((Act::Fold { seat }, _)) => {
                if let Some(d) = dealt.get_mut(*seat) {
                    *d = 0;
                }
                dealt
            }
            Some((Act::Show { seats }, _)) => {
                for s in seats {
                    if let Some(d) = dealt.get_mut(*s) {
                        *d = 0;
                    }
                }
                dealt
            }
            _ => dealt,
        }
    }

    /// Whether the pot or the bets are in the air (then they are not drawn at rest).
    pub fn moving_money(&self, now: f64) -> (bool, bool) {
        match self.line.playing(now) {
            Some((Act::Gather, _)) => (false, true),
            Some((Act::Award { .. }, _)) => (true, false),
            _ => (false, false),
        }
    }

    /// The seat whose action is being shown now, if any.
    pub fn acting(&self, now: f64) -> Option<usize> {
        match self.line.playing(now) {
            Some((Act::Bet { seat, .. } | Act::Check { seat } | Act::Fold { seat }, _)) => Some(*seat),
            _ => None,
        }
    }
}

/// An amount with its thousands set apart: "1,240".
pub fn grouped(amount: u32) -> String {
    let digits = amount.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use poker_core::Settings;

    /// Plays whole matches of `players` with picks from a seed, showing everything, and checks
    /// the shown chips end where the game's do.
    fn shown_match(players: usize, seed: u64) {
        let settings = Settings { stack: 400, small: 10, double_every: 3 };
        let mut game = Ring::new(settings, players, seed);
        let viewer = 0;
        let names: Vec<String> = (0..players).map(|s| if s == 0 { "You".to_owned() } else { format!("Model {s}") }).collect();
        let mut shown = Shown::new();
        shown.restart(vec![settings.stack; players]);
        let hand = game.hand();
        let dealt = RingHappening::Dealt { hand: 1, button: hand.button, small_seat: hand.small_seat, big_seat: hand.big_seat, small: hand.small, big: hand.big };
        shown.hear(&dealt, &game, viewer, &names, 1.0);
        let mut now = 0.0;
        let mut x = seed.wrapping_mul(2654435761) | 1;
        let mut steps = 0;
        while !game.is_over() {
            steps += 1;
            assert!(steps < 20_000);
            if game.hand().ended.is_some() {
                for h in game.next_hand() {
                    shown.hear(&h, &game, viewer, &names, 1.0);
                }
                continue;
            }
            let legal = game.legal();
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let action = match x % 5 {
                0 if legal.fold => Action::Fold,
                1 if legal.raise.is_some() => Action::To(legal.raise.unwrap().1),
                _ if legal.check => Action::Check,
                _ => Action::Call,
            };
            let seat = game.hand().to_act;
            for h in game.act(seat, action).unwrap() {
                shown.hear(&h, &game, viewer, &names, 1.0);
            }
            for _ in 0..30 {
                shown.advance(now);
                now += 1.0 / 30.0;
            }
        }
        for _ in 0..40_000 {
            shown.advance(now);
            now += 1.0 / 30.0;
            if shown.is_idle() {
                break;
            }
        }
        assert!(shown.is_idle());
        assert_eq!(shown.view.stacks, game.stacks, "{players} players, seed {seed}: the chips shown are the game's");
        assert!(shown.view.over);
    }

    #[test]
    fn whole_matches_are_shown_and_end_where_the_game_does() {
        for (players, seed) in [(2, 31), (3, 4), (4, 9), (6, 2)] {
            shown_match(players, seed);
        }
    }

    #[test]
    fn amounts_are_grouped_by_thousands() {
        assert_eq!(grouped(40), "40");
        assert_eq!(grouped(1240), "1,240");
        assert_eq!(grouped(1_000_000), "1,000,000");
    }
}
