//! No-limit hold'em at a table of two to six (`Ring`): heads-up it plays as `Match`, hand by
//! hand; with more, the blinds sit left of the button, side pots go to those who paid into them,
//! and a player out of chips leaves the table.

use poker_core::{Action, Legal, Match, Ring, Settings, Side, best};

struct Picks(u64);

impl Picks {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

/// A fair spread of what a player may do: fold, check, call, the least raise, a middle one, all-in.
fn choices(legal: &Legal) -> Vec<Action> {
    let mut out = Vec::new();
    if legal.fold {
        out.push(Action::Fold);
    }
    if legal.check {
        out.push(Action::Check);
        out.push(Action::Check);
    }
    if legal.call.is_some() {
        out.push(Action::Call);
        out.push(Action::Call);
    }
    if let Some((least, most)) = legal.raise {
        out.push(Action::To(least));
        out.push(Action::To((least + most) / 2));
        out.push(Action::To(most));
    }
    out
}

#[test]
fn heads_up_it_plays_hand_by_hand_as_today() {
    let settings = Settings { stack: 2000, small: 10, double_every: 6 };
    let (mut compared, mut hands) = (0, 0);
    for seed in 0..300u64 {
        let mut m = Match::new(settings, seed);
        let mut r = Ring::new(settings, 2, seed);
        let mut picks = Picks(seed ^ 0x51);
        for step in 0..4000 {
            assert_eq!(r.stacks, m.stacks.to_vec(), "seed {seed} step {step}: stacks");
            assert_eq!(r.hand().board, m.hand().board, "seed {seed} step {step}: board");
            assert_eq!(r.is_over(), m.is_over(), "seed {seed} step {step}");
            if m.is_over() {
                assert_eq!(r.winner, m.winner.map(|s| s as usize));
                break;
            }
            if m.hand().ended.is_some() {
                assert!(r.hand().ended.is_some(), "seed {seed} step {step}: the hand ended at both");
                m.next_hand();
                r.next_hand();
                hands += 1;
                continue;
            }
            assert_eq!(r.hand().to_act, m.hand().to_act as usize, "seed {seed} step {step}: who acts");
            assert_eq!(r.legal(), m.legal(), "seed {seed} step {step}: what they may do");
            let options = choices(&m.legal());
            let action = options[picks.next(options.len())];
            let side = m.hand().to_act;
            m.act(side, action).unwrap();
            r.act(side as usize, action).unwrap();
            compared += 1;
        }
    }
    assert!(compared > 3000 && hands > 600, "the test compared {compared} actions over {hands} hands");
}

#[test]
fn three_post_blinds_left_of_the_button_and_the_next_acts_first() {
    let r = Ring::new(Settings::default(), 3, 5);
    let h = r.hand();
    assert_eq!(h.button, 0);
    assert_eq!(h.bets, vec![0, 10, 20], "small then big, left of the button");
    assert_eq!(h.to_act, 0, "before the flop the seat after the big blind acts first");
    let mut r = r;
    r.act(0, Action::Call).unwrap();
    r.act(1, Action::Call).unwrap();
    assert_eq!(r.hand().to_act, 2, "the big blind may still raise");
    r.act(2, Action::Check).unwrap();
    assert_eq!(r.hand().board.len(), 3);
    assert_eq!(r.hand().to_act, 1, "after the flop the first seat left of the button acts");
}

#[test]
fn a_short_stack_wins_only_the_pot_it_paid_into() {
    for seed in 0..40u64 {
        let mut r = Ring::with_stacks(Settings { stack: 0, small: 10, double_every: 0 }, vec![100, 300, 300], seed);
        // Everyone all-in before the flop.
        while r.hand().ended.is_none() {
            let seat = r.hand().to_act;
            let legal = r.legal();
            let action = match legal.raise {
                Some((_, most)) => Action::To(most),
                None => Action::Call,
            };
            r.act(seat, action).unwrap();
        }
        assert_eq!(r.stacks.iter().sum::<u32>(), 700, "seed {seed}: no chip lost");
        let h = r.hand();
        let value = |s: usize| {
            let mut cards = h.holes[s].to_vec();
            cards.extend(h.board.iter().copied());
            best(&cards).0
        };
        let (v0, v1, v2) = (value(0), value(1), value(2));
        // The main pot, 300, among all three; the side pot, 400, between seats 1 and 2.
        let mut expected = [0u32; 3];
        let top = v0.clone().max(v1.clone()).max(v2.clone());
        let main: Vec<usize> = [(0, &v0), (1, &v1), (2, &v2)].iter().filter(|(_, v)| **v == top).map(|(s, _)| *s).collect();
        for s in &main {
            expected[*s] += 300 / main.len() as u32;
        }
        let side_top = v1.clone().max(v2.clone());
        let side: Vec<usize> = [(1, &v1), (2, &v2)].iter().filter(|(_, v)| **v == side_top).map(|(s, _)| *s).collect();
        for s in &side {
            expected[*s] += 400 / side.len() as u32;
        }
        // Odd chips go to the first winner left of the button; none here (even pots, two ways).
        assert_eq!(r.stacks.iter().copied().take(3).collect::<Vec<_>>(), expected.to_vec(), "seed {seed}");
    }
}

#[test]
fn a_player_out_of_chips_leaves_and_the_last_one_wins() {
    let settings = Settings { stack: 200, small: 10, double_every: 4 };
    for players in 3..=6 {
        for seed in 0..40u64 {
            let mut r = Ring::new(settings, players, seed);
            let mut picks = Picks(seed.wrapping_mul(7) ^ players as u64);
            let total = 200 * players as u32;
            let mut steps = 0;
            while !r.is_over() {
                steps += 1;
                assert!(steps < 20_000, "players {players} seed {seed}: the match ends");
                if r.hand().ended.is_some() {
                    assert_eq!(r.stacks.iter().sum::<u32>(), total, "players {players} seed {seed}: no chip lost");
                    r.next_hand();
                    continue;
                }
                let seat = r.hand().to_act;
                assert!(r.stacks[seat] > 0 && !r.hand().folded[seat], "only a player with chips, still in, acts");
                let options = choices(&r.legal());
                assert!(!options.is_empty());
                r.act(seat, options[picks.next(options.len())]).unwrap();
            }
            let winner = r.winner.unwrap();
            assert_eq!(r.stacks[winner], total);
            assert_eq!(r.out.len(), players - 1, "everyone else left, in order");
            assert!(!r.out.contains(&winner));
        }
    }
}

#[test]
fn a_seat_reads_actions_as_written() {
    let r = Ring::new(Settings::default(), 4, 3);
    assert_eq!(r.read("call").unwrap(), Action::Call);
    assert_eq!(r.read("raise to 60").unwrap(), Action::To(60));
    let side = Side::One;
    let _ = side;
}

#[test]
fn a_seat_that_resigns_folds_its_hand_and_leaves_the_rest_play_on() {
    use poker_core::RingHappening;
    let mut r = Ring::new(Settings::default(), 3, 5);
    // Seat 0 has the button and acts first; seat 1, the small blind, resigns out of turn.
    let happened = r.give_up(1).expect("seat 1 may resign");
    assert!(r.hand().folded[1], "its hand is folded");
    assert_eq!(r.stacks[1], 0, "it leaves with nothing");
    assert_eq!(r.out, vec![1]);
    assert!(happened.contains(&RingHappening::Out { seat: 1 }), "{happened:?}");
    assert!(!r.is_over(), "two play on");
    assert_eq!(r.hand().to_act, 0);
    r.act(0, Action::Fold).unwrap();
    // Its small blind stays in the pot the big blind takes.
    assert_eq!(r.stacks, vec![1000, 0, 1010]);
    r.next_hand();
    assert!(!r.hand().dealt[1], "a seat that left is not dealt in");
    assert!(r.give_up(1).is_none(), "it cannot resign twice");
    r.give_up(0).expect("seat 0 may resign");
    assert_eq!(r.winner, Some(2), "the last one holding chips wins");
}

#[test]
fn a_seat_number_compares_with_a_heads_up_side() {
    assert!(0usize == Side::One && 1usize == Side::Two && 1usize != Side::One);
}
