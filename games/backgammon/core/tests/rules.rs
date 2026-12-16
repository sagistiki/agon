//! The rules of backgammon, case by case.

use backgammon_core::{Board, Dice, Ending, Game, Happening, MoveError, Place, Side, Step};

fn names(steps: &[Step]) -> Vec<String> {
    let mut out: Vec<String> = steps.iter().map(Step::to_string).collect();
    out.sort();
    out.dedup();
    out
}

fn board(white: &[(u8, u8)], black: &[(u8, u8)]) -> Board {
    let mut board = Board::empty();
    for &(point, count) in white {
        board.set(Side::White, point, count);
    }
    for &(point, count) in black {
        board.set(Side::Black, point, count);
    }
    // The rest of each side's fifteen are already off.
    for (side, placed) in [(Side::White, white), (Side::Black, black)] {
        let on: u8 = placed.iter().map(|p| p.1).sum();
        board.set_off(side, 15 - on);
    }
    board
}

#[test]
fn the_start() {
    let start = Board::start();
    assert_eq!(start.pips(Side::White), 167);
    assert_eq!(start.pips(Side::Black), 167);
    assert_eq!(start.count(Side::White, 24), 2);
    assert_eq!(start.count(Side::Black, 6), 5);
    // White's 24-point is Black's 1-point.
    assert_eq!(start.at(Side::Black, 1), Some((Side::White, 2)));
    assert!(!start.all_home(Side::White));
    assert!(start.ascii().contains("bar: white 0, black 0"));
}

#[test]
fn an_opening_roll_and_its_moves() {
    let game = Game::with_rolls(Side::White, &[(3, 1)]);
    assert_eq!(game.dice(), Dice(3, 1));
    // With the 3: 24/21, 13/10, 8/5, 6/3. With the 1: 24/23, 8/7, 6/5 (13/12 is blocked? no:
    // Black holds White's 12-point... it is Black's 13-point with five checkers).
    assert_eq!(
        names(&game.legal_steps()),
        ["13/10", "24/21", "24/23", "6/3", "6/5", "8/5", "8/7"]
    );
    let mut game = game;
    let happened = game.play_text("8/5 6/5").unwrap();
    assert!(matches!(happened[0], Happening::Moved(Side::White, _)));
    assert!(matches!(happened.last(), Some(Happening::Rolled(Side::Black, _))));
    assert_eq!(game.board().count(Side::White, 5), 2);
    assert_eq!(game.turn(), Side::Black);
    assert_eq!(game.turns()[0].notation(), "8/5 6/5");
}

#[test]
fn doubles_play_four_times() {
    let mut game = Game::with_rolls(Side::Black, &[(6, 6), (2, 1)]);
    assert_eq!(game.dice_left(), [6, 6, 6, 6]);
    game.play_text("24/18(2) 13/7(2)").unwrap();
    assert_eq!(game.board().count(Side::Black, 18), 2);
    assert_eq!(game.board().count(Side::Black, 7), 2);
    assert_eq!(game.turn(), Side::White);
    assert_eq!(game.dice(), Dice(2, 1));
}

#[test]
fn a_hit_goes_to_the_bar_and_must_come_in_first() {
    // White hits a lone black checker on White's 5-point.
    let mut b = board(&[(8, 2), (6, 2)], &[(20, 1), (6, 3)]);
    b.set(Side::White, 24, 0);
    let mut game = Game::from_board(b, Side::White, &[(3, 1), (4, 2)]);
    let hit = game.find_step(Place::Point(8), Place::Point(5)).unwrap();
    assert!(hit.hit);
    assert_eq!(hit.to_string(), "8/5*");
    game.step(hit).unwrap();
    assert_eq!(game.board().bar(Side::Black), 1);
    game.play_text("6/5").unwrap();
    // Black is on the bar: only entering is allowed. White's 5-point (Black's 20) is held
    // now, so the 4 would land on Black's 21... entering counts from 25: a 4 is point 21, a 2 point 23.
    assert_eq!(game.turn(), Side::Black);
    assert_eq!(names(&game.legal_steps()), ["bar/21", "bar/23"]);
    assert!(matches!(game.play_text("6/2"), Err(MoveError::Illegal(_))));
    game.play_text("bar/21").unwrap();
    assert_eq!(game.board().bar(Side::Black), 0);
}

