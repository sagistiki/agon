//! What the table shows: the game a moment behind, act by act, so the dealing and every
//! card laid, beaten, picked up or swept away is seen happening. Each act changes where the
//! cards belong; the window moves every card toward its place, so they glide and turn over
//! by themselves. Whatever the game did in one instant waits in a line and is shown in
//! order. Nothing here draws.

use durak_core::{Card, Table, TableHappening, TableOutcome};
use game_motion::Line;

/// The table as it is shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// Each seat's hand, the person's first.
    pub hands: Vec<Vec<Card>>,
    pub table: Vec<(Card, Option<Card>)>,
    /// Cards in the talon, the trump under it counted while it lies there.
    pub talon: usize,
    pub trump: Option<Card>,
    pub trump_under: bool,
    pub discard: Vec<Card>,
    /// Who leads this bout, and who defends it.
    pub leader: Option<usize>,
    pub defender: Option<usize>,
    pub taking: bool,
    /// What each seat said this bout ("take", "pass").
    pub said: Vec<Option<String>>,
    /// The seats out of cards with the talon empty, safe.
    pub out: Vec<usize>,
    pub result: Option<String>,
    pub over: bool,
    /// The last bout ended, by a take or not, and against whom: the next one's roles follow once
    /// everyone has drawn.
    ended: Option<(bool, usize)>,
}

impl View {
    fn empty(players: usize) -> View {
        View { hands: vec![Vec::new(); players], said: vec![None; players], talon: 36, ..Default::default() }
    }

    /// How many sit at the table shown.
    pub fn players(&self) -> usize {
        self.hands.len()
    }

    /// The next seat after `from`, clockwise, still in the game.
    fn next_in(&self, from: usize) -> usize {
        let n = self.players().max(1);
        (1..=n).map(|k| (from + k) % n).find(|s| !self.out.contains(s)).unwrap_or(from)
    }

