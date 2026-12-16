//! The rules of Go in Agon, case by case: points, captures, suicide, ko and superko, handicap,
//! area scoring, and undo.

use go_core::{Game, Move, Outcome, Point, Stone, handicap_points, star_points};

fn p(text: &str, n: u8) -> Point {
    Point::parse(text, n).unwrap()
}

fn names(points: &[Point]) -> Vec<String> {
    let mut v: Vec<String> = points.iter().map(ToString::to_string).collect();
    v.sort();
    v
}

/// Plays `moves` in order, each by whoever's turn it is; panics on a refusal.
fn play(game: &mut Game, moves: &[&str]) {
    for m in moves {
        let colour = game.turn().expect("a turn");
        let mv = Move::parse(m, game.n()).unwrap();
        game.play(colour, mv).unwrap_or_else(|e| panic!("{m}: {e}"));
    }
}

/// A 9 by 9 board from a picture whose last rows are the ones given (row 1 at the bottom).
fn nine(bottom: &[&str], to_move: Stone) -> Game {
    let mut rows = vec![". . . . . . . . ."; 9 - bottom.len()];
    rows.extend_from_slice(bottom);
    Game::from_rows(&rows, to_move).unwrap()
}

#[test]
fn points_are_read_without_the_letter_i() {
    assert_eq!(p("D4", 19), Point { col: 3, row: 3 });
    assert_eq!(p(" q16 ", 19), Point { col: 15, row: 15 });
    assert_eq!(p("d 4", 19), p("D4", 19));
    assert_eq!(p("J9", 9), Point { col: 8, row: 8 });
    assert_eq!(p("T19", 19).to_string(), "T19");
    assert_eq!(Point { col: 8, row: 0 }.to_string(), "J1");
    let refused = Point::parse("I9", 9).unwrap_err();
    assert!(refused.contains("no column I") && refused.contains("J"), "{refused}");
    assert!(Point::parse("K1", 9).unwrap_err().contains("A to J"), "a 9 board ends at J");
    assert!(Point::parse("A20", 19).is_err());
    assert!(Point::parse("A0", 19).is_err());
    assert!(Point::parse("", 19).is_err());
    assert!(Point::parse("44", 19).is_err());
    for col in 0..19 {
        let at = Point { col, row: 0 };
        assert!(!at.to_string().starts_with('I'));
        assert_eq!(p(&at.to_string(), 19), at, "every column reads back");
    }
    assert_eq!(Move::parse(" PASS ", 19).unwrap(), Move::Pass);
    assert_eq!(Move::parse("pass", 9).unwrap().to_string(), "pass");
}

#[test]
fn star_points_of_each_board() {
    assert_eq!(names(&star_points(9)), ["C3", "C7", "E5", "G3", "G7"]);
    assert_eq!(names(&star_points(13)), ["D10", "D4", "D7", "G10", "G4", "G7", "K10", "K4", "K7"]);
    assert_eq!(names(&star_points(19)), ["D10", "D16", "D4", "K10", "K16", "K4", "Q10", "Q16", "Q4"]);
}

#[test]
fn handicap_stones_stand_on_the_star_points_and_white_moves_first() {
    let game = Game::new(13, 3).unwrap();
    assert_eq!(names(&handicap_points(13, 3)), ["D10", "D4", "K10"]);
    for at in ["D4", "K10", "D10"] {
        assert_eq!(game.stone(p(at, 13)), Some(Stone::Black), "{at}");
    }
    assert_eq!(game.turn(), Some(Stone::White));
    assert_eq!(game.komi(), 0.5);
    assert_eq!(names(&handicap_points(19, 9)).len(), 9);
    assert_eq!(names(&handicap_points(9, 5)), ["C3", "C7", "E5", "G3", "G7"]);
    let even = Game::new(19, 0).unwrap();
    assert_eq!((even.turn(), even.komi()), (Some(Stone::Black), 7.5));
    assert!(Game::new(19, 1).unwrap_err().contains("2 to 9"));
    assert!(Game::new(19, 10).is_err());
    assert!(Game::new(10, 0).unwrap_err().contains("9, 13 or 19"));
}

#[test]
fn a_lone_stone_is_taken() {
    let mut game = Game::new(9, 0).unwrap();
    play(&mut game, &["D5", "E5", "F5", "A1", "E6", "A2", "E4"]);
    assert_eq!(game.stone(p("E5", 9)), None);
    assert_eq!(game.captures(Stone::Black), 1);
    assert_eq!(names(game.moves().last().unwrap().captured.as_slice()), ["E5"]);
}

