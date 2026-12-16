//! No-limit Texas hold'em at a table of two to six, everyone for himself. The seats are
//! numbered clockwise. The button moves one seat to the left each hand, over seats with chips.
//! With three or more in a hand the two seats after the button post the small and the big
//! blind, and the seat after the big blind acts first before the flop; heads-up the button posts
//! the small blind and acts first, as in `Match`. After the flop the first seat still in left of
//! the button acts first. A bet that nobody can match is given back; at the showdown each pot,
//! the main one and any side pots made by an all-in for less, goes to the best hand among those
//! who paid into it, a tie splitting it with any odd chip to the first winner left of the
//! button. A player with no chips leaves the table; the last one holding chips wins. Two players
//! play exactly as `Match`.

use crate::cards::{Card, Value, best, shuffled};
use crate::table::{ActError, Action, Legal, Settings, Street};

/// One pot at the end of a hand and who took it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PotWon {
    pub amount: u32,
    /// Its winners, the first left of the button first (more than one is a split).
    pub winners: Vec<usize>,
}

/// How a hand at the table ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RingEnded {
    /// The main pot first, then the side pots.
    pub pots: Vec<PotWon>,
    /// Won because everyone else folded: no cards shown.
    pub by_fold: bool,
    /// At a showdown: each seat still in and its best hand.
    pub shown: Vec<(usize, Value, [Card; 5])>,
}

/// Something that happened at the table, in order, for the window to show.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RingHappening {
    Dealt { hand: u32, button: usize, small_seat: usize, big_seat: usize, small: u32, big: u32 },
    Acted { seat: usize, action: Action, put_in: u32 },
    Board { street: Street, cards: Vec<Card> },
    Won(RingEnded),
    /// A seat with no chips left the table.
    Out { seat: usize },
    MatchOver { winner: usize },
}

/// One hand at the table.
#[derive(Clone, Debug)]
pub struct RingHand {
    pub number: u32,
    pub button: usize,
    pub small_seat: usize,
    pub big_seat: usize,
    pub small: u32,
    pub big: u32,
    /// Each seat's two cards (a seat not dealt in keeps a placeholder; see `dealt`).
    pub holes: Vec<[Card; 2]>,
    /// The seats dealt into this hand.
    pub dealt: Vec<bool>,
    pub folded: Vec<bool>,
    pub board: Vec<Card>,
    pub street: Street,
    /// Chips from the rounds already over.
    pub pot: u32,
    /// This round's bets.
    pub bets: Vec<u32>,
    /// Everything each seat put in this hand, this round's bet included.
    pub put: Vec<u32>,
    pub to_act: usize,
    last_raise: u32,
    acted: Vec<bool>,
    deck: Vec<Card>,
    pub ended: Option<RingEnded>,
    /// Every action: its street, the seat, the action, the chips it put in.
    pub actions: Vec<(Street, usize, Action, u32)>,
}

impl RingHand {
    pub fn total_pot(&self) -> u32 {
        self.pot + self.bets.iter().sum::<u32>()
    }
}

#[derive(Clone, Debug)]
pub struct Ring {
    pub settings: Settings,
    seed: u64,
    pub stacks: Vec<u32>,
    hand: RingHand,
    /// The hands played to their end, the one under way not among them.
    pub history: Vec<RingHand>,
    /// The seats that left the table, in the order they went.
    pub out: Vec<usize>,
    pub winner: Option<usize>,
    /// A seat that gave up the match.
    pub resigned: Option<usize>,
}

impl Ring {
    /// A match for `players` (2 to 6) with equal stacks; seat 0 on the button for the first hand.
    pub fn new(settings: Settings, players: usize, seed: u64) -> Ring {
        Ring::with_stacks(settings, vec![settings.stack; players.clamp(2, 6)], seed)
    }

    /// A match with these stacks (for tests and for a table set up by hand).
    pub fn with_stacks(settings: Settings, stacks: Vec<u32>, seed: u64) -> Ring {
        let n = stacks.len();
        let mut r = Ring { settings, seed, stacks, hand: Ring::empty_hand(n), history: Vec::new(), out: Vec::new(), winner: None, resigned: None };
        r.deal(1, 0, &mut Vec::new());
        r
    }

