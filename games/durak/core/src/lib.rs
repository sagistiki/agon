//! Durak for two, with no interface: the person and a model, the deal made by the program.
//!
//! The deck has 36 cards, six to ace. Each player gets six; the next card is turned face up
//! and laid under the talon: its suit is trump, and it is the last card drawn. The player
//! with the lowest trump attacks first. The attacker lays a card; the defender beats it with
//! a higher card of its suit or with a trump (a trump only by a higher trump), or takes.
//! The attacker may throw in more cards of any rank already on the table, never more than
//! six in a bout (five in the first) nor more unbeaten cards than the defender holds. When
//! every card is beaten and the attacker is done, the table is discarded and the defender
//! attacks next; when the defender takes, they pick up the whole table and the attacker
//! attacks again. After a bout both draw back to six from the talon, the attacker first.
//! Once the talon is empty, whoever runs out of cards is out; the one left holding cards is
//! the fool. In the transfer variant the defender, before beating anything, may pass the
//! attack back by laying a card of the same rank.
//!
//! Cards are written rank then suit: `6h`, `Td`, `As` (ranks 6 to 9, T, J, Q, K, A; suits
//! c d h s).

use std::fmt;

mod table;

pub use poker_core::{Card, Suit, rank_char, rank_name};
pub use table::{Table, TableHappening, TableOutcome};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    One,
    Two,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// Podkidnoy: the attacker throws in, the defender beats or takes.
    ThrowIn,
    /// Perevodnoy: as above, and the defender may pass the attack back with a card of its rank.
    Transfer,
}

