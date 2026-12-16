use mancala_core::{Board, Game, Outcome, PITS, Side, Spot};

#[test]
fn the_start() {
    let g = Game::new(4);
    assert_eq!(g.board().total(), 48);
    assert_eq!(g.turn(), Side::First);
    assert_eq!(g.legal(), vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn sowing_and_another_turn() {
    let mut g = Game::new(4);
    // From the third pit: pits 4, 5, 6 and the store. The last stone in the store: again.
    let s = g.play_text("3").unwrap();
    assert_eq!(s.path, vec![Spot::Pit(Side::First, 3), Spot::Pit(Side::First, 4), Spot::Pit(Side::First, 5), Spot::Store(Side::First)]);
    assert!(s.again);
    assert_eq!(g.turn(), Side::First);
    // From the sixth pit (now five): the store, then the other row.
    let s = g.play_text("6").unwrap();
    assert_eq!(s.path[0], Spot::Store(Side::First));
    assert_eq!(s.path[1], Spot::Pit(Side::Second, 0));
    assert!(!s.again);
    assert_eq!(g.turn(), Side::Second);
    assert_eq!(g.board().total(), 48);
}

#[test]
fn the_other_store_is_skipped() {
    let mut g = Game::new(4);
    // Twenty stones in the first player's last pit go round once and more.
    let mut b = Board::new(0);
    b.pits[0][5] = 20;
    b.pits[1][0] = 1;
    let mut game = game_with(b, Side::First);
    let s = game.play(5).unwrap();
    assert!(!s.path.contains(&Spot::Store(Side::Second)), "the other store is skipped");
    assert!(s.path.contains(&Spot::Pit(Side::First, 5)), "the pit sown from gets a stone on the way round");
    assert_eq!(s.path.len(), 20);
    let _ = g.play(0);
}

fn game_with(board: Board, turn: Side) -> Game {
    Game::from_board(board, turn)
}

#[test]
fn a_capture() {
    let mut b = Board::new(0);
    b.pits[0][0] = 1; // sows into pit 2, which is empty
    b.pits[1][4] = 5; // opposite the first player's pit 2 (index 1)
    b.pits[1][0] = 2;
    let mut g = game_with(b, Side::First);
    let s = g.play(0).unwrap();
    assert_eq!(s.capture, Some((Spot::Pit(Side::First, 1), Spot::Pit(Side::Second, 4), 5)));
    assert_eq!(g.board().stores[0], 6);
    assert_eq!(g.board().pits[1][4], 0);
}

#[test]
fn no_capture_from_an_empty_opposite() {
    let mut b = Board::new(0);
    b.pits[0][0] = 1;
    b.pits[1][0] = 3;
    let mut g = game_with(b, Side::First);
    let s = g.play(0).unwrap();
    assert_eq!(s.capture, None);
    assert_eq!(g.board().pits[0][1], 1);
}

#[test]
fn the_end_sweeps_the_rest() {
    let mut b = Board::new(0);
    b.pits[0][5] = 1; // the last stone of the first side goes to its store
    b.pits[1][2] = 4;
    b.stores = [10, 9];
    let mut g = game_with(b, Side::First);
    let s = g.play(5).unwrap();
    assert_eq!(s.swept, Some([0, 4]));
    assert_eq!(g.outcome(), Some(&Outcome::Stores { winner: Some(Side::Second), first: 11, second: 13 }));
    assert!(!s.again, "no turn after the end");
}

#[test]
fn whole_games_keep_every_stone_and_end() {
    for stones in 3..=6u8 {
        for seed in 0..40u64 {
            let mut g = Game::new(stones);
            let mut x = seed.wrapping_mul(2862933555777941757).wrapping_add(stones as u64);
            let mut n = 0;
            while !g.is_over() {
                let legal = g.legal();
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                g.play(legal[(x as usize) % legal.len()]).unwrap();
                assert_eq!(g.board().total(), stones as u32 * 2 * PITS as u32);
                n += 1;
                assert!(n < 1000);
            }
            // Taking every move back returns to the start.
            while g.undo().is_some() {}
            assert_eq!(g.board(), &Board::new(stones));
        }
    }
}
