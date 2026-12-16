//! Durak at a table of two to four (`Table`): with two it plays move for move as `Game`; with
//! more, the attack goes clockwise, the others throw in after the leader, a pass goes to the next
//! player in turn, and whoever is left holding cards is the fool.

use durak_core::{Card, Game, Move, Outcome, Side, Table, TableOutcome, Variant};

fn c(text: &str) -> Card {
    Card::parse(text).unwrap()
}

/// A small, fixed stream of choices.
struct Picks(u64);

impl Picks {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

fn seat(side: Side) -> usize {
    side as usize
}

#[test]
fn with_two_it_plays_move_for_move_as_today() {
    for variant in [Variant::ThrowIn, Variant::Transfer] {
        for seed in 0..120u64 {
            let (mut game, _) = Game::new(variant, seed);
            let (mut table, _) = Table::new(variant, 2, seed);
            let mut picks = Picks(seed ^ 0x9e37);
            for step in 0..400 {
                assert_eq!(table.to_move(), game.to_move().map(seat), "seed {seed} step {step}: whose move");
                assert_eq!(table.hands[0], game.hands[0], "seed {seed} step {step}");
                assert_eq!(table.hands[1], game.hands[1], "seed {seed} step {step}");
                assert_eq!(table.table, game.table, "seed {seed} step {step}");
                assert_eq!(table.talon, game.talon, "seed {seed} step {step}");
                let Some(side) = game.to_move() else { break };
                let legal = game.legal();
                let mut theirs = table.legal();
                let mut ours = legal.clone();
                theirs.sort_by_key(|m| m.to_string());
                ours.sort_by_key(|m| m.to_string());
                assert_eq!(theirs, ours, "seed {seed} step {step}: the same moves");
                let mv = legal[picks.next(legal.len())];
                game.play(side, mv).unwrap();
                table.play(seat(side), mv).unwrap();
            }
            let expected = game.outcome.clone().map(|o| match o {
                Outcome::Fool(s) => TableOutcome::Fool(seat(s)),
                Outcome::Draw => TableOutcome::Draw,
                Outcome::Resigned(s) => TableOutcome::Resigned(seat(s)),
            });
            assert_eq!(table.outcome, expected, "seed {seed}: the same end");
        }
    }
}

#[test]
fn four_get_six_each_and_the_lowest_trump_leads() {
    let (table, _) = Table::new(Variant::ThrowIn, 4, 7);
    assert_eq!(table.hands.iter().map(Vec::len).collect::<Vec<_>>(), vec![6, 6, 6, 6]);
    assert_eq!(table.talon.len(), 12, "36 less 24, the trump under it");
    assert_eq!(table.talon[0], table.trump);
    let lowest = |h: &Vec<Card>| h.iter().filter(|c| c.suit == table.trump.suit).map(|c| c.rank).min();
    let leads = (0..4).filter_map(|s| lowest(&table.hands[s]).map(|r| (r, s))).min().map_or(0, |(_, s)| s);
    assert_eq!(table.leader, leads);
    assert_eq!(table.defender, (leads + 1) % 4, "the attack goes to the leader's left");
    assert_eq!(table.to_move(), Some(leads));
}

#[test]
fn the_others_throw_in_after_the_leader_is_done() {
    let mut table = Table::set_up(
        Variant::ThrowIn,
        "6c",
        &[&["7h", "Ks"], &["8h", "9h", "Qh", "As"], &["7d", "Kd"], &["7s", "Jd"]],
        &["6d", "6h", "6s", "8c"],
    );
    table.play(0, Move::Attack(c("7h"))).unwrap();
    table.play(1, Move::Beat { attack: c("7h"), with: c("9h") }).unwrap();
    // The leader has no 7 or 9 left: it is done by itself, and the next attacker clockwise
    // past the defender, seat 2, may throw in its 7.
    assert_eq!(table.to_move(), Some(2));
    assert!(table.legal().contains(&Move::Attack(c("7d"))));
    table.play(2, Move::Attack(c("7d"))).unwrap();
    assert_eq!(table.to_move(), Some(1), "the defender answers");
    table.play(1, Move::Take).unwrap();
    // Taking: the throwers may still add, the leader first; seat 3 adds its 7.
    assert_eq!(table.to_move(), Some(3));
    table.play(3, Move::Attack(c("7s"))).unwrap();
    // No one has a seven or a nine left: everyone is done by themselves, seat 1 picks up, and
    // the next attack skips them: seat 2 leads at seat 3.
    assert_eq!(table.hands[1].len(), 3 + 4);
    assert_eq!(table.leader, 2);
    assert_eq!(table.defender, 3);
}

#[test]
fn a_pass_goes_to_the_next_player_in_turn() {
    let mut table = Table::set_up(
        Variant::Transfer,
        "6c",
        &[&["7c", "Ks", "Kd"], &["7h", "9s", "Qd"], &["8d", "9d", "Td"], &["8s", "9c", "Tc"]],
        &["6d", "6h", "6s", "8c", "As"],
    );
    table.play(0, Move::Attack(c("7c"))).unwrap();
    assert!(table.legal().contains(&Move::Transfer(c("7h"))), "{:?}", table.legal());
    table.play(1, Move::Transfer(c("7h"))).unwrap();
    assert_eq!(table.leader, 1, "the one who passed attacks now");
    assert_eq!(table.defender, 2, "the player on their left defends both sevens");
    assert_eq!(table.to_move(), Some(2));
    assert!(table.legal().iter().all(|m| !matches!(m, Move::Transfer(_))), "seat 2 holds no seven");
}

#[test]
fn a_pass_needs_the_next_player_to_hold_enough() {
    // Seat 2 holds one card: it could not defend two sevens, so seat 1 may not pass.
    let mut short = Table::set_up(Variant::Transfer, "6c", &[&["7c", "Ks"], &["7h", "9s", "Qd"], &["8d"], &["8s", "9c", "Tc"]], &["6d", "6h"]);
    short.play(0, Move::Attack(c("7c"))).unwrap();
    assert!(short.legal().iter().all(|m| !matches!(m, Move::Transfer(_))), "{:?}", short.legal());
    let mut enough = Table::set_up(Variant::Transfer, "6c", &[&["7c", "Ks"], &["7h", "9s", "Qd"], &["8d", "Ad"], &["8s", "9c", "Tc"]], &["6d", "6h"]);
    enough.play(0, Move::Attack(c("7c"))).unwrap();
    assert!(enough.legal().contains(&Move::Transfer(c("7h"))), "{:?}", enough.legal());
}

#[test]
fn whoever_is_left_holding_cards_is_the_fool() {
    let mut table = Table::set_up(Variant::ThrowIn, "6c", &[&["7h"], &["9h"], &["Kd"]], &[]);
    table.play(0, Move::Attack(c("7h"))).unwrap();
    table.play(1, Move::Beat { attack: c("7h"), with: c("9h") }).unwrap();
    // Seats 0 and 1 are out of cards with the talon empty: seat 2 is the fool.
    assert_eq!(table.outcome, Some(TableOutcome::Fool(2)));
    assert_eq!(table.out, vec![0, 1]);
}

#[test]
fn random_games_of_three_and_four_end_with_every_card_kept() {
    for players in [3, 4] {
        for variant in [Variant::ThrowIn, Variant::Transfer] {
            for seed in 0..150u64 {
                let (mut table, _) = Table::new(variant, players, seed);
                let mut picks = Picks(seed.wrapping_mul(31) ^ players as u64);
                let mut steps = 0;
                while let Some(s) = table.to_move() {
                    let legal = table.legal();
                    assert!(!legal.is_empty(), "seed {seed}: seat {s} has a move");
                    assert_eq!(table.count(), 36, "seed {seed}: every card somewhere");
                    let mv = legal[picks.next(legal.len())];
                    table.play(s, mv).unwrap();
                    steps += 1;
                    assert!(steps < 3000, "seed {seed}: the game ends");
                }
                match table.outcome {
                    Some(TableOutcome::Fool(f)) => assert!(!table.out.contains(&f) && table.hands[f].len() > 0),
                    Some(TableOutcome::Draw) => {}
                    ref other => panic!("seed {seed}: {other:?}"),
                }
            }
        }
    }
}

#[test]
fn a_model_writes_moves_as_at_two() {
    let table = Table::set_up(Variant::Transfer, "6c", &[&["7c", "Ks"], &["7h", "9c", "Qd"], &["8d"]], &["6d"]);
    assert_eq!(table.read("7c").unwrap(), Move::Attack(c("7c")));
    let mut t = table.clone();
    t.play(0, Move::Attack(c("7c"))).unwrap();
    assert_eq!(t.read("9c").unwrap(), Move::Beat { attack: c("7c"), with: c("9c") });
    assert_eq!(t.read("transfer 7h").unwrap(), Move::Transfer(c("7h")));
    assert_eq!(t.read("take").unwrap(), Move::Take);
}