#[test]
fn a_closed_board_means_no_move() {
    // White holds all six points of its home; Black is on the bar and cannot come in.
    let mut b = board(&[(6, 2), (5, 2), (4, 2), (3, 2), (2, 2), (1, 2)], &[(6, 5)]);
    b.set_bar(Side::Black, 1);
    b.set_off(Side::Black, 9);
    let mut game = Game::from_board(b, Side::White, &[(6, 5), (4, 3), (6, 1)]);
    let happened = game.play_text("6/off 5/off").unwrap();
    // Black's roll allowed nothing, so it is White's turn again with the next roll.
    assert!(happened.contains(&Happening::NoMove(Side::Black, Dice(4, 3))));
    assert_eq!(game.turn(), Side::White);
    assert_eq!(game.dice(), Dice(6, 1));
    assert_eq!(game.turns().len(), 2);
    assert_eq!(game.turns()[1].notation(), "no move");
}

#[test]
fn as_many_dice_as_possible_must_be_played() {
    // White: one checker on 9 and one on 3; Black holds White's 4-point. Roll 5 and 2:
    // 9/4 is blocked. Playing 3/1 first leaves the 5 unplayable (9/4 blocked), but 9/7
    // then 7/2 uses both, so 3/1 is not allowed first.
    let b = board(&[(9, 1), (3, 1)], &[(21, 2), (6, 2)]);
    let game = Game::from_board(b, Side::White, &[(5, 2)]);
    assert_eq!(names(&game.legal_steps()), ["9/7"]);
}

#[test]
fn when_only_one_die_can_be_played_it_is_the_larger() {
    // One white checker on 8. Black holds White's 3-point, so after either die the other
    // lands there: 8/2 then 2/... no. Roll 6 and 5: 8/2 (6) and 8/3 (5) are single moves;
    // after 8/2 the 5 cannot be played (not all home is false... it is home, and 2 < 5 bears off).
    // So use a position that is not bearing off: a second checker far back keeps White out of home.
    let b = board(&[(20, 1), (8, 1)], &[(11, 2), (10, 2), (22, 2), (23, 2), (5, 2), (18, 2), (17, 2), (13, 1)]);
    let game = Game::from_board(b, Side::White, &[(6, 5)]);
    // Whatever is allowed, if a single die is all that can be played it is the 6.
    let steps = game.legal_steps();
    let most = game.board().most_playable(Side::White, &[6, 5]);
    if most == 1 {
        assert!(steps.iter().all(|s| s.die == 6), "{:?}", names(&steps));
    }
    // A plain case of it. The checker on 13 can play the 6 (13/7) or the 5 (13/8), and
    // either way the other die would land on White's 2-point, which Black holds; the
    // checker on 24 is shut in (18 and 19 are Black's). So one die only, and it is the 6.
    let b = board(&[(24, 1), (13, 1)], &[(23, 2), (7, 2), (6, 2)]);
    let game = Game::from_board(b, Side::White, &[(6, 5)]);
    assert_eq!(game.board().most_playable(Side::White, &[6, 5]), 1);
    assert_eq!(names(&game.legal_steps()), ["13/7"]);
}

#[test]
fn bearing_off() {
    // Not all home: no bearing off.
    let b = board(&[(7, 1), (3, 2)], &[(6, 2)]);
    let game = Game::from_board(b, Side::White, &[(6, 3)]);
    assert!(game.legal_steps().iter().all(|s| s.to != Place::Off));

    // All home: the exact number bears off; a larger one only from the highest point.
    let b = board(&[(5, 1), (3, 2)], &[(6, 2)]);
    let game = Game::from_board(b.clone(), Side::White, &[(6, 3)]);
    assert_eq!(names(&game.legal_steps()), ["3/off", "5/2", "5/off"]);
    let game = Game::from_board(b, Side::White, &[(4, 1)]);
    // The 4 cannot bear off from 3 while a checker stands on 5: it must move 5/1.
    assert_eq!(names(&game.legal_steps()), ["3/2", "5/1", "5/4"]);
}

