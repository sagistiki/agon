//! The table: the match, each hand, its betting rounds, and how it ends.

use std::fmt;

use crate::cards::{Card, Value, best, shuffled};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    One = 0,
    Two = 1,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::One => Side::Two,
            Side::Two => Side::One,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::One => "one",
            Side::Two => "two",
        }
    }
}

/// A seat at a table of several (`Ring`) against a side of a heads-up match: heads-up, seat 0 is
/// side One (the first hand's button) and seat 1 side Two, as `Ring` plays `Match`.
impl PartialEq<Side> for usize {
    fn eq(&self, side: &Side) -> bool {
        *self == *side as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

impl Street {
    pub fn name(self) -> &'static str {
        match self {
            Street::Preflop => "before the flop",
            Street::Flop => "the flop",
            Street::Turn => "the turn",
            Street::River => "the river",
        }
    }
}

/// What a player does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Action {
    Fold,
    Check,
    Call,
    /// A bet or a raise, to this total for the round (all-in when it is the whole stack).
    To(u32),
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Action::Fold => write!(f, "fold"),
            Action::Check => write!(f, "check"),
            Action::Call => write!(f, "call"),
            Action::To(n) => write!(f, "raise to {n}"),
        }
    }
}

/// What the side to act may do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Legal {
    pub fold: bool,
    pub check: bool,
    /// What a call costs (less than the bet when it puts the caller all-in).
    pub call: Option<u32>,
    /// The least and the most a bet or raise may come to, for the round (the most is all-in).
    pub raise: Option<(u32, u32)>,
    /// Whether it is a bet (nothing to call) or a raise.
    pub is_bet: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ActError {
    MatchOver,
    NotYourTurn,
    Unreadable(String),
    NotNow(String),
    Amount { least: u32, most: u32 },
}

impl fmt::Display for ActError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActError::MatchOver => write!(f, "the match is over"),
            ActError::NotYourTurn => write!(f, "it is not your turn"),
            ActError::Unreadable(t) => write!(
                f,
                "'{t}' is not an action I can read: fold, check, call, bet N, raise N (N is the total for this round), or all-in"
            ),
            ActError::NotNow(why) => write!(f, "{why}"),
            ActError::Amount { least, most } => write!(f, "the amount must be from {least} to {most} (the total for this round)"),
        }
    }
}

/// How a hand ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ended {
    /// The side that won the pot, none for a split.
    pub winner: Option<Side>,
    pub pot: u32,
    /// Won because the other folded: no cards shown.
    pub by_fold: bool,
    /// At a showdown: each side's best hand.
    pub shown: Option<[(Value, [Card; 5]); 2]>,
}

/// Something that happened, in order, for the window to show.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Happening {
    /// A new hand: its number, the button, the blinds posted.
    Dealt { hand: u32, button: Side, small: u32, big: u32 },
    Acted { side: Side, action: Action, put_in: u32 },
    /// Cards turned on the board.
    Board { street: Street, cards: Vec<Card> },
    /// The hand is over.
    Won(Ended),
    MatchOver { winner: Side },
}

/// One hand.
#[derive(Clone, Debug)]
pub struct Hand {
    pub number: u32,
    pub button: Side,
    pub small: u32,
    pub big: u32,
    pub holes: [[Card; 2]; 2],
    pub board: Vec<Card>,
    pub street: Street,
    /// Chips gathered from the rounds before this one.
    pub pot: u32,
    /// Chips each has put in during this round.
    pub bets: [u32; 2],
    pub to_act: Side,
    /// The size of the last bet or raise this round, for the least raise.
    last_raise: u32,
    /// Who has acted since the last bet or raise.
    acted: [bool; 2],
    deck: Vec<Card>,
    pub ended: Option<Ended>,
    /// Every action of the hand, with the round it was made in.
    pub actions: Vec<(Street, Side, Action, u32)>,
}

impl Hand {
    pub fn total_pot(&self) -> u32 {
        self.pot + self.bets[0] + self.bets[1]
    }
}