    /// The next bout's leader and defender, as the table chooses them.
    fn roles_after(&mut self) {
        if let Some((took, defender)) = self.ended {
            let leader = if took || self.out.contains(&defender) { self.next_in(defender) } else { defender };
            self.leader = Some(leader);
            self.defender = Some(self.next_in(leader));
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    DealOne { seat: usize, card: Card },
    TurnTrump { trump: Card, first: usize },
    Lay { seat: usize, card: Card, to: Option<usize> },
    Cover { seat: usize, attack: Card, with: Card },
    Taking { seat: usize },
    Pick { seat: usize },
    Sweep,
    DrawOne { seat: usize, card: Card },
    Out { seat: usize },
    Over { words: String },
}

impl Act {
    pub fn seconds(&self) -> f32 {
        match self {
            Act::DealOne { .. } => 0.07,
            Act::TurnTrump { .. } => 0.35,
            Act::Lay { .. } | Act::Cover { .. } => 0.3,
            Act::Taking { .. } | Act::Out { .. } => 0.25,
            Act::Pick { .. } | Act::Sweep => 0.45,
            Act::DrawOne { .. } => 0.12,
            Act::Over { .. } => 0.1,
        }
    }
}

/// Something for the ear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Shuffle,
    Slide,
    Place,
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

fn sort(hand: &mut [Card], trump: Option<Card>) {
    if let Some(t) = trump {
        durak_core::sort_hand(hand, t.suit);
    } else {
        hand.sort_by_key(|c| (c.suit, c.rank));
    }
}

impl Shown {
    pub fn new() -> Shown {
        Shown { view: View::empty(2), line: Line::new(), revision: 1 }
    }

    /// A new game of `players`: nothing dealt, the whole deck in the talon.
    pub fn restart(&mut self, players: usize) {
        self.line.clear();
        self.view = View::empty(players);
        self.revision += 1;
    }

    /// The table as the game stands now, with nothing to play: for a window just opened.
    pub fn catch_up(&mut self, game: &Table) {
        self.line.clear();
        self.view = View {
            hands: game.hands.clone(),
            table: game.table.clone(),
            talon: game.talon.len(),
            trump: Some(game.trump),
            trump_under: !game.talon.is_empty(),
            discard: game.discard.clone(),
            leader: Some(game.leader),
            defender: Some(game.defender),
            taking: game.taking,
            said: vec![None; game.players()],
            out: game.out.clone(),
            result: None,
            over: game.is_over(),
            ended: None,
        };
        self.revision += 1;
    }

    pub fn is_idle(&self) -> bool {
        self.line.is_idle()
    }

    fn push(&mut self, act: Act, scale: f32) {
        let seconds = act.seconds() * scale;
        self.line.push(act, seconds);
    }

    /// Turns what the game did into things to show. `names`: what each seat is called in the
    /// words at the end ("You" for the viewer's own).
    pub fn hear(&mut self, happening: &TableHappening, game: &Table, viewer: usize, names: &[String], scale: f32) {
        match happening {
            TableHappening::Dealt { trump, first } => {
                for k in 0..6 {
                    for seat in 0..game.players() {
                        if let Some(card) = game.dealt[seat].get(k) {
                            self.push(Act::DealOne { seat, card: *card }, scale);
                        }
                    }
                }
                self.push(Act::TurnTrump { trump: *trump, first: *first }, scale);
            }
            TableHappening::Attacked { seat, card } => self.push(Act::Lay { seat: *seat, card: *card, to: None }, scale),
            TableHappening::Transferred { seat, card, to } => self.push(Act::Lay { seat: *seat, card: *card, to: Some(*to) }, scale),
            TableHappening::Beaten { seat, attack, with } => self.push(Act::Cover { seat: *seat, attack: *attack, with: *with }, scale),
            TableHappening::Taking { seat } => self.push(Act::Taking { seat: *seat }, scale),
            TableHappening::Took { seat, .. } => self.push(Act::Pick { seat: *seat }, scale),
            TableHappening::Discarded { .. } => self.push(Act::Sweep, scale),
            TableHappening::Drew { seat, cards } => {
                for card in cards {
                    self.push(Act::DrawOne { seat: *seat, card: *card }, scale);
                }
            }
            TableHappening::Out { seat } => self.push(Act::Out { seat: *seat }, scale),
            TableHappening::Over(outcome) => {
                let two = game.players() == 2;
                let name = |s: usize| names.get(s).cloned().unwrap_or_default();
                let words = match outcome {
                    TableOutcome::Fool(s) if *s == viewer => "You are left holding cards: the fool".to_owned(),
                    TableOutcome::Fool(_) if two => "They are left holding cards: you win".to_owned(),
                    TableOutcome::Fool(s) => format!("{} is left holding cards: the fool", name(*s)),
                    TableOutcome::Draw if two => "Both out together: a draw".to_owned(),
                    TableOutcome::Draw => "The last ones out together: no fool".to_owned(),
                    TableOutcome::Resigned(s) if *s == viewer => "You resigned".to_owned(),
                    TableOutcome::Resigned(_) if two => "They resigned: you win".to_owned(),
                    TableOutcome::Resigned(s) => format!("{} resigned: the fool", name(*s)),
                };
                self.push(Act::Over { words }, scale);
            }
        }
    }

    /// Moves the show on; returns what should be heard.
    pub fn advance(&mut self, now: f64) -> Vec<Cue> {
        let mut cues = Vec::new();
        for _ in 0..256 {
            let hurry = match self.line.waiting() {
                0..=3 => 1.0,
                4..=12 => 1.8,
                _ => 3.0,
            };
            let stepped = self.line.step(now, hurry);
            if !stepped.began {
                break;
            }
            let seconds = self.line.playing_seconds().unwrap_or(0.0);
            if let Some((act, _)) = self.line.playing(now) {
                let act = act.clone();
                self.begin(&act, &mut cues);
                self.revision += 1;
            }
            if seconds > 0.0 {
                break;
            }
        }
        cues
    }

    fn begin(&mut self, act: &Act, cues: &mut Vec<Cue>) {
        let v = &mut self.view;
        let clear = |said: &mut Vec<Option<String>>| said.iter_mut().for_each(|s| *s = None);
        match act {
            Act::DealOne { seat, card } => {
                if v.hands.iter().all(Vec::is_empty) {
                    cues.push(Cue::Shuffle);
                }
                v.talon = v.talon.saturating_sub(1);
                if let Some(hand) = v.hands.get_mut(*seat) {
                    hand.push(*card);
                }
                cues.push(Cue::Slide);
            }
            Act::TurnTrump { trump, first } => {
                v.trump = Some(*trump);
                v.trump_under = true;
                v.leader = Some(*first);
                v.defender = Some(v.next_in(*first));
                let t = v.trump;
                for h in &mut v.hands {
                    sort(h, t);
                }
                cues.push(Cue::Place);
            }
            Act::Lay { seat, card, to } => {
                v.ended = None;
                v.hands[*seat].retain(|c| c != card);
                v.table.push((*card, None));
                if let Some(to) = to {
                    v.leader = Some(*seat);
                    v.defender = Some(*to);
                    v.said[*seat] = Some("pass".to_owned());
                }
                cues.push(Cue::Place);
            }
            Act::Cover { seat, attack, with } => {
                v.hands[*seat].retain(|c| c != with);
                if let Some(slot) = v.table.iter_mut().find(|(a, b)| a == attack && b.is_none()) {
                    slot.1 = Some(*with);
                }
                cues.push(Cue::Place);
            }
            Act::Taking { seat } => {
                v.taking = true;
                v.said[*seat] = Some("take".to_owned());
                cues.push(Cue::Slide);
            }
            Act::Pick { seat } => {
                let cards: Vec<Card> = v.table.drain(..).flat_map(|(a, b)| std::iter::once(a).chain(b)).collect();
                v.hands[*seat].extend(cards);
                let t = v.trump;
                sort(&mut v.hands[*seat], t);
                v.taking = false;
                clear(&mut v.said);
                v.ended = Some((true, *seat));
                v.roles_after();
                cues.push(Cue::Slide);
            }
            Act::Sweep => {
                let cards: Vec<Card> = v.table.drain(..).flat_map(|(a, b)| std::iter::once(a).chain(b)).collect();
                v.discard.extend(cards);
                clear(&mut v.said);
                if let Some(d) = v.defender {
                    v.ended = Some((false, d));
                    v.roles_after();
                }
                cues.push(Cue::Slide);
            }
            Act::DrawOne { seat, card } => {
                v.talon = v.talon.saturating_sub(1);
                if v.talon == 0 {
                    v.trump_under = false;
                }
                v.hands[*seat].push(*card);
                let t = v.trump;
                sort(&mut v.hands[*seat], t);
                cues.push(Cue::Slide);
            }
            Act::Out { seat } => {
                if !v.out.contains(seat) {
                    v.out.push(*seat);
                }
                v.roles_after();
            }
            Act::Over { words } => {
                v.over = true;
                v.result = Some(words.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use durak_core::Variant;

    fn whole_game(players: usize, seed: u64) {
        let (mut game, dealt) = Table::new(Variant::Transfer, players, seed);
        let viewer = 0;
        let names: Vec<String> = (0..players).map(|s| format!("Seat {s}")).collect();
        let mut shown = Shown::new();
        shown.restart(players);
        for h in &dealt {
            shown.hear(h, &game, viewer, &names, 1.0);
        }
        let mut now = 0.0;
        let mut x = 99u64 ^ seed;
        let settle = |shown: &mut Shown, now: &mut f64| {
            for _ in 0..20000 {
                shown.advance(*now);
                *now += 1.0 / 30.0;
                if shown.is_idle() {
                    break;
                }
            }
        };
        while !game.is_over() {
            let seat = game.to_move().unwrap();
            let legal = game.legal();
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let mv = legal[x as usize % legal.len()];
            for h in game.play(seat, mv).unwrap() {
                shown.hear(&h, &game, viewer, &names, 1.0);
            }
            settle(&mut shown, &mut now);
            if !game.is_over() {
                let v = &shown.view;
                assert_eq!((v.leader, v.defender), (Some(game.leader), Some(game.defender)), "seed {seed}: the roles shown are the game's");
            }
        }
        settle(&mut shown, &mut now);
        assert!(shown.is_idle());
        let v = &shown.view;
        let mut a = v.hands.clone();
        let mut b = game.hands.clone();
        for h in a.iter_mut().chain(b.iter_mut()) {
            h.sort_by_key(|c| (c.suit, c.rank));
        }
        assert_eq!(a, b, "the hands shown are the game's");
        assert_eq!(v.talon, game.talon.len());
        assert_eq!(v.discard.len(), game.discard.len());
        assert!(v.over);
    }

    #[test]
    fn a_whole_game_is_shown_and_ends_where_the_game_does() {
        whole_game(2, 5);
    }

    #[test]
    fn whole_games_of_three_and_four_are_shown_with_their_roles() {
        for seed in 0..12 {
            whole_game(3, seed);
            whole_game(4, seed);
        }
    }
}