#[test]
fn how_a_game_ends() {
    // The last checker comes off; Black has borne off some: a single game.
    let b = board(&[(1, 1)], &[(3, 4)]);
    let mut game = Game::from_board(b, Side::White, &[(2, 1)]);
    let happened = game.play_text("1/off").unwrap();
    let outcome = game.outcome().unwrap();
    assert_eq!((outcome.winner, outcome.ending, outcome.points()), (Side::White, Ending::Single, 1));
    assert!(happened.contains(&Happening::Ended(outcome)));
    assert!(game.legal_steps().is_empty());
    assert_eq!(game.play_text("3/2"), Err(MoveError::GameOver));

    // Black has borne off nothing: a gammon.
    let mut b = board(&[(1, 1)], &[(6, 5), (5, 5), (4, 5)]);
    b.set_off(Side::Black, 0);
    let mut game = Game::from_board(b.clone(), Side::White, &[(2, 1)]);
    game.play_text("1/off").unwrap();
    assert_eq!(game.outcome().unwrap().ending, Ending::Gammon);
    assert_eq!(game.outcome().unwrap().points(), 2);

    // And still has a checker in White's home (Black's 24 to 19): a backgammon.
    b.set(Side::Black, 4, 4);
    b.set(Side::Black, 22, 1);
    let mut game = Game::from_board(b, Side::White, &[(2, 1)]);
    game.play_text("1/off").unwrap();
    assert_eq!(game.outcome().unwrap().ending, Ending::Backgammon);
    assert_eq!(game.outcome().unwrap().words(), "white wins a backgammon (triple)");
}

#[test]
fn writing_moves() {
    let mut game = Game::with_rolls(Side::White, &[(6, 5), (3, 1)]);
    // One checker running on: 24/18/13.
    assert!(matches!(game.play_text("dance"), Err(MoveError::Unreadable(_))));
    assert!(matches!(game.play_text("24/20"), Err(MoveError::Illegal(_))));
    // Half a turn that cannot be finished is not played at all.
    assert!(game.play_text("24/18 6/2").is_err());
    assert_eq!(game.board().count(Side::White, 24), 2);
    game.play_text("24/18/13").unwrap();
    assert_eq!(game.turns()[0].notation(), "24/18 18/13");
    // Commas, dashes and stars are fine.
    game.play_text("8-5, 6-5").unwrap();
    assert_eq!(game.board().count(Side::Black, 5), 2);
}

#[test]
fn taking_a_step_back_and_resigning() {
    let mut game = Game::with_rolls(Side::White, &[(4, 2)]);
    assert!(!game.undo_step());
    game.play_text("8/4").unwrap();
    assert_eq!(game.dice_left(), [2]);
    assert!(game.undo_step());
    assert_eq!(game.dice_left(), [4, 2]);
    assert_eq!(game.board().count(Side::White, 8), 3);
    game.play_text("8/4").unwrap();
    assert!(game.resign(Side::White));
    let outcome = game.outcome().unwrap();
    assert_eq!((outcome.winner, outcome.ending), (Side::Black, Ending::Resignation));
    assert!(!game.resign(Side::Black));
}

#[test]
fn a_seeded_game_plays_to_its_end() {
    // Always the first legal step: every game must end with fifteen checkers off, and two
    // games from one seed are the same game.
    let play = |seed: u64| {
        let mut game = Game::new(seed);
        let mut steps = 0;
        while !game.is_over() {
            let step = game.legal_steps()[0];
            game.step(step).unwrap();
            steps += 1;
            assert!(steps < 5_000, "the game does not end");
        }
        game
    };
    for seed in [1, 7, 42, 2026] {
        let game = play(seed);
        let outcome = game.outcome().unwrap();
        assert_eq!(game.board().off(outcome.winner), 15);
        for side in [Side::White, Side::Black] {
            let on: u32 = (1..=24u8).map(|p| u32::from(game.board().count(side, p))).sum();
            assert_eq!(on + u32::from(game.board().bar(side)) + u32::from(game.board().off(side)), 15);
        }
        assert_eq!(play(seed).turns(), game.turns());
        assert!(!game.opening_rolls().is_empty());
    }
}