#[test]
fn captures_in_the_corner_and_on_the_edge() {
    let mut game = Game::new(9, 0).unwrap();
    // The corner: white A1 has two liberties, B1 and A2.
    play(&mut game, &["B1", "A1", "A2"]);
    assert_eq!(game.stone(p("A1", 9)), None, "taken in the corner");
    // The edge: white E1 has three liberties.
    play(&mut game, &["E1", "D1", "J9", "F1", "J8", "E2"]);
    assert_eq!(game.stone(p("E1", 9)), None, "taken on the edge");
    assert_eq!(game.captures(Stone::Black), 2);
}

#[test]
fn one_move_takes_two_chains() {
    let mut game = nine(&[". X . X . . . . .", "X O . O X . . . .", ". X . X . . . . ."], Stone::Black);
    play(&mut game, &["C2"]);
    assert_eq!(names(game.moves()[0].captured.as_slice()), ["B2", "D2"]);
    assert_eq!(game.captures(Stone::Black), 2);
}

#[test]
fn a_capture_saves_a_chain_in_atari_and_is_not_suicide() {
    let mut game = nine(&[". . . . . . . . .", "O O . . . . . . .", "X X O . . . . . .", ". O X . . . . . ."], Stone::Black);
    // A1 has no empty neighbour, but it takes white B1, so the black chain lives.
    play(&mut game, &["A1"]);
    assert_eq!(game.stone(p("B1", 9)), None);
    assert_eq!(game.stone(p("A2", 9)), Some(Stone::Black));
    assert_eq!(names(&game.board().chain(p("A1", 9)).unwrap().liberties), ["B1"]);
}

#[test]
fn suicide_is_refused_and_changes_nothing() {
    let mut game = nine(&["O . . . . . . . .", ". O . . . . . . ."], Stone::Black);
    let before = game.board().clone();
    let refused = game.play(Stone::Black, Move::Play(p("A1", 9))).unwrap_err();
    assert!(refused.contains("suicide"), "{refused}");
    assert_eq!(game.board(), &before);
    assert_eq!(game.turn(), Some(Stone::Black));
    assert!(game.legal(Stone::Black, p("A1", 9)).is_err());
    assert!(game.play(Stone::Black, Move::Play(p("B1", 9))).is_err(), "taken");
}

/// The classic ko on the left of the bottom rows: black C2 takes white B2.
fn ko() -> Game {
    nine(&[". X O . . . . . .", "X O . O . . . . .", ". X O . . . . . ."], Stone::Black)
}

#[test]
fn the_ko_is_not_taken_straight_back() {
    let mut game = ko();
    play(&mut game, &["C2"]);
    assert_eq!(game.stone(p("B2", 9)), None);
    assert_eq!(game.ko(), Some(p("B2", 9)), "white may not take at once");
    let refused = game.play(Stone::White, Move::Play(p("B2", 9))).unwrap_err();
    assert!(refused.contains("ko"), "{refused}");
    // A threat elsewhere and an answer: now the retake is a new position.
    play(&mut game, &["J9", "J1"]);
    assert_eq!(game.ko(), None);
    play(&mut game, &["B2"]);
    assert_eq!(game.stone(p("C2", 9)), None);
}

#[test]
fn a_pass_clears_nothing() {
    let mut game = ko();
    play(&mut game, &["C2", "pass", "pass"]);
    assert!(game.counting().is_some(), "two passes open the count");
    game.resume().unwrap();
    assert_eq!(game.turn(), Some(Stone::White), "white did not pass last");
    assert!(game.play(Stone::White, Move::Play(p("B2", 9))).is_err(), "the passes made no new position");
    // One pass after the resume does not end play again.
    play(&mut game, &["pass"]);
    assert!(game.counting().is_none());
}

#[test]
fn a_triple_ko_cycle_is_refused_by_superko() {
    // Three kos: in the first and third black may take, in the second white may.
    let mut game = Game::from_rows(
        &[
            ". . . . . . . . .",
            ". X O . . . . . .",
            "X O . O . . . . .",
            ". X O . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". O X . . . X O .",
            "O X . X . X O . O",
            ". O X . . . X O .",
        ],
        Stone::Black,
    )
    .unwrap();
    // Black takes the first, white the second, black the third; white retakes the first,
    // black the second; white's retake of the third would bring back the starting position.
    play(&mut game, &["C7", "C2", "H2", "B7", "B2"]);
    let refused = game.play(Stone::White, Move::Play(p("G2", 9))).unwrap_err();
    assert!(refused.contains("earlier position"), "{refused}");
    assert!(!refused.contains("straight back"), "it is not the simple ko: {refused}");
}

#[test]
fn a_ko_capture_on_the_edge_is_ok_when_it_makes_a_new_position() {
    let mut game = ko();
    play(&mut game, &["C2"]);
    let legal = game.legal_points(Stone::White);
    assert!(!legal.contains(&p("B2", 9)), "the ko is not offered");
    assert!(legal.contains(&p("E5", 9)));
}

