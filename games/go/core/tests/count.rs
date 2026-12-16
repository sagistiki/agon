//! The bookkeeping at the end: Benson's unconditional life, the ownership estimate from
//! playouts, the dead-stone proposal, and the record in SGF.

use std::time::{Duration, Instant};

use go_core::estimate::{Ownership, estimate, propose};
use go_core::life::pass_alive;
use go_core::sgf;
use go_core::{Board, Game, Move, Point, Stone};

fn p(text: &str, n: u8) -> Point {
    Point::parse(text, n).unwrap()
}

/// A corner group with two single-point eyes, H9 and J8, inside a white wall.
fn two_eyes() -> Game {
    Game::from_rows(
        &[
            ". . . . . O X . X",
            ". . . . . O X X .",
            ". . . . . O O X X",
            ". . . . . . O O O",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
        ],
        Stone::Black,
    )
    .unwrap()
}

#[test]
fn two_eyes_live_unconditionally_and_one_does_not() {
    let game = two_eyes();
    let alive = pass_alive(game.board(), Stone::Black);
    for at in ["G9", "G8", "H8", "H7", "J7", "J9"] {
        assert!(alive.contains(&p(at, 9)), "{at} lives: {alive:?}");
    }
    assert!(pass_alive(game.board(), Stone::White).is_empty(), "the white wall has no eyes yet");
    let one = Game::from_rows(
        &[
            ". . . . . O X . X",
            ". . . . . O X X X",
            ". . . . . O O O O",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
            ". . . . . . . . .",
        ],
        Stone::Black,
    )
    .unwrap();
    assert!(pass_alive(one.board(), Stone::Black).is_empty(), "one eye is not life");
}

#[test]
fn a_two_eye_group_is_never_proposed_dead() {
    let game = two_eyes();
    // Even an estimate that gives every point to white leaves the living group alone.
    let n = 9u8;
    let all_white = Ownership { n, values: vec![-1.0; 81], playouts: 1 };
    let dead = propose(game.board(), &all_white);
    assert!(!dead.contains(&p("G9", n)) && !dead.contains(&p("J9", n)), "{dead:?}");
    // And the real estimate agrees.
    let own = estimate(game.board(), Stone::Black, None, 300, 7, Duration::from_secs(20));
    let dead = propose(game.board(), &own);
    assert!(!dead.contains(&p("G9", n)) && !dead.contains(&p("J9", n)), "{dead:?}");
}

#[test]
fn a_dead_group_inside_territory_is_proposed_dead() {
    // Three white stones in black's area on the left; a black wall on D, a white one on E.
    let mut rows = vec![". . . X O . . . ."; 9];
    rows[1] = ". O O X O . . . .";
    rows[2] = ". . O X O . . . .";
    let game = Game::from_rows(&rows, Stone::Black).unwrap();
    for seed in [1, 2, 3] {
        let own = estimate(game.board(), Stone::Black, None, 400, seed, Duration::from_secs(20));
        let dead = propose(game.board(), &own);
        let mut names: Vec<String> = dead.iter().map(ToString::to_string).collect();
        names.sort();
        assert_eq!(names, ["B8", "C7", "C8"], "seed {seed}");
        assert!(own.at(p("A5", 9)) > 0.5, "the left is black's: {}", own.at(p("A5", 9)));
        assert!(own.at(p("J5", 9)) < -0.5, "the right is white's: {}", own.at(p("J5", 9)));
    }
}

#[test]
fn a_finished_game_has_its_dead_stones_proposed_and_no_others() {
    // White B4 inside black's area, black H5 inside white's; both big chains live.
    let game = Game::from_rows(
        &[
            ". . X O . O . . .",
            ". X X O O . O . .",
            "X . X X O O O . .",
            ". X . X X O . O O",
            "X X X . X O O X .",
            ". O X X X X O O .",
            "X X . X . X O . O",
            ". X X . X X O O .",
            ". . X X X O O O .",
        ],
        Stone::Black,
    )
    .unwrap();
    for seed in [1, 2, 3, 4] {
        let own = estimate(game.board(), Stone::Black, None, 400, seed, Duration::from_secs(20));
        let names: Vec<String> = propose(game.board(), &own).iter().map(ToString::to_string).collect();
        assert_eq!(names, ["B4", "H5"], "seed {seed}");
    }
}

#[test]
fn seki_stones_are_not_proposed_dead() {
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
    let own = estimate(game.board(), Stone::Black, None, 400, 5, Duration::from_secs(20));
    let dead = propose(game.board(), &own);
    for at in ["D1", "E1", "B1", "G2"] {
        assert!(!dead.contains(&p(at, 9)), "{at} is in seki: {dead:?}");
    }
}

#[test]
fn the_estimate_is_seeded_and_fast_on_nineteen() {
    let mut game = Game::new(19, 0).unwrap();
    let moves = [
        "D4", "Q16", "Q4", "D16", "C14", "D14", "C13", "F17", "R6", "O3", "P3", "O4", "P5", "M3", "K4", "Q10", "R14", "R15", "Q14",
        "P15", "D10", "F3", "C6", "G4", "F4", "G5", "K16", "H16", "L17", "K10",
    ];
    for m in moves {
        let colour = game.turn().unwrap();
        game.play(colour, Move::parse(m, 19).unwrap()).unwrap();
    }
    let started = Instant::now();
    let own = estimate(game.board(), Stone::Black, None, 200, 11, Duration::from_secs(5));
    let took = started.elapsed();
    assert_eq!(own.playouts, 200);
    assert!(took < Duration::from_secs(3), "200 playouts took {took:?}");
    let again = estimate(game.board(), Stone::Black, None, 200, 11, Duration::from_secs(5));
    assert_eq!(own.values, again.values, "the same seed, the same estimate");
    // A budget too short for them all still answers.
    let short = estimate(game.board(), Stone::Black, None, 100_000, 11, Duration::from_millis(30));
    assert!(short.playouts >= 1 && short.playouts < 100_000);
}

#[test]
fn the_sgf_holds_the_game_and_reads_back() {
    let mut game = Game::new(9, 2).unwrap();
    for m in ["E5", "C5", "pass", "D4"] {
        let colour = game.turn().unwrap();
        game.play(colour, Move::parse(m, 9).unwrap()).unwrap();
    }
    game.resign(Stone::Black);
    let text = game.sgf("Person", "Claude [bot]", "2026-12-15");
    for part in ["(;FF[4]", "GM[1]", "SZ[9]", "HA[2]", "KM[0.5]", "RU[Chinese]", "AB[cg][gc]", "PL[W]", ";W[ee]", ";B[ce]", ";W[]", "RE[W+R]", "PW[Claude [bot\\]]"] {
        assert!(text.contains(part), "missing {part}: {text}");
    }
    let read = sgf::read(&text).unwrap();
    assert_eq!(read.size, 9);
    assert_eq!(read.setup.len(), 2);
    assert_eq!(read.moves.len(), 4);
    assert_eq!(read.moves[2], (Stone::White, None));
    assert_eq!(read.moves[3], (Stone::Black, Some(p("D4", 9))));
    assert_eq!(read.result.as_deref(), Some("W+R"));
    // Replayed, it makes the same board.
    let board: Board = read.replay().unwrap();
    assert_eq!(&board, game.board());
    assert!(sgf::read("(;FF[4]SZ[9];B[ee]").is_err(), "unclosed");
}
