//! The rules of Dots and Boxes, case by case.

use dots_core::{BoxAt, Dot, Game, Line, Outcome, Side};

fn line(text: &str) -> Line {
    Line::parse(text, 5).unwrap()
}

fn at(text: &str) -> BoxAt {
    let dot: Line = line(&format!("{text}-{}", next_col(text)));
    BoxAt { col: dot.from.col, row: dot.from.row }
}

/// "b1" → "c1": the dot to the right, to build a line from a name.
fn next_col(text: &str) -> String {
    let mut chars = text.chars();
    let col = chars.next().unwrap();
    format!("{}{}", (col as u8 + 1) as char, chars.as_str())
}

/// Draws `lines` in order, each by whoever's turn it is.
fn play(game: &mut Game, lines: &[&str]) {
    for l in lines {
        let side = game.turn().expect("a turn");
        game.draw(side, line(l)).unwrap();
    }
}

#[test]
fn lines_read_both_ways_and_loosely() {
    let across = Line { from: Dot { col: 0, row: 0 }, down: false };
    for text in ["a1-b1", "b1-a1", "B1 - A1", "a1 b1", " a1-b1 "] {
        assert_eq!(Line::parse(text, 5).unwrap(), across, "{text}");
    }
    assert_eq!(Line::parse("a1-a2", 5).unwrap(), Line { from: Dot { col: 0, row: 0 }, down: true });
    assert_eq!(line("c3-d3").to_string(), "c3-d3");
    assert_eq!(line("c4-c3").to_string(), "c3-c4");
    let why = |t: &str| Line::parse(t, 5).unwrap_err();
    assert!(why("a1-c1").contains("neighbours"), "{}", why("a1-c1"));
    assert!(why("a1-b2").contains("across or down"), "{}", why("a1-b2"));
    assert!(why("a1-a7").contains("no dot a7"), "{}", why("a1-a7"));
    assert!(why("x").contains("a1-b1"), "{}", why("x"));
}

#[test]
fn a_line_closing_a_box_earns_another() {
    let mut game = Game::new(5, Side::First).unwrap();
    play(&mut game, &["b1-c1", "b1-b2", "c1-c2"]);
    assert_eq!(game.turn(), Some(Side::Second));
    let drawn = game.draw(Side::Second, line("b2-c2")).unwrap();
    assert_eq!(drawn.boxes, vec![at("b1")]);
    assert!(drawn.again);
    assert_eq!(game.turn(), Some(Side::Second), "who closes a box draws again");
    assert_eq!(game.owner(at("b1")), Some(Side::Second));
    assert_eq!(game.score(Side::Second), 1);
}

#[test]
fn one_line_can_close_two_boxes() {
    let mut game = Game::new(5, Side::First).unwrap();
    // a1 and b1: everything but the line between them.
    play(&mut game, &["a1-b1", "a2-b2", "a1-a2", "b1-c1", "b2-c2", "c1-c2"]);
    let side = game.turn().unwrap();
    let drawn = game.draw(side, line("b1-b2")).unwrap();
    assert_eq!(drawn.boxes.len(), 2);
    assert_eq!(game.score(side), 2);
}

#[test]
fn the_turn_passes_on_a_line_that_closes_nothing() {
    let mut game = Game::new(5, Side::First).unwrap();
    let drawn = game.draw(Side::First, line("a1-b1")).unwrap();
    assert!(drawn.boxes.is_empty() && !drawn.again);
    assert_eq!(game.turn(), Some(Side::Second));
}

#[test]
fn refusals() {
    let mut game = Game::new(5, Side::First).unwrap();
    game.draw(Side::First, line("a1-b1")).unwrap();
    assert!(game.draw(Side::Second, line("b1-a1")).unwrap_err().contains("already"));
    assert!(game.draw(Side::First, line("c1-d1")).unwrap_err().contains("turn"));
    assert!(Game::new(8, Side::First).unwrap_err().contains("3 to 7"));
    assert!(Game::new(2, Side::First).unwrap_err().contains("3 to 7"));
    game.resign(Side::First);
    assert!(game.draw(Side::Second, line("c1-d1")).unwrap_err().contains("over"));
}

#[test]
fn the_end_and_the_count() {
    let mut game = Game::new(3, Side::First).unwrap();
    assert_eq!(game.open_lines().len(), 24);
    while game.outcome().is_none() {
        let side = game.turn().unwrap();
        let next = game.open_lines()[0];
        game.draw(side, next).unwrap();
    }
    let (first, second) = (game.score(Side::First), game.score(Side::Second));
    assert_eq!(first + second, 9);
    let winner = if first > second { Side::First } else { Side::Second };
    assert_eq!(game.outcome(), Some(Outcome::Won(winner)));
    assert_eq!(game.turn(), None);
}

#[test]
fn a_draw_when_the_boxes_are_even() {
    let mut draws = 0;
    for seed in 0..300u64 {
        let mut luck = game_luck::Luck::from_seed(seed);
        let mut game = Game::new(4, Side::First).unwrap();
        while game.outcome().is_none() {
            let open = game.open_lines();
            let pick = open[luck.below(open.len() as u64) as usize];
            game.draw(game.turn().unwrap(), pick).unwrap();
        }
        let even = game.score(Side::First) == game.score(Side::Second);
        assert_eq!(game.outcome() == Some(Outcome::Draw), even, "seed {seed}");
        draws += usize::from(even);
    }
    assert!(draws > 0, "300 random games on 4 by 4 and not one draw");
}

#[test]
fn undo_takes_a_line_back() {
    let mut game = Game::new(5, Side::First).unwrap();
    play(&mut game, &["b1-c1", "b1-b2", "c1-c2", "b2-c2"]);
    assert_eq!(game.owner(at("b1")), Some(Side::Second));
    let undone = game.undo().unwrap();
    assert_eq!(undone.line, line("b2-c2"));
    assert_eq!(game.owner(at("b1")), None);
    assert_eq!(game.turn(), Some(Side::Second));
    assert!(!game.is_drawn(line("b2-c2")));
    assert_eq!(game.moves().len(), 3);
}

#[test]
fn resigning_ends_it() {
    let mut game = Game::new(5, Side::First).unwrap();
    game.resign(Side::Second);
    assert_eq!(game.outcome(), Some(Outcome::Resigned(Side::Second)));
    assert_eq!(game.turn(), None);
}
