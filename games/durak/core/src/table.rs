//! Durak at a table of two to four, everyone for himself. The seats are numbered clockwise; each
//! attack goes to the attacker's left. The leader of a bout lays first; once every card on the
//! table is beaten (or the defender takes), the others may throw in by turn, the leader first,
//! then clockwise past the defender, as long as the bout holds no more than six attacks (five in
//! the first) and no more unbeaten cards than the defender holds. A card added gives the leader
//! the first say again. When everyone is done, the table goes to the discard pile, or to the
//! defender who took. All draw back to six, the leader first, the defender last. A beaten
//! attack passes the lead to the defender; a taken one to the player after them. In the transfer
//! variant the defender, before beating anything, may lay a card of the attack's rank beside it:
//! the attack passes to the next player in turn, who must hold as many cards as the table then
//! shows, and the one who passed leads it. Once the talon is empty, whoever runs out of cards is
//! out and safe; the last one holding cards is the fool. With two players this is `Game`, move
//! for move.

use crate::{Card, Move, MoveError, Variant, deck, sort_hand};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TableOutcome {
    /// The seat left holding cards: the fool, who loses.
    Fool(usize),
    /// The last ones ran out together.
    Draw,
    Resigned(usize),
}

/// Something that happened at the table, in order, for the window to show.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TableHappening {
    Dealt { trump: Card, first: usize },
    Attacked { seat: usize, card: Card },
    Beaten { seat: usize, attack: Card, with: Card },
    /// The defender laid `card` beside the attack: it passes to `to`.
    Transferred { seat: usize, card: Card, to: usize },
    /// The defender said they take; the others may still throw in.
    Taking { seat: usize },
    Took { seat: usize, cards: Vec<Card> },
    Discarded { cards: Vec<Card> },
    Drew { seat: usize, cards: Vec<Card> },
    /// Out of cards with the talon empty: safe.
    Out { seat: usize },
    Over(TableOutcome),
}

#[derive(Clone, Debug)]
pub struct Table {
    pub variant: Variant,
    seed: u64,
    pub hands: Vec<Vec<Card>>,
    /// The talon, its bottom first: the turned trump card is `talon[0]` while it lasts.
    pub talon: Vec<Card>,
    /// The card turned at the deal: its suit is trump for the whole game.
    pub trump: Card,
    /// This bout: each attacking card and what beat it.
    pub table: Vec<(Card, Option<Card>)>,
    pub discard: Vec<Card>,
    /// Who leads this bout.
    pub leader: usize,
    pub defender: usize,
    /// The attacker whose say it is: to throw in, or to be done.
    pub thrower: usize,
    /// The defender has said they take.
    pub taking: bool,
    /// The attackers who are done since the last card came to the table.
    done: Vec<bool>,
    /// The seats out of the game, safe, in the order they went out.
    pub out: Vec<usize>,
    /// Bouts finished so far.
    pub bouts: u32,
    /// Every move, in order, and whether the table made it (a done when nothing could be added).
    pub moves: Vec<(usize, Move, bool)>,
    pub outcome: Option<TableOutcome>,
    /// The hands as dealt, for the record.
    pub dealt: Vec<Vec<Card>>,
}

impl Table {
    /// A new game for `players` (2 to 4) from a seed: six cards each, dealt one at a time.
    pub fn new(variant: Variant, players: usize, seed: u64) -> (Table, Vec<TableHappening>) {
        let n = players.clamp(2, 4);
        let mut cards = deck(seed);
        let mut hands = vec![Vec::new(); n];
        for i in 0..6 * n {
            hands[i % n].push(cards.pop().expect("36 cards"));
        }
        let trump = cards.pop().expect("a trump");
        // Talon: the trump at the bottom, then the rest; the top last.
        let mut talon = vec![trump];
        talon.extend(cards);
        let first = (0..n)
            .filter_map(|s| hands[s].iter().filter(|c| c.suit == trump.suit).map(|c| c.rank).min().map(|r| (r, s)))
            .min()
            .map_or(0, |(_, s)| s);
        for h in &mut hands {
            sort_hand(h, trump.suit);
        }
        let table = Table {
            variant,
            seed,
            dealt: hands.clone(),
            hands,
            talon,
            trump,
            table: Vec::new(),
            discard: Vec::new(),
            leader: first,
            defender: (first + 1) % n,
            thrower: first,
            taking: false,
            done: vec![false; n],
            out: Vec::new(),
            bouts: 0,
            moves: Vec::new(),
            outcome: None,
        };
        (table, vec![TableHappening::Dealt { trump, first }])
    }

