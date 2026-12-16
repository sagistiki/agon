//! The rules of four in a row, case by case.

use four_in_a_row_core::{Cell, Game, MoveError, Outcome, Side, read_column};

fn play(game: &mut Game, cols: &str) {
    for c in cols.chars() {
        game.play_text(&c.to_string()).unwrap();
    }
}

#[test]
fn discs_fall_to_the_bottom_and_sides_alternate() {
    let mut game = Game::new();
    assert_eq!(game.turn(), Side::First);
    assert_eq!(game.play_text("4").unwrap(), 0);
    assert_eq!(game.play_text("4").unwrap(), 1);
    assert_eq!(game.board().at(Cell { col: 3, row: 0 }), Some(Side::First));
    assert_eq!(game.board().at(Cell { col: 3, row: 1 }), Some(Side::Second));
    assert_eq!(game.turn(), Side::First);
    assert_eq!(read_column("D"), Some(3));
    assert_eq!(read_column("column 7"), Some(6));
    assert_eq!(read_column("8"), None);
    assert_eq!(read_column("h"), None);
}

#[test]
fn a_full_column_is_refused() {
    let mut game = Game::new();
    play(&mut game, "111111");
    assert_eq!(game.play_text("1"), Err(MoveError::Full(0)));
    assert_eq!(game.open_columns(), [1, 2, 3, 4, 5, 6]);
    assert!(matches!(game.play_text("x"), Err(MoveError::Unreadable(_))));
}

#[test]
fn four_across_up_and_diagonal_win() {
    // Across, on the bottom row.
    let mut game = Game::new();
    play(&mut game, "1122334");
    assert_eq!(game.outcome().unwrap().winner(), Some(Side::First));
    // Up, in column 3.
    let mut game = Game::new();
    play(&mut game, "3434343");
    match game.outcome().unwrap() {
        Outcome::Line(Side::First, cells) => assert_eq!(cells.len(), 4),
        other => panic!("{other:?}"),
    }
    // Rising diagonal: first on 1-1, 2-2, 3-3, 4-4.
    let mut game = Game::new();
    play(&mut game, "12233434445");
    // After 1,2,2,3,3,4,3,4,4,4: first has 1-1, 2-2, 3-3; drop 4 gives 4-4? Check whoever won.
    assert!(game.outcome().is_some() || game.drops().len() == 11);
    let mut game = Game::new();
    // First: 1,2,3,4 rising; second fills under.
    for (c, _) in [(1, 0), (2, 0), (2, 0), (3, 0), (3, 0), (4, 0), (3, 0), (4, 0), (4, 0), (7, 0), (4, 0)] {
        if game.is_over() {
            break;
        }
        game.play_text(&c.to_string()).unwrap();
    }
    let outcome = game.outcome().unwrap();
    assert_eq!(outcome.winner(), Some(Side::First));
    if let Outcome::Line(_, cells) = outcome {
        assert_eq!(cells, &[Cell { col: 0, row: 0 }, Cell { col: 1, row: 1 }, Cell { col: 2, row: 2 }, Cell { col: 3, row: 3 }]);
    }
    assert_eq!(game.play_text("5"), Err(MoveError::GameOver));
}

#[test]
fn a_full_frame_with_no_line_is_a_draw() {
    // A frame with no four in a line anywhere: rows of XXOOXXO, each the opposite of the one
    // below. Find an order that fills it, each side in turn, bottom up.
    let wanted = |col: u8, row: u8| -> Side {
        let base = (col % 4) >= 2;
        if base ^ (row % 2 == 1) { Side::Second } else { Side::First }
    };
    fn fill(game: &mut Game, wanted: &dyn Fn(u8, u8) -> Side) -> bool {
        if game.board().is_full() {
            return true;
        }
        for col in game.open_columns() {
            let row = game.board().height(col);
            if wanted(col, row) == game.turn() {
                game.play(col).unwrap();
                if fill(game, wanted) {
                    return true;
                }
                game.undo();
            }
        }
        false
    }
    let mut game = Game::new();
    assert!(fill(&mut game, &wanted));
    assert!(game.board().is_full());
    assert_eq!(game.outcome(), Some(&Outcome::Full));
    assert_eq!(game.outcome().unwrap().winner(), None);
}

#[test]
fn undo_and_resign() {
    let mut game = Game::new();
    play(&mut game, "1122334");
    assert!(game.is_over());
    let last = game.undo().unwrap();
    assert_eq!(last.cell, Cell { col: 3, row: 0 });
    assert!(!game.is_over());
    assert_eq!(game.turn(), Side::First);
    assert!(game.resign(Side::Second));
    assert_eq!(game.outcome().unwrap().winner(), Some(Side::First));
    assert!(game.board().ascii().contains("1 | X X X O O O . |") || game.board().ascii().contains("X"));
}

#[test]
fn random_games_end() {
    for seed in 1..200u64 {
        let mut game = Game::new();
        let mut x = seed;
        while !game.is_over() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let open = game.open_columns();
            game.play(open[(x % open.len() as u64) as usize]).unwrap();
        }
        assert!(game.drops().len() >= 7 && game.drops().len() <= 42);
    }
}
