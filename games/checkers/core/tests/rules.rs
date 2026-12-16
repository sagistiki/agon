//! The rules of checkers, case by case, in both ways of playing.

use checkers_core::{Board, Ending, Game, MoveError, Piece, Rules, Side, Square};

fn sq(name: &str) -> Square {
    let square = Square::parse(name).unwrap();
    assert!(square.is_dark(), "{name} is a light square");
    square
}

fn board(white: &[&str], black: &[&str]) -> Board {
    let mut b = Board::empty();
    for name in white {
        let king = name.starts_with('K');
        b.put(sq(name.trim_start_matches('K')), Some(Piece { side: Side::White, king }));
    }
    for name in black {
        let king = name.starts_with('K');
        b.put(sq(name.trim_start_matches('K')), Some(Piece { side: Side::Black, king }));
    }
    b
}

fn names(game: &Game) -> Vec<String> {
    let mut all: Vec<String> = game.legal_moves().iter().map(ToString::to_string).collect();
    all.sort();
    all
}

#[test]
fn the_start() {
    let game = Game::new(Rules::Flying);
    assert_eq!(game.board().count(Side::White), (12, 0));
    assert_eq!(game.board().count(Side::Black), (12, 0));
    assert_eq!(game.turn(), Side::White);
    // White's front row: a3 c3 e3 g3, seven moves between them.
    assert_eq!(names(&game), ["a3-b4", "c3-b4", "c3-d4", "e3-d4", "e3-f4", "g3-f4", "g3-h4"]);
    assert_eq!(Game::new(Rules::English).turn(), Side::Black);
    assert!(sq("a1").is_dark() && !Square::parse("b1").unwrap().is_dark() && sq("h8").is_dark());
}

#[test]
fn taking_is_compulsory() {
    let mut game = Game::from_board(board(&["c3", "g3"], &["d4"]), Side::White, Rules::Flying);
    assert_eq!(names(&game), ["c3xe5"]);
    let err = game.play_text("g3-h4").unwrap_err();
    assert!(matches!(err, MoveError::Illegal(_)));
    game.play_text("c3xe5").unwrap();
    assert_eq!(game.board().at(sq("d4")), None);
    // Black has no piece left: White wins.
    assert_eq!(game.outcome().unwrap().winner, Some(Side::White));
    assert_eq!(game.outcome().unwrap().ending, Ending::NoMoves);
}

#[test]
fn men_take_backward_only_with_flying_kings() {
    // A black man behind the white one, with room beyond.
    let pos = board(&["d4", "h2"], &["c3", "h8"]);
    let flying = Game::from_board(pos.clone(), Side::White, Rules::Flying);
    assert_eq!(names(&flying), ["d4xb2"]);
    let english = Game::from_board(pos, Side::White, Rules::English);
    assert!(names(&english).iter().all(|m| !m.contains('x')), "{:?}", names(&english));
}

#[test]
fn a_capture_goes_on_and_a_piece_is_not_jumped_twice() {
    // c3 takes d4 and f6: c3xe5xg7.
    let mut game = Game::from_board(board(&["c3"], &["d4", "f6", "a7"]), Side::White, Rules::Flying);
    assert_eq!(names(&game), ["c3xe5xg7"]);
    // Only the ends written is enough when one capture fits.
    let mv = game.play_text("c3xg7").unwrap();
    assert_eq!(mv.taken, [sq("d4"), sq("f6")]);
    assert_eq!(mv.to_string(), "c3xe5xg7");
}

#[test]
fn two_ways_to_capture_must_be_told_apart() {
    // From c3 over d4 to e5, then either over d6 to c7 or over f6 to g7.
    let game = Game::from_board(board(&["c3"], &["d4", "d6", "f6", "a7"]), Side::White, Rules::English);
    assert_eq!(names(&game), ["c3xe5xc7", "c3xe5xg7"]);
    match game.read("c3xe5") {
        Err(MoveError::Illegal(_)) => {}
        other => panic!("{other:?}"),
    }
    let mut chosen = game.clone();
    chosen.play_text("c3xe5xg7").unwrap();
    assert!(chosen.board().at(sq("d6")).is_some());
}

#[test]
fn flying_kings_move_and_take_along_the_diagonal() {
    let game = Game::from_board(board(&["Ka1"], &["e5", "h8"]), Side::White, Rules::Flying);
    // Over e5 from a distance, landing on f6 or g7 (h8 is taken).
    assert_eq!(names(&game), ["a1xf6", "a1xg7"]);
    let quiet = Game::from_board(board(&["Ka1"], &["h2"]), Side::White, Rules::Flying);
    assert_eq!(quiet.legal_moves().len(), 7);
    let short = Game::from_board(board(&["Ka1"], &["h2"]), Side::White, Rules::English);
    assert_eq!(names(&short), ["a1-b2"]);
}

