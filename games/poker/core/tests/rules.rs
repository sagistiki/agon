//! The rules of heads-up hold'em, case by case.

use poker_core::{Action, Card, Category, Happening, Match, Settings, Side, Street, best, value_of_five};

fn cards(text: &str) -> Vec<Card> {
    text.split_whitespace().map(|t| Card::parse(t).unwrap()).collect()
}

fn five(text: &str) -> poker_core::Value {
    value_of_five(&cards(text).try_into().unwrap())
}

#[test]
fn cards_read_and_write() {
    assert_eq!(Card::parse("Ah").unwrap().to_string(), "Ah");
    assert_eq!(Card::parse("10d").unwrap().to_string(), "Td");
    assert_eq!(Card::parse("7S").unwrap().to_string(), "7s");
    for bad in ["1h", "Ax", "", "A", "11c"] {
        assert!(Card::parse(bad).is_none(), "{bad}");
    }
    let deck = poker_core::shuffled(5);
    assert_eq!(deck.len(), 52);
    let mut sorted = deck.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 52);
    assert_ne!(poker_core::shuffled(5), poker_core::shuffled(6));
}

#[test]
fn hands_rank_in_order() {
    let order = [
        "2c 5d 9h Jc Ks",
        "2c 2d 9h Jc Ks",
        "2c 2d 9h 9c Ks",
        "2c 2d 2h 9c Ks",
        "Ac 2d 3h 4c 5s",
        "6c 7d 8h 9c Ts",
        "2h 5h 9h Jh Kh",
        "2c 2d 2h 9c 9s",
        "2c 2d 2h 2s 9s",
        "6h 7h 8h 9h Th",
        "Th Jh Qh Kh Ah",
    ];
    let values: Vec<_> = order.iter().map(|t| five(t)).collect();
    for pair in values.windows(2) {
        assert!(pair[0] < pair[1], "{pair:?}");
    }
    assert_eq!(five("Ac 2d 3h 4c 5s").category, Category::Straight);
    assert_eq!(five("Ac 2d 3h 4c 5s").words(), "a straight to the five");
    assert_eq!(five("Th Jh Qh Kh Ah").words(), "a royal flush");
    assert_eq!(five("2c 2d 2h 9c 9s").words(), "a full house, twos over nines");
    // Kickers decide.
    assert!(five("Kc Kd 9h 7c 2s") > five("Kh Ks 9d 6c 5s"));
    assert_eq!(five("Kc Kd 9h 7c 2s"), five("Kh Ks 9d 7h 2c"));
    // The best five of seven.
    let (value, used) = best(&cards("Ah Kh 2c 7h 9h Qd 3h"));
    assert_eq!(value.category, Category::Flush);
    assert!(used.iter().all(|c| c.suit == poker_core::Suit::Hearts));
    let (value, _) = best(&cards("Ac Ad 7s 7h 2c 2d Ks"));
    assert_eq!(value.words(), "two pair, aces and sevens");
}

fn settings() -> Settings {
    Settings {
        stack: 1000,
        small: 10,
        double_every: 0,
    }
}

#[test]
fn blinds_the_button_and_the_first_to_act() {
    let m = Match::new(settings(), 1);
    let h = m.hand();
    assert_eq!(h.button, Side::One);
    assert_eq!(h.bets, [10, 20]);
    assert_eq!(m.stacks, [990, 980]);
    // The button acts first before the flop.
    assert_eq!(h.to_act, Side::One);
    let legal = m.legal();
    assert_eq!(legal.call, Some(10));
    assert_eq!(legal.raise, Some((40, 1000)));
    assert!(legal.fold && !legal.check);
}

#[test]
fn a_hand_checked_down_to_the_showdown() {
    let mut m = Match::new(settings(), 2);
    m.act(Side::One, Action::Call).unwrap();
    // The big blind may still raise; checking closes the round.
    assert_eq!(m.hand().to_act, Side::Two);
    assert!(m.legal().check);
    let out = m.act(Side::Two, Action::Check).unwrap();
    assert!(out.iter().any(|h| matches!(h, Happening::Board { street: Street::Flop, .. })));
    assert_eq!(m.hand().pot, 40);
    assert_eq!(m.hand().board.len(), 3);
    // After the flop the one off the button acts first.
    for _ in 0..3 {
        assert_eq!(m.hand().to_act, Side::Two);
        m.act(Side::Two, Action::Check).unwrap();
        m.act(Side::One, Action::Check).unwrap();
    }
    let ended = m.hand().ended.clone().expect("a showdown");
    assert!(!ended.by_fold && ended.shown.is_some());
    assert_eq!(ended.pot, 40);
    assert_eq!(m.stacks[0] + m.stacks[1], 2000);
    // The next hand: the button passes.
    m.next_hand();
    assert_eq!(m.hand().number, 2);
    assert_eq!(m.hand().button, Side::Two);
    assert_eq!(m.hand().to_act, Side::Two);
}