impl Variant {
    pub fn name(self) -> &'static str {
        match self {
            Variant::ThrowIn => "throw-in",
            Variant::Transfer => "transfer",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// The attacker leads a card or throws one in.
    Attack(Card),
    /// The defender beats an attacking card.
    Beat { attack: Card, with: Card },
    /// The defender gives up the bout and will pick up the table.
    Take,
    /// The defender passes the attack back with a card of the same rank (transfer variant).
    Transfer(Card),
    /// The attacker has nothing more to throw in: the bout ends.
    Done,
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Attack(c) => write!(f, "{c}"),
            Move::Beat { attack, with } => write!(f, "{with} on {attack}"),
            Move::Take => write!(f, "take"),
            Move::Transfer(c) => write!(f, "transfer {c}"),
            Move::Done => write!(f, "done"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The side left holding cards: the fool, who loses.
    Fool(Side),
    /// Both ran out together.
    Draw,
    Resigned(Side),
}

impl Outcome {
    pub fn winner(&self) -> Option<Side> {
        match self {
            Outcome::Fool(s) | Outcome::Resigned(s) => Some(s.other()),
            Outcome::Draw => None,
        }
    }
}

/// Something that happened, in order, for the window to show.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Happening {
    Dealt { trump: Card, first: Side },
    Attacked { side: Side, card: Card },
    Beaten { side: Side, attack: Card, with: Card },
    Transferred { side: Side, card: Card },
    /// The defender said they take; the attacker may still throw in.
    Taking { side: Side },
    /// The defender picked up the table.
    Took { side: Side, cards: Vec<Card> },
    /// Every card was beaten: the table went to the discard pile.
    Discarded { cards: Vec<Card> },
    Drew { side: Side, cards: Vec<Card> },
    Over(Outcome),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MoveError {
    Over,
    NotYourTurn,
    NotInHand(Card),
    Illegal(String),
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveError::Over => write!(f, "the game is over"),
            MoveError::NotYourTurn => write!(f, "it is not your turn"),
            MoveError::NotInHand(c) => write!(f, "{c} is not in your hand"),
            MoveError::Illegal(why) => write!(f, "{why}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    pub variant: Variant,
    seed: u64,
    pub hands: [Vec<Card>; 2],
    /// The talon, its bottom first: the turned trump card is `talon[0]` while it lasts.
    pub talon: Vec<Card>,
    /// The card turned at the deal: its suit is trump for the whole game.
    pub trump: Card,
    /// This bout: each attacking card and what beat it.
    pub table: Vec<(Card, Option<Card>)>,
    pub discard: Vec<Card>,
    pub attacker: Side,
    /// The defender has said they take.
    pub taking: bool,
    /// Bouts finished so far.
    pub bouts: u32,
    /// Every move, in order, and whether the table made it (a done when nothing could be added).
    pub moves: Vec<(Side, Move, bool)>,
    pub outcome: Option<Outcome>,
    /// The hands as dealt, for the record.
    pub dealt: [Vec<Card>; 2],
}

/// The 36 cards, six to ace, shuffled from a seed.
pub fn deck(seed: u64) -> Vec<Card> {
    poker_core::shuffled(seed).into_iter().filter(|c| c.rank >= 6).collect()
}

/// Sorts a hand: by suit with trumps last, low to high.
pub fn sort_hand(hand: &mut [Card], trump: Suit) {
    hand.sort_by_key(|c| (c.suit == trump, c.suit, c.rank));
}

impl Game {
    pub fn new(variant: Variant, seed: u64) -> (Game, Vec<Happening>) {
        let mut cards = deck(seed);
        let mut hands = [Vec::new(), Vec::new()];
        for i in 0..12 {
            hands[i % 2].push(cards.pop().expect("36 cards"));
        }
        let trump = cards.pop().expect("a trump");
        let mut talon = vec![trump];
        talon.extend(cards.into_iter().rev());
        // Talon: bottom is the trump, then the rest, the top last.
        talon[1..].reverse();
        let lowest = |h: &Vec<Card>| h.iter().filter(|c| c.suit == trump.suit).map(|c| c.rank).min();
        let first = match (lowest(&hands[0]), lowest(&hands[1])) {
            (Some(a), Some(b)) if b < a => Side::Two,
            (None, Some(_)) => Side::Two,
            _ => Side::One,
        };
        for h in &mut hands {
            sort_hand(h, trump.suit);
        }
        let game = Game {
            variant,
            seed,
            dealt: hands.clone(),
            hands,
            talon,
            trump,
            table: Vec::new(),
            discard: Vec::new(),
            attacker: first,
            taking: false,
            bouts: 0,
            moves: Vec::new(),
            outcome: None,
        };
        (game, vec![Happening::Dealt { trump, first }])
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn trump_suit(&self) -> Suit {
        self.trump.suit
    }

    pub fn defender(&self) -> Side {
        self.attacker.other()
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// Whose move it is, if anyone's.
    pub fn to_move(&self) -> Option<Side> {
        if self.is_over() {
            return None;
        }
        let open = self.table.iter().any(|(_, b)| b.is_none());
        if self.table.is_empty() || self.taking || !open {
            Some(self.attacker)
        } else {
            Some(self.defender())
        }
    }

    /// Whether `with` beats `attack`.
    pub fn beats(&self, with: Card, attack: Card) -> bool {
        let trump = self.trump.suit;
        (with.suit == attack.suit && with.rank > attack.rank) || (with.suit == trump && attack.suit != trump)
    }

    fn limit(&self) -> usize {
        if self.bouts == 0 { 5 } else { 6 }
    }

    /// The cards the attacker may lay now.
    pub fn attacks(&self) -> Vec<Card> {
        if self.to_move() != Some(self.attacker) {
            return Vec::new();
        }
        let hand = &self.hands[self.attacker as usize];
        if self.table.is_empty() {
            return hand.clone();
        }
        let unbeaten = self.table.iter().filter(|(_, b)| b.is_none()).count();
        let defender_holds = self.hands[self.defender() as usize].len();
        if self.table.len() >= self.limit() || unbeaten >= defender_holds {
            return Vec::new();
        }
        let ranks: Vec<u8> = self.table.iter().flat_map(|(a, b)| std::iter::once(a.rank).chain(b.map(|c| c.rank))).collect();
        hand.iter().copied().filter(|c| ranks.contains(&c.rank)).collect()
    }

    /// The defender's cards that beat `attack`.
    pub fn beaters(&self, attack: Card) -> Vec<Card> {
        self.hands[self.defender() as usize].iter().copied().filter(|c| self.beats(*c, attack)).collect()
    }

    /// The cards the defender may pass the attack back with (transfer variant).
    pub fn transfers(&self) -> Vec<Card> {
        if self.variant != Variant::Transfer || self.to_move() != Some(self.defender()) || self.taking {
            return Vec::new();
        }
        if self.table.iter().any(|(_, b)| b.is_some()) {
            return Vec::new();
        }
        let rank = self.table[0].0.rank;
        if self.table.iter().any(|(a, _)| a.rank != rank) {
            return Vec::new();
        }
        // The one it passes to must be able to hold every card laid.
        if self.hands[self.attacker as usize].len() < self.table.len() + 1 || self.table.len() + 1 > self.limit() {
            return Vec::new();
        }
        self.hands[self.defender() as usize].iter().copied().filter(|c| c.rank == rank).collect()
    }

    /// Every move the side to move may make.
    pub fn legal(&self) -> Vec<Move> {
        let Some(side) = self.to_move() else { return Vec::new() };
        let mut out = Vec::new();
        if side == self.attacker {
            out.extend(self.attacks().into_iter().map(Move::Attack));
            if !self.table.is_empty() {
                out.push(Move::Done);
            }
        } else {
            for (attack, beaten) in &self.table {
                if beaten.is_none() {
                    out.extend(self.beaters(*attack).into_iter().map(|with| Move::Beat { attack: *attack, with }));
                }
            }
            out.extend(self.transfers().into_iter().map(Move::Transfer));
            out.push(Move::Take);
        }
        out
    }

    fn take_from_hand(&mut self, side: Side, card: Card) -> Result<(), MoveError> {
        let hand = &mut self.hands[side as usize];
        let i = hand.iter().position(|c| *c == card).ok_or(MoveError::NotInHand(card))?;
        hand.remove(i);
        Ok(())
    }

    /// Makes a move for `side`.
    pub fn play(&mut self, side: Side, mv: Move) -> Result<Vec<Happening>, MoveError> {
        if self.is_over() {
            return Err(MoveError::Over);
        }
        if self.to_move() != Some(side) {
            return Err(MoveError::NotYourTurn);
        }
        let mut out = Vec::new();
        match mv {
            Move::Attack(card) => {
                if side != self.attacker {
                    return Err(MoveError::Illegal("you are defending: beat a card, or take".to_owned()));
                }
                if !self.hands[side as usize].contains(&card) {
                    return Err(MoveError::NotInHand(card));
                }
                if !self.attacks().contains(&card) {
                    return Err(MoveError::Illegal(if self.table.is_empty() {
                        "you may lead any card".to_owned()
                    } else if self.attacks().is_empty() {
                        "nothing more may be thrown in now: say done".to_owned()
                    } else {
                        format!("{card} may not be thrown in: only ranks already on the table")
                    }));
                }
                self.take_from_hand(side, card)?;
                self.table.push((card, None));
                out.push(Happening::Attacked { side, card });
            }
            Move::Beat { attack, with } => {
                if side == self.attacker {
                    return Err(MoveError::Illegal("you are attacking".to_owned()));
                }
                if !self.hands[side as usize].contains(&with) {
                    return Err(MoveError::NotInHand(with));
                }
                let Some(slot) = self.table.iter().position(|(a, b)| *a == attack && b.is_none()) else {
                    return Err(MoveError::Illegal(format!("{attack} is not an unbeaten card on the table")));
                };
                if !self.beats(with, attack) {
                    return Err(MoveError::Illegal(format!(
                        "{with} does not beat {attack}: a higher {} or a trump ({})",
                        attack.suit.name().trim_end_matches('s'),
                        self.trump.suit.name()
                    )));
                }
                self.take_from_hand(side, with)?;
                self.table[slot].1 = Some(with);
                out.push(Happening::Beaten { side, attack, with });
            }
            Move::Take => {
                if side == self.attacker {
                    return Err(MoveError::Illegal("you are attacking".to_owned()));
                }
                self.taking = true;
                out.push(Happening::Taking { side });
            }
            Move::Transfer(card) => {
                if !self.transfers().contains(&card) {
                    return Err(MoveError::Illegal(if self.variant != Variant::Transfer {
                        "this game is played without transfers".to_owned()
                    } else {
                        format!("{card} may not pass the attack now")
                    }));
                }
                self.take_from_hand(side, card)?;
                self.table.push((card, None));
                self.attacker = side;
                out.push(Happening::Transferred { side, card });
            }
            Move::Done => {
                if side != self.attacker || self.table.is_empty() {
                    return Err(MoveError::Illegal("lead a card first".to_owned()));
                }
                self.moves.push((side, mv, false));
                self.end_bout(&mut out);
                self.settle(&mut out);
                return Ok(out);
            }
        }
        self.moves.push((side, mv, false));
        self.settle(&mut out);
        Ok(out)
    }

    /// Ends the bout by itself when the attacker could only say done.
    fn settle(&mut self, out: &mut Vec<Happening>) {
        while !self.is_over() && self.to_move() == Some(self.attacker) && !self.table.is_empty() && self.attacks().is_empty() {
            self.moves.push((self.attacker, Move::Done, true));
            self.end_bout(out);
        }
    }

    fn end_bout(&mut self, out: &mut Vec<Happening>) {
        let cards: Vec<Card> = self.table.drain(..).flat_map(|(a, b)| std::iter::once(a).chain(b)).collect();
        let defender = self.defender();
        let took = self.taking;
        if took {
            self.hands[defender as usize].extend(cards.iter().copied());
            out.push(Happening::Took { side: defender, cards });
        } else {
            self.discard.extend(cards.iter().copied());
            out.push(Happening::Discarded { cards });
        }
        self.taking = false;
        self.bouts += 1;
        // Back to six, the attacker first.
        for side in [self.attacker, defender] {
            let hand = &mut self.hands[side as usize];
            let mut drawn = Vec::new();
            while hand.len() < 6 {
                let Some(c) = self.talon.pop() else { break };
                hand.push(c);
                drawn.push(c);
            }
            sort_hand(hand, self.trump.suit);
            if !drawn.is_empty() {
                out.push(Happening::Drew { side, cards: drawn });
            }
        }
        if !took {
            self.attacker = defender;
        }
        for h in &mut self.hands {
            sort_hand(h, self.trump.suit);
        }
        if self.talon.is_empty() {
            let empty = [self.hands[0].is_empty(), self.hands[1].is_empty()];
            let outcome = match empty {
                [true, true] => Some(Outcome::Draw),
                [true, false] => Some(Outcome::Fool(Side::Two)),
                [false, true] => Some(Outcome::Fool(Side::One)),
                _ => None,
            };
            if let Some(o) = outcome {
                self.outcome = Some(o.clone());
                out.push(Happening::Over(o));
            }
        }
    }

    pub fn resign(&mut self, side: Side) -> Option<Happening> {
        if self.is_over() {
            return None;
        }
        let o = Outcome::Resigned(side);
        self.outcome = Some(o.clone());
        Some(Happening::Over(o))
    }

    /// Reads a move as a model writes it: `7h` or `attack 7h` (attacking), `9h on 7h`,
    /// `beat 7h with 9h` or just `9h` when it can only beat one card (defending), `take`,
    /// `transfer 7s`, `done` (also `pass`, `bito`).
    pub fn read(&self, text: &str) -> Result<Move, MoveError> {
        let t = text.trim().to_ascii_lowercase().replace(['.', ','], " ");
        let words: Vec<&str> = t.split_whitespace().collect();
        let card = |w: &str| Card::parse(w).filter(|c| c.rank >= 6);
        let bad = || MoveError::Illegal(format!("could not read '{}'", text.trim()));
        let Some(side) = self.to_move() else { return Err(MoveError::Over) };
        match words.as_slice() {
            ["take"] | ["take", "them"] | ["pick", "up"] => Ok(Move::Take),
            ["done"] | ["pass"] | ["bito"] | ["beaten"] | ["enough"] => Ok(Move::Done),
            ["transfer", c] | ["pass", c] => card(c).map(Move::Transfer).ok_or_else(bad),
            ["attack", c] | ["throw", c] | ["throw", "in", c] | ["lead", c] => card(c).map(Move::Attack).ok_or_else(bad),
            ["beat", a, "with", w] => match (card(a), card(w)) {
                (Some(attack), Some(with)) => Ok(Move::Beat { attack, with }),
                _ => Err(bad()),
            },
            [w, "on", a] | [w, "over", a] | [w, "beats", a] => match (card(a), card(w)) {
                (Some(attack), Some(with)) => Ok(Move::Beat { attack, with }),
                _ => Err(bad()),
            },
            [c] => {
                let c = card(c).ok_or_else(bad)?;
                if side == self.attacker {
                    return Ok(Move::Attack(c));
                }
                // Defending with one card: the open card it beats, when there is one choice.
                let open: Vec<Card> = self.table.iter().filter(|(_, b)| b.is_none()).map(|(a, _)| *a).filter(|a| self.beats(c, *a)).collect();
                match open.as_slice() {
                    [attack] => Ok(Move::Beat { attack: *attack, with: c }),
                    [] if self.transfers().contains(&c) => Ok(Move::Transfer(c)),
                    [] => Err(MoveError::Illegal(format!("{c} beats no unbeaten card on the table"))),
                    _ => Err(MoveError::Illegal(format!("{c} could beat more than one card: write which, as `{c} on <card>`"))),
                }
            }
            _ => Err(bad()),
        }
    }

    /// Every card is somewhere: in a hand, the talon, the table or the discard.
    pub fn count(&self) -> usize {
        self.hands[0].len() + self.hands[1].len() + self.talon.len() + self.discard.len() + self.table.iter().map(|(_, b)| 1 + b.is_some() as usize).sum::<usize>()
    }
}