    fn empty_hand(n: usize) -> RingHand {
        RingHand {
            number: 0,
            button: 0,
            small_seat: 0,
            big_seat: 0,
            small: 0,
            big: 0,
            holes: vec![[shuffled(0)[0]; 2]; n],
            dealt: vec![false; n],
            folded: vec![false; n],
            board: Vec::new(),
            street: Street::Preflop,
            pot: 0,
            bets: vec![0; n],
            put: vec![0; n],
            to_act: 0,
            last_raise: 0,
            acted: vec![false; n],
            deck: Vec::new(),
            ended: None,
            actions: Vec::new(),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn players(&self) -> usize {
        self.stacks.len()
    }

    pub fn hand(&self) -> &RingHand {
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

    /// The next seat after `from`, clockwise, that holds chips.
    pub fn next_with_chips(&self, from: usize) -> usize {
        let n = self.players();
        (1..=n).map(|k| (from + k) % n).find(|s| self.stacks[*s] > 0).unwrap_or(from)
    }

    fn deal(&mut self, number: u32, button: usize, out: &mut Vec<RingHappening>) {
        let n = self.players();
        let mut deck = shuffled(self.seed.wrapping_add(u64::from(number).wrapping_mul(0x2545_F491_4F6C_DD1D)));
        let (small, big) = self.blinds(number);
        let dealt: Vec<bool> = self.stacks.iter().map(|s| *s > 0).collect();
        let count = dealt.iter().filter(|d| **d).count();
        // The order of the deal: the seat left of the button first, the button last.
        let order: Vec<usize> = (1..=n).map(|k| (button + k) % n).filter(|s| dealt[*s]).collect();
        let mut holes = vec![[shuffled(0)[0]; 2]; n];
        let firsts: Vec<Card> = order.iter().map(|_| deck.pop().expect("cards")).collect();
        let seconds: Vec<Card> = order.iter().map(|_| deck.pop().expect("cards")).collect();
        for (i, seat) in order.iter().enumerate() {
            holes[*seat] = [firsts[i], seconds[i]];
        }
        // Heads-up the button posts the small blind; otherwise the two seats after it.
        let small_seat = if count == 2 { button } else { self.next_with_chips(button) };
        let big_seat = self.next_with_chips(small_seat);
        let mut bets = vec![0u32; n];
        bets[small_seat] = small.min(self.stacks[small_seat]);
        bets[big_seat] = big.min(self.stacks[big_seat]);
        self.stacks[small_seat] -= bets[small_seat];
        self.stacks[big_seat] -= bets[big_seat];
        self.hand = RingHand {
            number,
            button,
            small_seat,
            big_seat,
            small,
            big,
            holes,
            dealt: dealt.clone(),
            folded: dealt.iter().map(|d| !d).collect(),
            board: Vec::new(),
            street: Street::Preflop,
            pot: 0,
            put: bets.clone(),
            bets,
            to_act: self.next_with_chips(big_seat),
            last_raise: big,
            acted: vec![false; n],
            deck,
            ended: None,
            actions: Vec::new(),
        };
        out.push(RingHappening::Dealt { hand: number, button, small_seat, big_seat, small, big });
        // A blind that put someone all-in may leave nothing to decide.
        self.settle(out);
    }

    fn high(&self) -> u32 {
        self.hand.bets.iter().copied().max().unwrap_or(0)
    }

    /// Still in the hand: dealt in and not folded.
    fn live(&self, seat: usize) -> bool {
        self.hand.dealt[seat] && !self.hand.folded[seat]
    }

    /// What the seat to act may do now.
    pub fn legal(&self) -> Legal {
        let h = &self.hand;
        let me = h.to_act;
        let high = self.high();
        let to_call = high - h.bets[me];
        let stack = self.stacks[me];
        let most = h.bets[me] + stack;
        let others_bet = (0..self.players()).any(|s| s != me && self.live(s) && self.stacks[s] > 0);
        let can_raise = stack > to_call && others_bet;
        let least = if to_call == 0 { h.big.min(most) } else { (high + h.last_raise.max(h.big)).min(most) };
        Legal {
            fold: to_call > 0,
            check: to_call == 0,
            call: (to_call > 0).then(|| to_call.min(stack)),
            raise: can_raise.then_some((least, most)),
            is_bet: high == 0,
        }
    }

    /// A seat acts.
    pub fn act(&mut self, seat: usize, action: Action) -> Result<Vec<RingHappening>, ActError> {
        if self.is_over() {
            return Err(ActError::MatchOver);
        }
        if self.hand.ended.is_some() || seat != self.hand.to_act {
            return Err(ActError::NotYourTurn);
        }
        let legal = self.legal();
        let mut out = Vec::new();
        let put_in;
        match action {
            Action::Fold => {
                if !legal.fold {
                    return Err(ActError::NotNow("there is nothing to call: check instead of folding".to_owned()));
                }
                self.hand.folded[seat] = true;
                self.hand.actions.push((self.hand.street, seat, action, 0));
                out.push(RingHappening::Acted { seat, action, put_in: 0 });
                let left: Vec<usize> = (0..self.players()).filter(|s| self.live(*s)).collect();
                if let [last] = left.as_slice() {
                    let pot = self.hand.total_pot();
                    let ended = RingEnded { pots: vec![PotWon { amount: pot, winners: vec![*last] }], by_fold: true, shown: Vec::new() };
                    self.finish(ended, &mut out);
                    return Ok(out);
                }
                self.hand.to_act = (seat + 1) % self.players();
                self.settle(&mut out);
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
                    return Err(ActError::NotNow(if legal.call.is_some() && self.stacks[seat] > legal.call.unwrap_or(0) {
                        "everyone else is all-in: you may only call or fold".to_owned()
                    } else {
                        "you have only enough to call".to_owned()
                    }));
                };
                if total < least || total > most {
                    return Err(ActError::Amount { least, most });
                }
                put_in = total - self.hand.bets[seat];
                let high = self.high();
                // A full raise sets the next raise's size; an all-in short of one does not.
                if total - high >= self.hand.last_raise.max(self.hand.big) || high == 0 {
                    self.hand.last_raise = (total - high).max(self.hand.big);
                }
                self.hand.acted.iter_mut().for_each(|a| *a = false);
            }
        }
        self.stacks[seat] -= put_in;
        self.hand.bets[seat] += put_in;
        self.hand.put[seat] += put_in;
        self.hand.acted[seat] = true;
        self.hand.actions.push((self.hand.street, seat, action, put_in));
        out.push(RingHappening::Acted { seat, action, put_in });
        self.hand.to_act = (seat + 1) % self.players();
        self.settle(&mut out);
        Ok(out)
    }

    /// Whether a seat still has something to decide this round.
    fn needs(&self, seat: usize) -> bool {
        self.live(seat) && self.stacks[seat] > 0 && (!self.hand.acted[seat] || self.hand.bets[seat] < self.high())
    }

    /// Moves the hand on when a round is over: the next round, the showdown, or the end.
    fn settle(&mut self, out: &mut Vec<RingHappening>) {
        let n = self.players();
        loop {
            if self.hand.ended.is_some() {
                return;
            }
            if (0..n).any(|s| self.needs(s)) {
                if !self.needs(self.hand.to_act) {
                    let from = self.hand.to_act;
                    self.hand.to_act = (0..n).map(|k| (from + k) % n).find(|s| self.needs(*s)).expect("someone needs");
                }
                return;
            }
            // The round is over. The part of the top bet nobody matched goes back.
            let mut order: Vec<(u32, usize)> = self.hand.bets.iter().copied().enumerate().map(|(s, b)| (b, s)).collect();
            order.sort_by(|a, b| b.cmp(a));
            if let [(top, seat), (second, _), ..] = order.as_slice()
                && top > second
            {
                let excess = top - second;
                self.hand.bets[*seat] -= excess;
                self.hand.put[*seat] -= excess;
                self.stacks[*seat] += excess;
            }
            self.hand.pot += self.hand.bets.iter().sum::<u32>();
            self.hand.bets.iter_mut().for_each(|b| *b = 0);
            self.hand.acted.iter_mut().for_each(|a| *a = false);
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
            let button = self.hand.button;
            self.hand.to_act = (1..=n).map(|k| (button + k) % n).find(|s| self.live(*s)).unwrap_or(button);
            out.push(RingHappening::Board { street: next, cards });
            // With at most one player left who can bet, the rest is dealt out with no betting.
            if (0..n).filter(|s| self.live(*s) && self.stacks[*s] > 0).count() <= 1 {
                self.hand.acted.iter_mut().for_each(|a| *a = true);
            }
        }
    }

    fn showdown(&mut self, out: &mut Vec<RingHappening>) {
        let n = self.players();
        let button = self.hand.button;
        let shown: Vec<(usize, Value, [Card; 5])> = (1..=n)
            .map(|k| (button + k) % n)
            .filter(|s| self.live(*s))
            .map(|s| {
                let mut cards = self.hand.holes[s].to_vec();
                cards.extend(self.hand.board.iter().copied());
                let (value, five) = best(&cards);
                (s, value, five)
            })
            .collect();
        // Pots by the levels the players still in put in: each pot is open to those who paid
        // up to its level.
        let mut levels: Vec<u32> = shown.iter().map(|(s, _, _)| self.hand.put[*s]).collect();
        levels.sort_unstable();
        levels.dedup();
        let mut pots = Vec::new();
        let mut below = 0;
        for (i, level) in levels.iter().copied().enumerate() {
            let mut amount: u32 = self.hand.put.iter().map(|p| (*p).min(level) - (*p).min(below)).sum();
            if i + 1 == levels.len() {
                // Anything above the last level (chips of those who folded) goes in the last pot.
                amount += self.hand.put.iter().map(|p| p.saturating_sub(level)).sum::<u32>();
            }
            let open: Vec<&(usize, Value, [Card; 5])> = shown.iter().filter(|(s, _, _)| self.hand.put[*s] >= level).collect();
            let top = open.iter().map(|(_, v, _)| *v).max().expect("someone is in");
            let winners: Vec<usize> = open.iter().filter(|(_, v, _)| *v == top).map(|(s, _, _)| *s).collect();
            if amount > 0 {
                pots.push(PotWon { amount, winners });
            }
            below = level;
        }
        self.finish(RingEnded { pots, by_fold: false, shown }, out);
    }

    fn finish(&mut self, ended: RingEnded, out: &mut Vec<RingHappening>) {
        for pot in &ended.pots {
            let share = pot.amount / pot.winners.len() as u32;
            for w in &pot.winners {
                self.stacks[*w] += share;
            }
            // Odd chips to the first winner left of the button.
            self.stacks[pot.winners[0]] += pot.amount - share * pot.winners.len() as u32;
        }
        self.hand.pot = 0;
        self.hand.bets.iter_mut().for_each(|b| *b = 0);
        self.hand.ended = Some(ended.clone());
        out.push(RingHappening::Won(ended));
        let n = self.players();
        let button = self.hand.button;
        for seat in (1..=n).map(|k| (button + k) % n) {
            if self.hand.dealt[seat] && self.stacks[seat] == 0 && !self.out.contains(&seat) {
                self.out.push(seat);
                out.push(RingHappening::Out { seat });
            }
        }
        let left: Vec<usize> = (0..n).filter(|s| self.stacks[*s] > 0).collect();
        if let [winner] = left.as_slice() {
            self.winner = Some(*winner);
            out.push(RingHappening::MatchOver { winner: *winner });
        }
    }

    /// Deals the next hand once the last is over. The button moves one seat to the left.
    pub fn next_hand(&mut self) -> Vec<RingHappening> {
        let mut out = Vec::new();
        if self.is_over() || self.hand.ended.is_none() {
            return out;
        }
        let n = self.players();
        let done = std::mem::replace(&mut self.hand, Ring::empty_hand(n));
        let (number, button) = (done.number + 1, self.next_with_chips(done.button));
        self.history.push(done);
        self.deal(number, button, &mut out);
        out
    }

    /// A seat gives up the match: it leaves the table with nothing, and the rest play on; with
    /// one left, that one wins.
    pub fn resign(&mut self, seat: usize) -> bool {
        self.give_up(seat).is_some()
    }

    /// A seat gives up the match, as `resign`, and what that did at the table: a hand it is still
    /// in is folded (what it put in stays in the pot, and the hand plays on or ends), then it
    /// leaves with nothing. `None` when it cannot resign (the match is over, or it left already).
    pub fn give_up(&mut self, seat: usize) -> Option<Vec<RingHappening>> {
        if self.is_over() || seat >= self.players() || self.out.contains(&seat) {
            return None;
        }
        self.resigned = Some(seat);
        let mut out = Vec::new();
        let in_play = self.hand.ended.is_none() && self.live(seat);
        self.stacks[seat] = 0;
        if in_play {
            self.hand.folded[seat] = true;
            self.hand.actions.push((self.hand.street, seat, Action::Fold, 0));
            out.push(RingHappening::Acted { seat, action: Action::Fold, put_in: 0 });
            let left: Vec<usize> = (0..self.players()).filter(|s| self.live(*s)).collect();
            if let [last] = left.as_slice() {
                let pot = self.hand.total_pot();
                let ended = RingEnded { pots: vec![PotWon { amount: pot, winners: vec![*last] }], by_fold: true, shown: Vec::new() };
                self.finish(ended, &mut out);
            } else {
                self.settle(&mut out);
            }
        }
        if !self.out.contains(&seat) {
            self.out.push(seat);
            out.push(RingHappening::Out { seat });
        }
        // Between hands the last one holding chips wins now; in a hand, at its end.
        if self.winner.is_none() && self.hand.ended.is_some() {
            let left: Vec<usize> = (0..self.players()).filter(|s| self.stacks[*s] > 0).collect();
            if let [winner] = left.as_slice() {
                self.winner = Some(*winner);
                out.push(RingHappening::MatchOver { winner: *winner });
            }
        }
        Some(out)
    }

    /// Reads an action as written, as `Match::read` does.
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
