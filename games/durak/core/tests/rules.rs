use durak_core::{Card, Game, Happening, Move, Outcome, Side, Variant};

fn c(text: &str) -> Card {
    Card::parse(text).unwrap()
}

#[test]
fn the_deal() {
    let (g, happened) = Game::new(Variant::ThrowIn, 7);
    assert_eq!(g.hands[0].len(), 6);
    assert_eq!(g.hands[1].len(), 6);
    assert_eq!(g.talon.len(), 24);
    assert_eq!(g.talon[0], g.trump, "the trump lies at the bottom of the talon");
    assert_eq!(g.count(), 36);
    assert!(g.hands.iter().flatten().all(|c| c.rank >= 6));
    // The lowest trump attacks first.
    let lowest = |s: usize| g.hands[s].iter().filter(|c| c.suit == g.trump.suit).map(|c| c.rank).min();
    if let (Some(a), Some(b)) = (lowest(0), lowest(1)) {
        assert_eq!(g.attacker, if a < b { Side::One } else { Side::Two });
    }
    assert!(matches!(happened[0], Happening::Dealt { .. }));
}

#[test]
fn beating() {
    let (mut g, _) = Game::new(Variant::ThrowIn, 7);
    g.trump = c("6h");
    assert!(g.beats(c("9s"), c("7s")));
    assert!(!g.beats(c("7s"), c("9s")));
    assert!(!g.beats(c("As"), c("7d")), "another suit does not beat");
    assert!(g.beats(c("6h"), c("As")), "any trump beats a plain card");
    assert!(!g.beats(c("6h"), c("7h")), "a trump only by a higher trump");
    assert!(g.beats(c("8h"), c("7h")));
}

/// A game set up by hand: who holds what, and an empty talon unless given.
fn table(one: &str, two: &str, trump: &str, talon: &str) -> Game {
    let (mut g, _) = Game::new(Variant::ThrowIn, 1);
    let hand = |s: &str| s.split_whitespace().map(c).collect::<Vec<_>>();
    g.hands = [hand(one), hand(two)];
    g.trump = c(trump);
    g.talon = hand(talon);
    g.discard = Vec::new();
    g.attacker = Side::One;
    g.bouts = 1;
    g
}

#[test]
fn a_bout_beaten_and_discarded() {
    let mut g = table("7s 7d Kc", "9s 8d Ac", "6h", "Th Jh");
    g.play(Side::One, Move::Attack(c("7s"))).unwrap();
    assert_eq!(g.to_move(), Some(Side::Two));
    g.play(Side::Two, g.read("9s").unwrap()).unwrap();
    // The attacker throws in a seven, the only rank they hold that is on the table.
    assert_eq!(g.attacks(), vec![c("7d")]);
    g.play(Side::One, g.read("7d").unwrap()).unwrap();
    // The attacker has no seven, nine or eight left: the bout ends by itself.
    let happened = g.play(Side::Two, g.read("8d on 7d").unwrap()).unwrap();
    assert!(matches!(happened[1], Happening::Discarded { .. }), "{happened:?}");
    assert_eq!(g.discard.len(), 4);
    assert_eq!(g.attacker, Side::Two, "the defender who beat everything attacks next");
    assert_eq!(g.hands[0].len(), 3, "the attacker drew first");
    assert_eq!(g.hands[1].len(), 1);
}

#[test]
fn taking_and_throwing_in_after() {
    let mut g = table("7s 7d 9c", "8s 6c Ac", "6h", "");
    g.play(Side::One, Move::Attack(c("7s"))).unwrap();
    g.play(Side::Two, Move::Take).unwrap();
    assert_eq!(g.to_move(), Some(Side::One), "the attacker may still throw in");
    g.play(Side::One, Move::Attack(c("7d"))).unwrap();
    // No more sevens: the bout ends by itself and the defender picks up.
    assert!(g.table.is_empty());
    assert_eq!(g.hands[1].len(), 5);
    assert_eq!(g.attacker, Side::One, "after a take the same side attacks");
}

#[test]
fn never_more_unbeaten_than_the_defender_holds() {
    let mut g = table("7s 7d 7c 7h", "Ac", "6h", "");
    g.play(Side::One, Move::Attack(c("7s"))).unwrap();
    g.play(Side::Two, Move::Take).unwrap();
    // The defender holds one card: one unbeaten card is all they may be given, so the bout
    // ends at once and they pick up that one.
    assert!(g.table.is_empty());
    assert_eq!(g.hands[0].len(), 3);
    assert_eq!(g.hands[1].len(), 2);
}

#[test]
fn the_fool() {
    let mut g = table("7s", "9s 6c", "6h", "");
    g.play(Side::One, Move::Attack(c("7s"))).unwrap();
    let happened = g.play(Side::Two, Move::Beat { attack: c("7s"), with: c("9s") }).unwrap();
    // The attacker has nothing left: the bout ends, the talon is empty, Two holds a card.
    assert_eq!(g.outcome, Some(Outcome::Fool(Side::Two)));
    assert!(happened.iter().any(|h| matches!(h, Happening::Over(_))));
}

#[test]
fn transfer() {
    let (mut g, _) = Game::new(Variant::Transfer, 1);
    let hand = |s: &str| s.split_whitespace().map(c).collect::<Vec<_>>();
    g.hands = [hand("7s Kd Qd"), hand("7c 8c 9c")];
    g.trump = c("6h");
    g.talon = Vec::new();
    g.attacker = Side::One;
    g.bouts = 1;
    g.play(Side::One, Move::Attack(c("7s"))).unwrap();
    assert_eq!(g.transfers(), vec![c("7c")]);
    g.play(Side::Two, g.read("transfer 7c").unwrap()).unwrap();
    assert_eq!(g.attacker, Side::Two);
    assert_eq!(g.to_move(), Some(Side::One), "the first attacker now defends both sevens");
    assert_eq!(g.table.len(), 2);
}

#[test]
fn whole_games_end_and_keep_every_card() {
    for seed in 0..60u64 {
        let variant = if seed % 2 == 0 { Variant::ThrowIn } else { Variant::Transfer };
        let (mut g, _) = Game::new(variant, seed);
        let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut steps = 0;
        while !g.is_over() {
            let side = g.to_move().unwrap();
            let legal = g.legal();
            assert!(!legal.is_empty());
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            // Mostly beat or attack; take now and then.
            let mv = legal[(x as usize) % legal.len()];
            g.play(side, mv).unwrap();
            assert_eq!(g.count(), 36);
            steps += 1;
            assert!(steps < 2000, "the game should end");
        }
    }
}
