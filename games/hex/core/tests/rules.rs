//! The rules of Hex, case by case.

use hex_core::{Cell, Colour, Game, Move, Outcome};

fn cell(t: &str) -> Cell {
    Cell::parse(t, 11).unwrap()
}

/// Plays `moves` in order, each by whoever's turn it is.
fn play(game: &mut Game, moves: &[&str]) {
    for m in moves {
        let colour = game.turn().expect("a turn");
        game.play(colour, Move::parse(m, game.n()).unwrap()).unwrap();
    }
}

#[test]
fn cells_read_and_neighbours() {
    assert_eq!(cell("f6"), Cell { col: 5, row: 5 });
    assert_eq!(cell(" F6 "), cell("f6"));
    assert_eq!(cell("k11").to_string(), "k11");
    assert!(Cell::parse("l1", 11).unwrap_err().contains("a to k"));
    assert!(Cell::parse("a12", 11).unwrap_err().contains("1 to 11"));
    let names = |c: Cell| {
        let mut v: Vec<String> = c.neighbours(11).iter().map(ToString::to_string).collect();
        v.sort();
        v
    };
    assert_eq!(names(cell("a1")), ["a2", "b1"]);
    assert_eq!(names(cell("k1")), ["j1", "j2", "k2"]);
    assert_eq!(names(cell("f6")), ["e6", "e7", "f5", "f7", "g5", "g6"]);
    assert_eq!(names(cell("a11")), ["a10", "b10", "b11"]);
    assert_eq!(names(cell("k11")), ["j11", "k10"]);
    assert_eq!(names(cell("a5")), ["a4", "a6", "b4", "b5"]);
}

#[test]
fn a_chain_must_touch_both_sides() {
    let mut game = Game::new(11, Colour::Red, false).unwrap();
    // Red down column f, blue far away on column a; red stops one short.
    for r in 1..=10 {
        play(&mut game, &[&format!("f{r}"), &format!("a{r}")]);
    }
    assert_eq!(game.outcome(), None, "f1 to f10 touches only the top");
    play(&mut game, &["f11"]);
    assert_eq!(game.outcome(), Some(Outcome::Won(Colour::Red)));
    let chain: Vec<String> = game.chain().unwrap().iter().map(ToString::to_string).collect();
    assert_eq!(chain.first().map(String::as_str), Some("f1"));
    assert_eq!(chain.last().map(String::as_str), Some("f11"));
    assert_eq!(chain.len(), 11);
}

#[test]
fn two_groups_touching_one_side_each_do_not_win() {
    let mut game = Game::new(11, Colour::Red, false).unwrap();
    for (r, b) in [("c1", "a1"), ("c2", "a2"), ("c3", "a3"), ("h9", "a4"), ("h10", "a5"), ("h11", "a6")] {
        play(&mut game, &[r, b]);
    }
    assert_eq!(game.outcome(), None);
}

#[test]
fn the_chain_is_the_shortest_path() {
    let mut game = Game::new(11, Colour::Red, false).unwrap();
    // A dead-end branch off f3 (g3, h3) and the column f1..f11.
    let blue = ["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "a10", "a11", "b1", "b2"];
    let red = ["f1", "f2", "f3", "g3", "h3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11"];
    for (r, b) in red.iter().zip(blue) {
        if game.outcome().is_some() {
            break;
        }
        play(&mut game, &[r]);
        if game.outcome().is_none() {
            play(&mut game, &[b]);
        }
    }
    assert_eq!(game.outcome(), Some(Outcome::Won(Colour::Red)));
    let chain: Vec<String> = game.chain().unwrap().iter().map(ToString::to_string).collect();
    assert!(!chain.contains(&"h3".to_owned()) && !chain.contains(&"g3".to_owned()), "{chain:?}");
    assert_eq!(chain.len(), 11);
}

#[test]
fn blue_joins_left_and_right() {
    let mut game = Game::new(11, Colour::Blue, false).unwrap();
    for c in "abcdefghijk".chars() {
        let red = format!("{c}1");
        play(&mut game, &[&format!("{c}6")]);
        if game.outcome().is_none() {
            play(&mut game, &[&red]);
        }
    }
    assert_eq!(game.outcome(), Some(Outcome::Won(Colour::Blue)));
    assert_eq!(game.chain().unwrap()[0].to_string(), "a6");
}

#[test]
fn swap_mirrors_and_gives_the_turn_back() {
    let mut game = Game::new(11, Colour::Red, true).unwrap();
    play(&mut game, &["c2"]);
    assert!(game.may_swap());
    game.play(Colour::Blue, Move::Swap).unwrap();
    assert_eq!(game.stone(cell("c2")), None);
    assert_eq!(game.stone(cell("b3")), Some(Colour::Blue));
    assert_eq!(game.turn(), Some(Colour::Red));
    assert_eq!(game.last(), Some(cell("b3")));
}

#[test]
fn swap_only_when_allowed() {
    let mut game = Game::new(11, Colour::Red, true).unwrap();
    assert!(game.play(Colour::Red, Move::Swap).unwrap_err().contains("swap"), "not as the first move");
    play(&mut game, &["c2", "d4"]);
    assert!(!game.may_swap());
    assert!(game.play(Colour::Red, Move::Swap).is_err(), "not as the third move");
    assert_eq!(game.moves().len(), 2, "a refused move changes nothing");
    let mut off = Game::new(11, Colour::Red, false).unwrap();
    play(&mut off, &["c2"]);
    assert!(off.play(Colour::Blue, Move::Swap).unwrap_err().contains("off"));
}

#[test]
fn undo_takes_back_a_swap() {
    let mut game = Game::new(11, Colour::Red, true).unwrap();
    play(&mut game, &["c2", "swap"]);
    assert_eq!(game.undo(), Some((Colour::Blue, Move::Swap)));
    assert_eq!(game.stone(cell("c2")), Some(Colour::Red));
    assert_eq!(game.stone(cell("b3")), None);
    assert!(game.may_swap());
}

#[test]
fn refusals() {
    let mut game = Game::new(11, Colour::Red, false).unwrap();
    play(&mut game, &["f6"]);
    assert!(game.play(Colour::Blue, Move::Place(cell("f6"))).unwrap_err().contains("taken"));
    assert!(game.play(Colour::Red, Move::Place(cell("e5"))).unwrap_err().contains("turn"));
    assert!(Game::new(10, Colour::Red, true).unwrap_err().contains("9, 11 or 13"));
    game.resign(Colour::Blue);
    assert!(game.play(Colour::Red, Move::Place(cell("a1"))).unwrap_err().contains("over"));
}

#[test]
fn a_full_board_always_has_a_winner() {
    for seed in 0..50u64 {
        let mut luck = game_luck::Luck::from_seed(seed);
        let mut game = Game::new(9, Colour::Red, false).unwrap();
        while game.outcome().is_none() {
            let empty: Vec<Cell> = (0..9u8).flat_map(|r| (0..9u8).map(move |c| Cell { col: c, row: r })).filter(|c| game.stone(*c).is_none()).collect();
            assert!(!empty.is_empty(), "seed {seed}: the board filled with no winner");
            let pick = empty[luck.below(empty.len() as u64) as usize];
            game.play(game.turn().unwrap(), Move::Place(pick)).unwrap();
        }
        assert!(matches!(game.outcome(), Some(Outcome::Won(_))));
    }
}

#[test]
fn resigning_ends_it() {
    let mut game = Game::new(11, Colour::Red, true).unwrap();
    game.resign(Colour::Red);
    assert_eq!(game.outcome(), Some(Outcome::Resigned(Colour::Red)));
    assert_eq!(game.turn(), None);
}
