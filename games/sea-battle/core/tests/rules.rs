//! The rules of sea battle, case by case.

use sea_battle_core::{Fleet, Game, Mark, Ship, ShipKind, ShotError, ShotResult, Side, Square, Waters};

fn sq(name: &str) -> Square {
    Square::parse(name).unwrap()
}

fn ship(kind: ShipKind, at: &str, down: bool) -> Ship {
    Ship { kind, at: sq(at), down }
}

fn classic_a() -> Waters {
    Waters::with(
        Fleet::Classic,
        vec![
            ship(ShipKind::Carrier, "a1", false),
            ship(ShipKind::Battleship, "a2", false),
            ship(ShipKind::Cruiser, "j1", true),
            ship(ShipKind::Submarine, "e5", true),
            ship(ShipKind::Destroyer, "h9", false),
        ],
    )
    .expect("a classic fleet; ships may touch")
}

fn ready(mut game: Game) -> Game {
    game.set_ready(Side::One);
    game.set_ready(Side::Two);
    game
}

#[test]
fn squares_read_and_write() {
    assert_eq!(sq("a1"), Square::new(0, 0));
    assert_eq!(sq("J10"), Square::new(9, 9));
    assert_eq!(sq(" e5 ").to_string(), "e5");
    for bad in ["k1", "a0", "a11", "5e", "", "aa"] {
        assert!(Square::parse(bad).is_none(), "{bad}");
    }
    assert_eq!(sq("a1").around().count(), 3);
    assert_eq!(sq("e5").around().count(), 8);
}

#[test]
fn fleets_are_laid_out_by_their_rules() {
    // Classic ships may touch; ten ships may not, not even at a corner.
    assert!(Waters::with(
        Fleet::Ten,
        vec![
            ship(ShipKind::Four, "a1", false),
            ship(ShipKind::Three, "b2", false),
            ship(ShipKind::Three, "a4", false),
            ship(ShipKind::Two, "a6", false),
            ship(ShipKind::Two, "a8", false),
            ship(ShipKind::Two, "a10", false),
            ship(ShipKind::One, "j1", false),
            ship(ShipKind::One, "j3", false),
            ship(ShipKind::One, "j5", false),
            ship(ShipKind::One, "j7", false),
        ],
    )
    .is_none());
    // Overlapping, off the waters, or the wrong ships: refused.
    assert!(Waters::with(Fleet::Classic, vec![ship(ShipKind::Carrier, "g1", false)]).is_none());
    let mut wrong = classic_a().ships;
    wrong[4] = ship(ShipKind::Destroyer, "a1", true);
    assert!(Waters::with(Fleet::Classic, wrong).is_none());
    // Random layouts always keep the rules.
    for seed in 0..200 {
        for fleet in [Fleet::Classic, Fleet::Ten] {
            let waters = Waters::random(fleet, seed);
            assert!(waters.is_valid(), "{fleet:?} {seed}");
            let squares: usize = waters.ships.iter().map(|s| s.kind.len() as usize).sum();
            assert_eq!(squares, if fleet == Fleet::Classic { 17 } else { 20 });
        }
    }
}

#[test]
fn a_ship_may_be_moved_before_the_first_shot_only() {
    let mut game = Game::with_waters(classic_a(), classic_a(), 1);
    let waters = game.waters_mut(Side::One).unwrap();
    // The destroyer from h9 to d10 across: free water.
    assert!(waters.move_ship(4, ship(ShipKind::Destroyer, "c10", false)));
    // Onto the carrier: refused.
    assert!(!waters.move_ship(4, ship(ShipKind::Destroyer, "a1", true)));
    game = ready(game);
    assert!(game.waters_mut(Side::One).is_none());
}

#[test]
fn shots_miss_hit_and_sink() {
    let mut game = ready(Game::with_waters(classic_a(), classic_a(), 1));
    assert_eq!(game.turn(), Side::One);
    assert_eq!(game.shoot(Side::One, sq("e1")).unwrap(), ShotResult::Hit);
    // One shot a turn in the classic fleet, hit or not.
    assert_eq!(game.turn(), Side::Two);
    assert_eq!(game.shoot(Side::One, sq("f1")), Err(ShotError::NotYourTurn));
    assert_eq!(game.shoot(Side::Two, sq("c5")).unwrap(), ShotResult::Miss);
    assert_eq!(game.shoot(Side::One, sq("e1")), Err(ShotError::AlreadyShot(sq("e1"))));
    assert_eq!(game.shoot(Side::One, sq("h9")).unwrap(), ShotResult::Hit);
    game.shoot(Side::Two, sq("c6")).unwrap();
    // The destroyer's second square sinks it.
    assert_eq!(game.shoot(Side::One, sq("i9")).unwrap(), ShotResult::Sunk(4));
    let theirs = game.waters(Side::Two);
    assert_eq!(theirs.mark(sq("h9")), Mark::Sunk);
    assert_eq!(theirs.mark(sq("e1")), Mark::Hit);
    assert_eq!(theirs.mark(sq("c5")), Mark::Unknown);
    assert_eq!(game.waters(Side::One).mark(sq("c5")), Mark::Miss);
    assert!(game.waters(Side::Two).ascii(false).contains("#"));
}