    /// A table laid out by hand, for tests: seat 0 leads at seat 1, after the first bout. The
    /// talon is listed top first; the trump card only names the trump suit.
    pub fn set_up(variant: Variant, trump: &str, hands: &[&[&str]], talon: &[&str]) -> Table {
        let card = |t: &&str| Card::parse(t).expect("a card");
        let trump = Card::parse(trump).expect("a trump card");
        let mut hands: Vec<Vec<Card>> = hands.iter().map(|h| h.iter().map(card).collect()).collect();
        for h in &mut hands {
            sort_hand(h, trump.suit);
        }
        let n = hands.len();
        Table {
            variant,
            seed: 0,
            dealt: hands.clone(),
            hands,
            talon: talon.iter().rev().map(card).collect(),
            trump,
            table: Vec::new(),
            discard: Vec::new(),
            leader: 0,
            defender: 1,
            thrower: 0,
            taking: false,
            done: vec![false; n],
            out: Vec::new(),
            bouts: 1,
            moves: Vec::new(),
            outcome: None,
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn players(&self) -> usize {
        self.hands.len()
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// The next seat after `from`, clockwise, still in the game.
    pub fn next_in(&self, from: usize) -> usize {
        let n = self.players();
        (1..=n).map(|k| (from + k) % n).find(|s| !self.out.contains(s)).unwrap_or(from)
    }

    /// This bout's attackers, the leader first, then clockwise past the defender.
    pub fn attackers(&self) -> Vec<usize> {
        let n = self.players();
        (0..n).map(|k| (self.leader + k) % n).filter(|s| *s != self.defender && !self.out.contains(s)).collect()
    }

    /// Whose move it is, if anyone's.
    pub fn to_move(&self) -> Option<usize> {
        if self.is_over() {
            return None;
        }
        let open = self.table.iter().any(|(_, b)| b.is_none());
        if !self.table.is_empty() && open && !self.taking { Some(self.defender) } else { Some(self.thrower) }
    }

    /// Whether `with` beats `attack`.
    pub fn beats(&self, with: Card, attack: Card) -> bool {
        let trump = self.trump.suit;
        (with.suit == attack.suit && with.rank > attack.rank) || (with.suit == trump && attack.suit != trump)
    }

    fn limit(&self) -> usize {
        if self.bouts == 0 { 5 } else { 6 }
    }

    /// The cards the attacker whose say it is may lay now.
    pub fn attacks(&self) -> Vec<Card> {
        let seat = self.thrower;
        if self.to_move() != Some(seat) || seat == self.defender {
            return Vec::new();
        }
        let hand = &self.hands[seat];
        if self.table.is_empty() {
            return hand.clone();
        }
        let unbeaten = self.table.iter().filter(|(_, b)| b.is_none()).count();
        if self.table.len() >= self.limit() || unbeaten >= self.hands[self.defender].len() {
            return Vec::new();
        }
        let ranks: Vec<u8> = self.table.iter().flat_map(|(a, b)| std::iter::once(a.rank).chain(b.map(|c| c.rank))).collect();
        hand.iter().copied().filter(|c| ranks.contains(&c.rank)).collect()
    }

    /// The defender's cards that beat `attack`.
    pub fn beaters(&self, attack: Card) -> Vec<Card> {
        self.hands[self.defender].iter().copied().filter(|c| self.beats(*c, attack)).collect()
    }

    /// Who an attack passed now would go to.
    pub fn passes_to(&self) -> usize {
        self.next_in(self.defender)
    }

    /// The cards the defender may lay beside the attack to pass it on (transfer variant).
    pub fn transfers(&self) -> Vec<Card> {
        if self.variant != Variant::Transfer || self.to_move() != Some(self.defender) || self.taking || self.table.is_empty() {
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
        if self.hands[self.passes_to()].len() < self.table.len() + 1 || self.table.len() + 1 > self.limit() {
            return Vec::new();
        }
        self.hands[self.defender].iter().copied().filter(|c| c.rank == rank).collect()
    }

    /// Every move the seat to move may make.
    pub fn legal(&self) -> Vec<Move> {
        let Some(seat) = self.to_move() else { return Vec::new() };
        let mut out = Vec::new();
        if seat != self.defender || self.table.is_empty() {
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

    fn take_from_hand(&mut self, seat: usize, card: Card) -> Result<(), MoveError> {
        let hand = &mut self.hands[seat];
        let i = hand.iter().position(|c| *c == card).ok_or(MoveError::NotInHand(card))?;
        hand.remove(i);
        Ok(())
    }

    /// A card came to the table, or the defender takes: everyone may have their say again, the
    /// leader first.
    fn fresh_say(&mut self) {
        self.done.iter_mut().for_each(|d| *d = false);
        self.thrower = self.leader;
    }

    /// Makes a move for `seat`.
    pub fn play(&mut self, seat: usize, mv: Move) -> Result<Vec<TableHappening>, MoveError> {
        if self.is_over() {
            return Err(MoveError::Over);
        }
        if self.to_move() != Some(seat) {
            return Err(MoveError::NotYourTurn);
        }
        let mut out = Vec::new();
        let defending = seat == self.defender && !self.table.is_empty();
        match mv {
            Move::Attack(card) => {
                if defending {
                    return Err(MoveError::Illegal("you are defending: beat a card, or take".to_owned()));
                }
                if !self.hands[seat].contains(&card) {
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
                self.take_from_hand(seat, card)?;
                self.table.push((card, None));
                out.push(TableHappening::Attacked { seat, card });
                self.fresh_say();
            }
            Move::Beat { attack, with } => {
                if !defending {
                    return Err(MoveError::Illegal("you are attacking".to_owned()));
                }
                if !self.hands[seat].contains(&with) {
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
                self.take_from_hand(seat, with)?;
                self.table[slot].1 = Some(with);
                out.push(TableHappening::Beaten { seat, attack, with });
                self.fresh_say();
            }
            Move::Take => {
                if !defending {
                    return Err(MoveError::Illegal("you are attacking".to_owned()));
                }
                self.taking = true;
                out.push(TableHappening::Taking { seat });
                self.fresh_say();
            }
            Move::Transfer(card) => {
                if !self.transfers().contains(&card) {
                    return Err(MoveError::Illegal(if self.variant != Variant::Transfer {
                        "this game is played without passing".to_owned()
                    } else {
                        format!("{card} may not pass the attack now")
                    }));
                }
                let to = self.passes_to();
                self.take_from_hand(seat, card)?;
                self.table.push((card, None));
                self.leader = seat;
                self.defender = to;
                out.push(TableHappening::Transferred { seat, card, to });
                self.fresh_say();
            }
            Move::Done => {
                if defending || self.table.is_empty() {
                    return Err(MoveError::Illegal("lead a card first".to_owned()));
                }
                self.moves.push((seat, mv, false));
                self.done[seat] = true;
                self.advance(&mut out);
                self.settle(&mut out);
                return Ok(out);
            }
        }
        self.moves.push((seat, mv, false));
        self.settle(&mut out);
        Ok(out)
    }

    /// The say passes to the next attacker not yet done; when everyone is, the bout ends.
    fn advance(&mut self, out: &mut Vec<TableHappening>) {
        let order = self.attackers();
        let start = order.iter().position(|s| *s == self.thrower).map_or(0, |i| i + 1);
        let next = (0..order.len()).map(|k| order[(start + k) % order.len()]).find(|s| !self.done[*s]);
        match next {
            Some(s) => self.thrower = s,
            None => self.end_bout(out),
        }
    }

    /// Says done for each attacker who could only say done.
    fn settle(&mut self, out: &mut Vec<TableHappening>) {
        while !self.is_over() && self.to_move() == Some(self.thrower) && !self.table.is_empty() && self.attacks().is_empty() {
            self.moves.push((self.thrower, Move::Done, true));
            self.done[self.thrower] = true;
            self.advance(out);
        }
    }

    fn end_bout(&mut self, out: &mut Vec<TableHappening>) {
        let cards: Vec<Card> = self.table.drain(..).flat_map(|(a, b)| std::iter::once(a).chain(b)).collect();
        let defender = self.defender;
        let took = self.taking;
        if took {
            self.hands[defender].extend(cards.iter().copied());
            out.push(TableHappening::Took { seat: defender, cards });
        } else {
            self.discard.extend(cards.iter().copied());
            out.push(TableHappening::Discarded { cards });
        }
        self.taking = false;
        self.bouts += 1;
        // Back to six: the leader first, the others clockwise, the defender last.
        let mut order = self.attackers();
        order.push(defender);
        for seat in order.iter().copied() {
            let hand = &mut self.hands[seat];
            let mut drawn = Vec::new();
            while hand.len() < 6 {
                let Some(c) = self.talon.pop() else { break };
                hand.push(c);
                drawn.push(c);
            }
            sort_hand(hand, self.trump.suit);
            if !drawn.is_empty() {
                out.push(TableHappening::Drew { seat, cards: drawn });
            }
        }
        for h in &mut self.hands {
            sort_hand(h, self.trump.suit);
        }
        if self.talon.is_empty() {
            for seat in order {
                if self.hands[seat].is_empty() && !self.out.contains(&seat) {
                    self.out.push(seat);
                    out.push(TableHappening::Out { seat });
                }
            }
            let left: Vec<usize> = (0..self.players()).filter(|s| !self.out.contains(s)).collect();
            let outcome = match left.as_slice() {
                [] => Some(TableOutcome::Draw),
                [fool] => Some(TableOutcome::Fool(*fool)),
                _ => None,
            };
            if let Some(o) = outcome {
                self.outcome = Some(o.clone());
                out.push(TableHappening::Over(o));
                return;
            }
        }
        // A beaten attack passes the lead to the defender, a taken one to the player after them.
        self.leader = if took || self.out.contains(&defender) { self.next_in(defender) } else { defender };
        self.defender = self.next_in(self.leader);
        self.fresh_say();
    }

    /// `seat` gives up: it is the fool, and the game ends.
    pub fn resign(&mut self, seat: usize) -> Option<TableHappening> {
        if self.is_over() {
            return None;
        }
        let o = TableOutcome::Resigned(seat);
        self.outcome = Some(o.clone());
        Some(TableHappening::Over(o))
    }

    /// Reads a move as a model writes it, as `Game::read` does.
    pub fn read(&self, text: &str) -> Result<Move, MoveError> {
        let t = text.trim().to_ascii_lowercase().replace(['.', ','], " ");
        let words: Vec<&str> = t.split_whitespace().collect();
        let card = |w: &str| Card::parse(w).filter(|c| c.rank >= 6);
        let bad = || MoveError::Illegal(format!("could not read '{}'", text.trim()));
        let Some(seat) = self.to_move() else { return Err(MoveError::Over) };
        let defending = seat == self.defender && !self.table.is_empty();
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
                if !defending {
                    return Ok(Move::Attack(c));
                }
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
        self.hands.iter().map(Vec::len).sum::<usize>() + self.talon.len() + self.discard.len() + self.table.iter().map(|(_, b)| 1 + b.is_some() as usize).sum::<usize>()
    }
}