#[test]
fn a_flying_king_must_land_where_the_capture_goes_on() {
    // a1 over c3: landing d4 lets it take e5? No: from d4 the next is f6 over e5... set it up.
    // King on a1, black on c3 and on f4. Landing on d4 lets it go on over f4? f4 is not on a
    // diagonal of d4 beyond... use e5's diagonal: landing on e5 goes on over f4 to g3.
    let game = Game::from_board(board(&["Ka1"], &["c3", "f4"]), Side::White, Rules::Flying);
    assert_eq!(names(&game), ["a1xe5xg3", "a1xe5xh2"]);
}

#[test]
fn crowning() {
    // Flying: a man crowned while taking goes on as a king: b6 over c7 to d8, crowned,
    // then on over e7 from a distance.
    let pos = board(&["b6"], &["c7", "e7", "a1"]);
    let mut flying = Game::from_board(pos.clone(), Side::White, Rules::Flying);
    assert_eq!(names(&flying), ["b6xd8xf6", "b6xd8xg5", "b6xd8xh4"]);
    let mv = flying.play_text("b6xd8xg5").unwrap();
    assert!(mv.crowns);
    assert_eq!(flying.board().at(sq("g5")), Some(Piece::king(Side::White)));
    // English: crowned on d8, and the move ends there.
    let english = Game::from_board(pos, Side::White, Rules::English);
    assert_eq!(names(&english), ["b6xd8"]);
    // English: crowned on e7... e7 is not the last row. Use a capture that ends on row 8.
    let mut english = Game::from_board(board(&["c5"], &["d6", "f8", "a1"]), Side::White, Rules::English);
    let mv = english.play_text("c5xe7").unwrap();
    assert!(!mv.crowns);
    let mut english = Game::from_board(board(&["d6"], &["e7", "a1"]), Side::White, Rules::English);
    let mv = english.play_text("d6xf8").unwrap();
    assert!(mv.crowns);
    assert_eq!(english.board().at(sq("f8")), Some(Piece::king(Side::White)));
    // A plain move to the last row crowns.
    let mut plain = Game::from_board(board(&["a7"], &["h2"]), Side::White, Rules::Flying);
    assert!(plain.play_text("a7-b8").unwrap().crowns);
}

#[test]
fn english_crowning_ends_the_move() {
    // d6 takes e7 to f8 and is crowned; from f8 a king could take g7, but the move ends.
    let game = Game::from_board(board(&["d6"], &["e7", "g7", "a1"]), Side::White, Rules::English);
    assert_eq!(names(&game), ["d6xf8"]);
    let flying = Game::from_board(board(&["d6"], &["e7", "g7", "a1"]), Side::White, Rules::Flying);
    assert_eq!(names(&flying), ["d6xf8xh6"]);
}

#[test]
fn a_blocked_side_loses_and_draws_come_by_repetition_and_quiet_moves() {
    // Black's only man on h8... is blocked by White on g7 with f6 behind? g7 white, f6 white.
    let blocked = Game::from_board(board(&["g7", "f6"], &["h8"]), Side::Black, Rules::English);
    assert_eq!(blocked.outcome().unwrap().winner, Some(Side::White));

    let mut kings = Game::from_board(board(&["Ka1"], &["Kh8"]), Side::White, Rules::English);
    for text in ["a1-b2", "h8-g7", "b2-a1", "g7-h8", "a1-b2", "h8-g7", "b2-a1", "g7-h8"] {
        if kings.is_over() {
            break;
        }
        kings.play_text(text).unwrap();
    }
    assert_eq!(kings.outcome().unwrap().ending, Ending::Repetition);
    assert_eq!(kings.outcome().unwrap().winner, None);
}

#[test]
fn undo_and_resign() {
    let mut game = Game::new(Rules::Flying);
    let before = game.board().clone();
    game.play_text("c3-d4").unwrap();
    assert_eq!(game.turn(), Side::Black);
    let played = game.undo().unwrap();
    assert_eq!(played.mv.to_string(), "c3-d4");
    assert_eq!(*game.board(), before);
    assert_eq!(game.turn(), Side::White);
    assert!(game.resign(Side::White));
    assert_eq!(game.outcome().unwrap().winner, Some(Side::Black));
    assert!(!game.resign(Side::Black));
}

#[test]
fn whole_games_end_in_both_rules() {
    for rules in [Rules::Flying, Rules::English] {
        for seed in 0..40u64 {
            let mut game = Game::new(rules);
            let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut plies = 0;
            while !game.is_over() {
                let moves = game.legal_moves();
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let mv = moves[(x % moves.len() as u64) as usize].clone();
                game.play(&mv).unwrap();
                plies += 1;
                assert!(plies < 2000, "a game that never ends");
                let (w, b) = (game.board().count(Side::White), game.board().count(Side::Black));
                assert!(w.0 + w.1 <= 12 && b.0 + b.1 <= 12);
            }
            // Taking every move back returns to the start.
            while game.undo().is_some() {}
            assert_eq!(*game.board(), Board::start());
        }
    }
}