#[test]
fn ten_ships_shoot_again_after_a_hit() {
    let ten = || Waters::random(Fleet::Ten, 9);
    let mut game = ready(Game::with_waters(ten(), ten(), 1));
    let target = game.waters(Side::Two).ships[0].at;
    assert!(game.shoot(Side::One, target).unwrap().is_hit());
    assert_eq!(game.turn(), Side::One);
    let empty = Square::all().find(|&s| game.waters(Side::Two).ship_at(s).is_none()).unwrap();
    assert!(game.shoot(Side::One, empty).unwrap().is_miss());
    assert_eq!(game.turn(), Side::Two);
}

#[test]
fn no_shot_before_both_fleets_are_ready() {
    let mut game = Game::new(Fleet::Classic, 3);
    game.set_ready(Side::Two);
    assert_eq!(game.shoot(Side::One, sq("a1")), Err(ShotError::NotReady(Side::One)));
    assert!(game.shuffle(Side::One, 4));
    assert!(!game.shuffle(Side::Two, 4));
    game.set_ready(Side::One);
    assert!(game.shoot_text(Side::One, "A1").is_ok());
    assert!(matches!(game.shoot_text(Side::Two, "z9"), Err(ShotError::Unreadable(_))));
}

#[test]
fn sinking_every_ship_wins_and_undo_and_resign_work() {
    for fleet in [Fleet::Classic, Fleet::Ten] {
        let mut game = ready(Game::new(fleet, 11));
        game.set_first(Side::Two);
        assert_eq!(game.turn(), Side::Two);
        let mut i = 0usize;
        while !game.is_over() {
            let side = game.turn();
            // Each side shoots the squares in order: the game always ends.
            let open = game.open_squares(side);
            let at = open[(i * 7) % open.len()];
            game.shoot(side, at).unwrap();
            i += 1;
            assert!(i < 400);
        }
        let outcome = game.outcome().unwrap();
        assert!(game.waters(outcome.winner.other()).all_sunk());
        let last = game.undo().unwrap();
        assert!(!game.is_over());
        assert_eq!(game.turn(), last.side);
        assert!(game.resign(Side::One));
        assert_eq!(game.outcome().unwrap().winner, Side::Two);
        assert!(game.outcome().unwrap().resigned);
    }
}

#[test]
fn a_fleet_is_read_from_spans() {
    let waters = Waters::read(Fleet::Classic, "a1-a5, c1-c4, e1-e3; G1-G3 i1-i2").unwrap();
    assert!(waters.is_valid());
    let carrier = waters.ships[0];
    assert_eq!((carrier.kind.len(), carrier.at, carrier.down), (5, Square::parse("a1").unwrap(), true));
    // A span may be written from either end, and across: c3 to f3.
    let waters = Waters::read(Fleet::Classic, "a5-a1, f3-c3, a7-c7, e9-g9, j1 - j2").unwrap();
    let battleship = waters.ships[1];
    assert_eq!((battleship.kind.len(), battleship.at, battleship.down), (4, Square::parse("c3").unwrap(), false));
    // The two ships of three squares are told apart by the order written.
    assert_ne!(waters.ships[2].kind, waters.ships[3].kind);
    // Ships of one square in the ten fleet are written alone.
    let ten = Waters::read(Fleet::Ten, "a1-d1, a3-c3, a5-c5, a7-b7, a9-b9, d9-e9, g1, g3, g5, g7").unwrap();
    assert_eq!(ten.ships.len(), 10);
}

#[test]
fn a_fleet_that_breaks_the_rules_is_refused_with_why() {
    let why = |fleet, text| Waters::read(fleet, text).unwrap_err();
    let e = why(Fleet::Classic, "a1-a5, c1-c4, e1-e3, g1-g3");
    assert!(e.contains("5 ships") && e.contains("4"), "{e}");
    let e = why(Fleet::Classic, "a1-a5, c1-c4, e1-e3, g1-g3, i1-i3");
    assert!(e.contains("5, 4, 3, 3, 2"), "{e}");
    let e = why(Fleet::Classic, "a1-b2, c1-c4, e1-e3, g1-g3, i1-i2");
    assert!(e.contains("a1-b2") && e.contains("straight"), "{e}");
    let e = why(Fleet::Classic, "a1-a5, a3-d3, e1-e3, g1-g3, i1-i2");
    assert!(e.contains("a3"), "the square they share is named: {e}");
    let e = why(Fleet::Classic, "a1-a5, c1-c4, e1-e3, g1-g3, k1-k2");
    assert!(e.contains("k1"), "{e}");
    let e = why(Fleet::Ten, "a1-d1, a2-c2, a5-c5, a7-b7, a9-b9, d9-e9, g1, g3, g5, g7");
    assert!(e.contains("touch"), "{e}");
}

#[test]
fn a_side_lays_out_its_fleet_only_before_it_is_ready() {
    let mut game = Game::new(Fleet::Classic, 7);
    let own = Waters::read(Fleet::Classic, "a1-a5, c1-c4, e1-e3, g1-g3, i1-i2").unwrap();
    assert!(game.place(Side::Two, own.clone()));
    assert_eq!(game.waters(Side::Two), &own);
    game.set_ready(Side::Two);
    let other = Waters::read(Fleet::Classic, "a6-a10, c6-c9, e6-e8, g6-g8, i6-i7").unwrap();
    assert!(!game.place(Side::Two, other.clone()), "a fleet is final once ready");
    assert!(!game.place(Side::One, Waters::read(Fleet::Ten, "a1-d1, a3-c3, a5-c5, a7-b7, a9-b9, d9-e9, g1, g3, g5, g7").unwrap()), "another fleet's ships are refused");
    assert!(game.place(Side::One, other));
}