#[test]
fn betting_raising_and_folding() {
    let mut m = Match::new(settings(), 3);
    // The button raises to 60; the big blind re-raises to 150; the least raise again is 240.
    m.act(Side::One, Action::To(60)).unwrap();
    assert_eq!(m.legal().raise, Some((100, 1000)));
    m.act(Side::Two, Action::To(150)).unwrap();
    assert_eq!(m.legal().call, Some(90));
    assert_eq!(m.legal().raise, Some((240, 1000)));
    assert!(m.act(Side::One, Action::To(200)).is_err());
    assert!(m.act(Side::Two, Action::Call).is_err(), "not their turn");
    m.act(Side::One, Action::Fold).unwrap();
    let ended = m.hand().ended.clone().unwrap();
    assert!(ended.by_fold);
    assert_eq!(ended.winner, Some(Side::Two));
    assert_eq!(ended.pot, 210);
    assert_eq!(m.stacks, [940, 1060]);
    // Read as written.
    let mut n = Match::new(settings(), 4);
    assert_eq!(n.read("raise to 80").unwrap(), Action::To(80));
    assert_eq!(n.read("Bet 50").unwrap(), Action::To(50));
    assert_eq!(n.read("all in").unwrap(), Action::To(1000));
    assert!(n.read("dance").is_err());
    n.act(Side::One, Action::Call).unwrap();
    assert!(n.act(Side::Two, Action::Fold).is_err(), "nothing to call: no fold");
}

#[test]
fn all_in_runs_the_board_out_and_the_excess_goes_back() {
    let mut m = Match::new(
        Settings {
            stack: 1000,
            small: 10,
            double_every: 0,
        },
        7,
    );
    // Make the stacks uneven with a first hand: two folds the big blind's way.
    m.act(Side::One, Action::To(300)).unwrap();
    m.act(Side::Two, Action::Fold).unwrap();
    assert_eq!(m.stacks, [1020, 980]);
    m.next_hand();
    // Hand two: side two on the button shoves 980; side one calls with more behind.
    assert_eq!(m.hand().to_act, Side::Two);
    m.act(Side::Two, Action::To(980)).unwrap();
    assert_eq!(m.legal().call, Some(960));
    assert_eq!(m.legal().raise, None, "nobody left to raise against");
    let out = m.act(Side::One, Action::Call).unwrap();
    let boards = out.iter().filter(|h| matches!(h, Happening::Board { .. })).count();
    assert_eq!(boards, 3, "flop, turn and river dealt with no betting");
    assert_eq!(m.hand().board.len(), 5);
    let ended = m.hand().ended.clone().unwrap();
    assert_eq!(ended.pot, 1960);
    assert_eq!(m.stacks[0] + m.stacks[1], 2000);
    // A bigger shove called short: the excess goes back.
    let mut n = Match::new(settings(), 8);
    n.act(Side::One, Action::To(300)).unwrap();
    n.act(Side::Two, Action::Fold).unwrap();
    n.next_hand();
    // Side one (1020) is the big blind now; side two (980) shoves, side one shoves over is
    // not possible (only call): the 980 is matched.
    n.act(Side::Two, Action::To(980)).unwrap();
    n.act(Side::One, Action::Call).unwrap();
    assert_eq!(n.stacks[0] + n.stacks[1], 2000);
}

#[test]
fn the_blinds_double_and_whole_matches_end() {
    let m = Match::new(Settings { stack: 1000, small: 10, double_every: 10 }, 9);
    assert_eq!(m.blinds(1), (10, 20));
    assert_eq!(m.blinds(10), (10, 20));
    assert_eq!(m.blinds(11), (20, 40));
    assert_eq!(m.blinds(21), (40, 80));
    for seed in 0..60u64 {
        let mut m = Match::new(Settings::default(), seed);
        let mut x = seed.wrapping_add(11);
        let mut steps = 0;
        while !m.is_over() {
            if m.hand().ended.is_some() {
                m.next_hand();
                continue;
            }
            let side = m.hand().to_act;
            let legal = m.legal();
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let action = match x % 6 {
                0 if legal.fold => Action::Fold,
                1 | 2 if legal.raise.is_some() => {
                    let (least, most) = legal.raise.unwrap();
                    Action::To(least + ((x >> 8) as u32 % (most - least + 1)).min(most - least) / 3)
                }
                3 if legal.raise.is_some() => Action::To(legal.raise.unwrap().1),
                _ if legal.check => Action::Check,
                _ => Action::Call,
            };
            m.act(side, action).unwrap();
            assert_eq!(m.stacks[0] + m.stacks[1] + m.hand().total_pot(), 2000, "chips are never made or lost");
            steps += 1;
            assert!(steps < 20_000, "a match that never ends");
        }
        assert!(m.stacks.contains(&0) && m.stacks.contains(&2000));
    }
}