/// How a match is played.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub stack: u32,
    pub small: u32,
    /// The blinds double every this many hands (0: never).
    pub double_every: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            stack: 1000,
            small: 10,
            double_every: 10,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Match {
    pub settings: Settings,
    seed: u64,
    pub stacks: [u32; 2],
    hand: Hand,
    /// The hands played to their end, the one under way not among them.
    pub history: Vec<Hand>,
    pub winner: Option<Side>,
    /// A side that gave up.
    pub resigned: Option<Side>,
}

impl Match {
    /// A match from a seed: equal stacks, side one on the button for the first hand.
    pub fn new(settings: Settings, seed: u64) -> Match {
        let mut m = Match {
            settings,
            seed,
            stacks: [settings.stack; 2],
            hand: Match::empty_hand(),
            history: Vec::new(),
            winner: None,
            resigned: None,
        };
        m.deal(1, Side::One, &mut Vec::new());
        m
    }

    fn empty_hand() -> Hand {
        Hand {
            number: 0,
            button: Side::One,
            small: 0,
            big: 0,
            holes: [[shuffled(0)[0]; 2]; 2],
            board: Vec::new(),
            street: Street::Preflop,
            pot: 0,
            bets: [0; 2],
            to_act: Side::One,
            last_raise: 0,
            acted: [false; 2],
            deck: Vec::new(),
            ended: None,
            actions: Vec::new(),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn hand(&self) -> &Hand {
        &self.hand
    }

    pub fn is_over(&self) -> bool {
        self.winner.is_some()
    }

    /// The blinds for a hand number.
    pub fn blinds(&self, number: u32) -> (u32, u32) {
        let doublings = (number - 1).checked_div(self.settings.double_every).unwrap_or(0);
        let small = self.settings.small << doublings.min(16);
        (small, small * 2)
    }

    fn deal(&mut self, number: u32, button: Side, out: &mut Vec<Happening>) {
        let mut deck = shuffled(self.seed.wrapping_add(u64::from(number).wrapping_mul(0x2545_F491_4F6C_DD1D)));
        let (small, big) = self.blinds(number);
        let other = button.other();
        let mut take = || deck.pop().expect("cards");
        // One card each in turn, the one off the button first, twice.
        let o1 = take();
        let b1 = take();
        let o2 = take();
        let b2 = take();
        let mut holes = [[o1, o2]; 2];
        holes[button as usize] = [b1, b2];
        holes[other as usize] = [o1, o2];
        let mut bets = [0u32; 2];
        bets[button as usize] = small.min(self.stacks[button as usize]);
        bets[other as usize] = big.min(self.stacks[other as usize]);
        self.stacks[button as usize] -= bets[button as usize];
        self.stacks[other as usize] -= bets[other as usize];
        self.hand = Hand {
            number,
            button,
            small,
            big,
            holes,
            board: Vec::new(),
            street: Street::Preflop,
            pot: 0,
            bets,
            to_act: button,
            last_raise: big,
            acted: [false; 2],
            deck,
            ended: None,
            actions: Vec::new(),
        };
        out.push(Happening::Dealt { hand: number, button, small, big });
        // A blind that put someone all-in may leave nothing to decide.
        self.settle(out);
    }

    fn all_in(&self, side: Side) -> bool {
        self.stacks[side as usize] == 0
    }

    /// What the side to act may do now.
    pub fn legal(&self) -> Legal {
        let h = &self.hand;
        let me = h.to_act as usize;
        let them = 1 - me;
        let high = h.bets[0].max(h.bets[1]);
        let to_call = high - h.bets[me];
        let stack = self.stacks[me];
        let most = h.bets[me] + stack;
        let can_raise = stack > to_call && !self.all_in(h.to_act.other());
        let least = if to_call == 0 {
            h.big.min(most)
        } else {
            (high + h.last_raise.max(h.big)).min(most)
        };
        let _ = them;
        Legal {
            fold: to_call > 0,
            check: to_call == 0,
            call: (to_call > 0).then(|| to_call.min(stack)),
            raise: can_raise.then_some((least, most)),
            is_bet: high == 0,
        }
    }

    /// A side acts.
    pub fn act(&mut self, side: Side, action: Action) -> Result<Vec<Happening>, ActError> {
        if self.is_over() {
            return Err(ActError::MatchOver);
        }
        if self.hand.ended.is_some() || side != self.hand.to_act {
            return Err(ActError::NotYourTurn);
        }
        let legal = self.legal();
        let me = side as usize;
        let mut out = Vec::new();
        let put_in;
        match action {
            Action::Fold => {
                if !legal.fold {
                    return Err(ActError::NotNow("there is nothing to call: check instead of folding".to_owned()));
                }
                put_in = 0;
                self.hand.actions.push((self.hand.street, side, action, 0));
                out.push(Happening::Acted { side, action, put_in });
                let pot = self.hand.total_pot();
                self.finish(Some(side.other()), pot, true, None, &mut out);
                return Ok(out);
            }
            Action::Check => {
                if !legal.check {
                    return Err(ActError::NotNow(format!("there is a bet of {} to call: fold, call or raise", legal.call.unwrap_or(0))));
                }
                put_in = 0;
            }
            Action::Call => {
                let Some(cost) = legal.call else {
                    return Err(ActError::NotNow("there is nothing to call: check or bet".to_owned()));
                };
                put_in = cost;
            }
            Action::To(total) => {
                let Some((least, most)) = legal.raise else {
                    return Err(ActError::NotNow(if self.all_in(side.other()) {
                        "the other side is all-in: you may only call or fold".to_owned()
                    } else {
                        "you have only enough to call".to_owned()
                    }));
                };
                if total < least || total > most {
                    return Err(ActError::Amount { least, most });
                }
                put_in = total - self.hand.bets[me];
                let high = self.hand.bets[0].max(self.hand.bets[1]);
                // A full raise reopens the betting; an all-in short of one does not set a new size.
                if total - high >= self.hand.last_raise.max(self.hand.big) || high == 0 {
                    self.hand.last_raise = (total - high).max(self.hand.big);
                }
                self.hand.acted = [false; 2];
            }
        }
        self.stacks[me] -= put_in;
        self.hand.bets[me] += put_in;
        self.hand.acted[me] = true;
        self.hand.actions.push((self.hand.street, side, action, put_in));
        out.push(Happening::Acted { side, action, put_in });
        self.hand.to_act = side.other();
        self.settle(&mut out);
        Ok(out)
    }

    /// Whether a side still has something to decide this round: it has chips, and it has
    /// not acted since the last bet or is short of the highest bet.
    fn needs(&self, side: Side) -> bool {
        let h = &self.hand;
        let high = h.bets[0].max(h.bets[1]);
        !self.all_in(side) && (!h.acted[side as usize] || h.bets[side as usize] < high)
    }

    /// Moves the hand on when a round is over: the next round, the showdown, or the end.
    fn settle(&mut self, out: &mut Vec<Happening>) {
        loop {
            if self.hand.ended.is_some() {
                return;
            }
            if self.needs(Side::One) || self.needs(Side::Two) {
                if !self.needs(self.hand.to_act) {
                    self.hand.to_act = self.hand.to_act.other();
                }
                return;
            }
            // The round is over. The part of a bet nobody could match goes back.
            let (b0, b1) = (self.hand.bets[0], self.hand.bets[1]);
            if b0 != b1 {
                let high = if b0 > b1 { 0 } else { 1 };
                let excess = b0.max(b1) - b0.min(b1);
                self.hand.bets[high] -= excess;
                self.stacks[high] += excess;
            }
            self.hand.pot += self.hand.bets[0] + self.hand.bets[1];
            self.hand.bets = [0; 2];
            self.hand.acted = [false; 2];
            self.hand.last_raise = self.hand.big;
            if self.hand.street == Street::River {
                self.showdown(out);
                return;
            }
            let next = match self.hand.street {
                Street::Preflop => Street::Flop,
                Street::Flop => Street::Turn,
                _ => Street::River,
            };
            let count = if next == Street::Flop { 3 } else { 1 };
            // A card burned, then the board's cards turned.
            self.hand.deck.pop();
            let cards: Vec<Card> = (0..count).map(|_| self.hand.deck.pop().expect("cards")).collect();
            self.hand.board.extend(cards.iter().copied());
            self.hand.street = next;
            self.hand.to_act = self.hand.button.other();
            out.push(Happening::Board { street: next, cards });
            // With someone all-in the rest is dealt out with no betting.
            if self.all_in(Side::One) || self.all_in(Side::Two) {
                self.hand.acted = [true; 2];
            }
        }
    }

    fn showdown(&mut self, out: &mut Vec<Happening>) {
        let seven = |side: Side| {
            let mut cards = self.hand.holes[side as usize].to_vec();
            cards.extend(self.hand.board.iter().copied());
            best(&cards)
        };
        let (one, two) = (seven(Side::One), seven(Side::Two));
        let winner = match one.0.cmp(&two.0) {
            std::cmp::Ordering::Greater => Some(Side::One),
            std::cmp::Ordering::Less => Some(Side::Two),
            std::cmp::Ordering::Equal => None,
        };
        let pot = self.hand.pot;
        self.finish(winner, pot, false, Some([one, two]), out);
    }

    fn finish(&mut self, winner: Option<Side>, pot: u32, by_fold: bool, shown: Option<[(Value, [Card; 5]); 2]>, out: &mut Vec<Happening>) {
        match winner {
            Some(w) => self.stacks[w as usize] += pot,
            None => {
                // A split; an odd chip goes to the one off the button.
                let half = pot / 2;
                self.stacks[0] += half;
                self.stacks[1] += half;
                let odd = self.hand.button.other();
                self.stacks[odd as usize] += pot - half * 2;
            }
        }
        self.hand.pot = 0;
        self.hand.bets = [0; 2];
        let ended = Ended { winner, pot, by_fold, shown };
        self.hand.ended = Some(ended.clone());
        out.push(Happening::Won(ended));
        if let Some(loser) = [Side::One, Side::Two].into_iter().find(|s| self.stacks[*s as usize] == 0) {
            self.winner = Some(loser.other());
            out.push(Happening::MatchOver { winner: loser.other() });
        }
    }

    /// Deals the next hand once the last is over. The button passes.
    pub fn next_hand(&mut self) -> Vec<Happening> {
        let mut out = Vec::new();
        if self.is_over() || self.hand.ended.is_none() {
            return out;
        }
        let done = std::mem::replace(&mut self.hand, Match::empty_hand());
        let (number, button) = (done.number + 1, done.button.other());
        self.history.push(done);
        self.deal(number, button, &mut out);
        out
    }

    /// A side gives up the match.
    pub fn resign(&mut self, side: Side) -> bool {
        if self.is_over() {
            return false;
        }
        self.resigned = Some(side);
        self.winner = Some(side.other());
        true
    }

    /// Reads an action as written: `fold`, `check`, `call`, `bet 60`, `raise 120`,
    /// `raise to 120`, `all-in`.
    pub fn read(&self, text: &str) -> Result<Action, ActError> {
        let t = text.trim().to_ascii_lowercase();
        let words: Vec<&str> = t.split_whitespace().filter(|w| *w != "to").collect();
        let amount = |w: Option<&&str>| w.and_then(|w| w.trim_end_matches("chips").parse::<u32>().ok());
        match words.first().copied() {
            Some("fold") => Ok(Action::Fold),
            Some("check") => Ok(Action::Check),
            Some("call") => Ok(Action::Call),
            Some("all-in" | "allin" | "shove") => self.all_in_action(),
            Some("all") if words.get(1) == Some(&"in") => self.all_in_action(),
            Some("bet" | "raise") => amount(words.get(1)).map(Action::To).ok_or_else(|| ActError::Unreadable(text.trim().to_owned())),
            _ => Err(ActError::Unreadable(text.trim().to_owned())),
        }
    }

    fn all_in_action(&self) -> Result<Action, ActError> {
        let legal = self.legal();
        match (legal.raise, legal.call) {
            (Some((_, most)), _) => Ok(Action::To(most)),
            (None, Some(_)) => Ok(Action::Call),
            _ => Err(ActError::NotNow("there is nothing to put in".to_owned())),
        }
    }
}