#[test]
fn area_scoring_counts_stones_and_surrounded_points() {
    let rows = vec![". . . X O . . . ."; 9];
    let game = Game::from_rows(&rows, Stone::Black).unwrap();
    let score = game.score();
    assert_eq!((score.area(Stone::Black), score.area(Stone::White)), (36, 45));
    assert_eq!(score.result(), "W+16.5");
    assert_eq!(score.winner(), Stone::White);
    assert_eq!(score.margin(), 16.5);
    assert_eq!(score.owner(p("A5", 9)), Some(Stone::Black));
    assert_eq!(score.owner(p("J5", 9)), Some(Stone::White));
}

#[test]
fn a_stone_left_standing_in_the_other_area_spoils_it_until_marked_dead() {
    let mut rows = vec![". . . X O . . . ."; 9];
    rows[4] = ". O . X O . . . .";
    let mut game = Game::from_rows(&rows, Stone::Black).unwrap();
    assert_eq!(game.score().area(Stone::Black), 9, "nothing on the left is black's while B5 stands");
    play(&mut game, &["pass", "pass"]);
    let count = game.counting().expect("the count");
    assert!(count.dead.contains(&p("B5", 9)), "proposed dead: {:?}", count.dead);
    assert_eq!(game.score().area(Stone::Black), 36);
    assert_eq!(game.score().owner(p("B5", 9)), Some(Stone::Black));
    // Marked alive again by one side, then dead again; both accept.
    game.mark(p("B5", 9), false).unwrap();
    assert_eq!(game.score().area(Stone::Black), 9);
    game.mark(p("B5", 9), true).unwrap();
    assert!(!game.accept(Stone::Black).unwrap());
    assert!(game.accept(Stone::White).unwrap(), "both accepted");
    assert_eq!(game.outcome(), Some(Outcome::Counted { winner: Stone::White, by: 16.5 }));
    assert_eq!(game.turn(), None);
}

#[test]
fn a_change_to_the_marking_asks_for_both_accepts_again() {
    let mut rows = vec![". . . X O . . . ."; 9];
    rows[4] = ". O . X O . . . .";
    let mut game = Game::from_rows(&rows, Stone::Black).unwrap();
    play(&mut game, &["pass", "pass"]);
    assert!(!game.accept(Stone::White).unwrap());
    game.mark(p("B5", 9), false).unwrap();
    assert_eq!(game.counting().unwrap().accepted, [false, false]);
    assert!(game.mark(p("C5", 9), true).unwrap_err().contains("no stone"));
    assert!(game.play(Stone::Black, Move::Pass).unwrap_err().contains("count"));
}

#[test]
fn seki_points_count_for_neither() {
    // Along the bottom, black D1 E1 and the white chain round them share the liberties C1 and
    // F1, and neither may fill one: each would leave its own chain in atari.
    let game = Game::from_rows(
        &[
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            "X X X X X X X X .",
            "X O O O O O O X .",
            "X O . X X . O X .",
        ],
        Stone::Black,
    )
    .unwrap();
    let score = game.score();
    assert_eq!(score.owner(p("C1", 9)), None);
    assert_eq!(score.owner(p("F1", 9)), None);
    assert_eq!(score.owner(p("D1", 9)), Some(Stone::Black), "the seki stones stand");
    assert_eq!(score.owner(p("A9", 9)), Some(Stone::Black));
}

#[test]
fn undo_puts_taken_stones_back() {
    let mut game = Game::new(9, 0).unwrap();
    play(&mut game, &["B1", "A1", "A2"]);
    assert_eq!(game.undo(), Some((Stone::Black, Move::Play(p("A2", 9)))));
    assert_eq!(game.stone(p("A1", 9)), Some(Stone::White));
    assert_eq!(game.captures(Stone::Black), 0);
    assert_eq!(game.turn(), Some(Stone::Black));
    play(&mut game, &["pass", "pass"]);
    assert!(game.counting().is_some());
    game.undo();
    assert!(game.counting().is_none(), "taking back a pass reopens play");
}

#[test]
fn resigning_ends_it() {
    let mut game = Game::new(19, 0).unwrap();
    game.resign(Stone::White);
    assert_eq!(game.outcome(), Some(Outcome::Resigned(Stone::White)));
    assert_eq!(game.result(), "B+R");
    assert!(game.play(Stone::Black, Move::Pass).unwrap_err().contains("over"));
}

#[test]
fn the_chains_in_atari_and_the_turn() {
    let mut game = Game::new(9, 0).unwrap();
    play(&mut game, &["E5", "E6", "D6", "J9", "F6"]);
    let atari = game.atari();
    assert_eq!(atari.len(), 1);
    assert_eq!(atari[0].colour, Stone::White);
    assert_eq!(names(&atari[0].liberties), ["E7"]);
    assert!(game.play(Stone::Black, Move::Pass).unwrap_err().contains("turn"));
}
