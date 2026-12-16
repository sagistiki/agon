//! The model's side of Go, through the live game the hub serves.

use std::time::Duration;

use agon_go::live::{GoGame, describe};
use agon_go::session::{Opponent, Session};
use game_mcp::hub::LiveGame;
use go_core::{Game, Move, Outcome, Stone, sgf};
use serde_json::json;

/// A game against the model, the person Black and first, on `setup`.
fn game(setup: &str) -> (Session, GoGame) {
    let session = Session::new();
    let game = GoGame::new(session.clone());
    game.start(&json!({"play_as": "white", "setup": setup, "name": "Tester"})).unwrap();
    (session, game)
}

fn person(session: &Session, text: &str) {
    let n = session.lock().game.n();
    let m = Move::parse(text, n).unwrap();
    assert!(session.lock().board_play(m), "the person's {text}");
}

const SHORT: Duration = Duration::from_millis(50);

/// A finished 9 by 9 game: white B4 dead in black's area, black H5 dead in white's.
fn finished() -> Game {
    Game::from_rows(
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
    .unwrap()
}

#[test]
fn the_state_shows_the_board_and_how_to_move() {
    let (session, game) = game("9");
    person(&session, "E5");
    let state = game.state();
    for words in ["You are White (O)", "komi 7.5", "A B C D E F G H J", "[X]", "It is your move", "pass", "without I", "legal for you", "superko"] {
        assert!(state.contains(words), "missing '{words}':\n{state}");
    }
    let row = |r: &str| state.lines().find(|l| l.trim_start().starts_with(&format!("{r} "))).unwrap_or_else(|| panic!("row {r}:\n{state}")).to_owned();
    assert!(row("5").contains("[X]"), "the last move bracketed: {}", row("5"));
    assert!(row("3").contains('+'), "star points: {}", row("3"));
    let rows: Vec<&str> = state.lines().filter(|l| l.trim_start().split(' ').next().is_some_and(|w| w.parse::<u8>().is_ok()) && l.contains(". ")).collect();
    assert_eq!(rows.len(), 9, "{state}");
    assert!(rows[0].trim_start().starts_with("9 "), "row 9 at the top: {}", rows[0]);
    // The letters stand over their columns.
    let header = state.lines().find(|l| l.trim_start().starts_with("A B C")).unwrap();
    assert_eq!(header.find('E'), row("5").find("X"), "{header}\n{}", row("5"));
}

#[test]
fn a_move_and_the_refusals() {
    let (session, game) = game("9");
    assert!(game.play("D5", None).unwrap_err().contains("game_wait"), "black moves first");
    person(&session, "E5");
    let reply = game.play("d5", Some("Attach.")).unwrap();
    assert!(reply.starts_with("D5") && reply.contains("game_wait"), "{reply}");
    assert!(!reply.ends_with('.'), "the hub adds the period: {reply}");
    person(&session, "J9");
    assert!(game.play("I5", None).unwrap_err().contains("no column I"));
    assert!(game.play("E5", None).unwrap_err().contains("taken"));
    assert!(game.play("accept", None).unwrap_err().contains("count"), "no count yet");
    assert!(game.play("Z9", None).unwrap_err().contains("like D4"));
    assert_eq!(session.lock().notes.len(), 3);
    assert_eq!(session.lock().notes[1].reason.as_deref(), Some("Attach."));
}

#[test]
fn captures_the_ko_and_atari_show_in_the_state() {
    let (session, game) = game("9");
    for (p, m) in [("B3", "C3"), ("A2", "B2"), ("B1", "D2"), ("J9", "C1")] {
        person(&session, p);
        game.play(m, None).unwrap();
    }
    let state = game.state();
    assert!(state.contains("In atari") && state.contains("yours at B2"), "{state}");
    person(&session, "C2");
    let state = game.state();
    assert!(state.contains("Captures: you have taken 0 stones, the person 1"), "{state}");
    assert!(state.contains("Ko: you may not take back at B2"), "{state}");
    assert!(game.play("B2", None).unwrap_err().contains("ko"));
    let reply = game.play("D1", None).unwrap();
    assert!(reply.starts_with("D1"), "{reply}");
}

#[test]
fn passes_open_the_count_and_both_accept() {
    let (session, game) = game("9");
    session.lock().game = finished();
    person(&session, "pass");
    let reply = game.play("pass", Some("Nothing left.")).unwrap();
    assert!(reply.contains("count"), "{reply}");
    let state = game.state();
    for words in ["Play has stopped", "x o", "marked dead", "accept", "resume", "dead D4", "White"] {
        assert!(state.contains(words), "missing '{words}':\n{state}");
    }
    assert!(state.contains("o at B4") && state.contains("x at H5"), "{state}");
    // The model marks B4 alive, then dead again; the person accepted in between.
    assert!(session.lock().board_accept());
    let reply = game.play("alive B4", Some("Let us see.")).unwrap();
    assert!(reply.contains("alive") && !reply.ends_with('.'), "{reply}");
    assert!(!session.lock().game.counting().unwrap().accepted[0], "a change asks the person again");
    game.play("dead b4", None).unwrap();
    assert!(game.play("dead E5", None).unwrap_err().contains("unconditionally"), "black's big chain has two eyes");
    let reply = game.play("accept", None).unwrap();
    assert!(reply.contains("game_wait"), "{reply}");
    assert!(!game.wait(SHORT), "the model waits for the person");
    assert!(session.lock().board_accept());
    assert!(game.wait(SHORT));
    let outcome = session.lock().game.outcome();
    assert!(matches!(outcome, Some(Outcome::Counted { .. })), "{outcome:?}");
    let record = game.record();
    let result = record["result"].as_str().unwrap();
    assert!(result.starts_with("B+") || result.starts_with("W+"), "{result}");
    assert_eq!(record["count"]["dead"], json!(["B4", "H5"]));
    assert!(record["count_steps"].as_array().unwrap().len() >= 4);
    assert!(game.state().contains("Game over"));
}

#[test]
fn resume_plays_on_and_the_one_who_did_not_pass_last_moves() {
    let (session, game) = game("9");
    person(&session, "E5");
    game.play("pass", None).unwrap();
    person(&session, "pass");
    assert!(session.lock().game.counting().is_some());
    let reply = game.play("resume", None).unwrap();
    assert!(reply.contains("your move") || reply.contains("You move"), "white passed first, so white moves: {reply}");
    assert_eq!(session.lock().game.turn(), Some(Stone::White));
    game.play("D5", None).unwrap();
    assert_eq!(session.lock().game.resumed(), &[3]);
}

#[test]
fn the_record_has_the_moves_their_reasons_and_sgf() {
    let (session, game) = game("9 h2");
    assert_eq!(session.lock().game.turn(), Some(Stone::White), "white first after a handicap");
    game.play("E5", Some("The centre.")).unwrap();
    person(&session, "D4");
    game.play("pass", None).unwrap();
    let record = game.record();
    assert_eq!(record["game"], "go");
    assert_eq!(record["handicap"], 2);
    assert_eq!(record["komi"], 0.5);
    let moves = record["moves"].as_array().unwrap();
    for key in ["ply", "by", "colour", "move", "captured", "seconds", "reason"] {
        assert!(moves[0].get(key).is_some(), "moves carry '{key}'");
    }
    assert_eq!(moves[0]["reason"], "The centre.");
    assert_eq!(moves[2]["move"], "pass");
    let text = record["sgf"].as_str().unwrap();
    let read = sgf::read(text).unwrap();
    assert_eq!(read.moves.len(), 3);
    assert_eq!(&read.replay().unwrap(), session.lock().game.board());
    session.lock().resign(Stone::Black);
    let record = game.record();
    assert_eq!(record["result"], "W+R");
    assert!(record["sgf"].as_str().unwrap().contains("RE[W+R]"));
}

#[test]
fn take_back_undoes_the_persons_move_and_the_models_reply() {
    let (session, game) = game("9");
    person(&session, "E5");
    game.play("D5", None).unwrap();
    person(&session, "F5");
    game.play("pass", None).unwrap();
    let mut state = session.lock();
    assert_eq!(state.take_back(), 2);
    assert_eq!(state.game.moves().len(), 2);
    assert_eq!(state.game.turn(), Some(Stone::Black));
}

#[test]
fn setup_reads_the_size_and_the_handicap() {
    for (setup, n, h) in [("13 h3", 13, 3), ("19", 19, 0), ("9", 9, 0), ("h4", 19, 4), ("13 handicap 2", 13, 2), (" 19 H9 ", 19, 9)] {
        let (session, _) = game(setup);
        let state = session.lock();
        assert_eq!((state.game.n(), state.game.handicap()), (n, h), "{setup}");
    }
    let session = Session::new();
    let game = GoGame::new(session.clone());
    assert!(game.start(&json!({"setup": "10"})).unwrap_err().contains("9, 13 or 19"));
    assert!(game.start(&json!({"setup": "13 h1"})).unwrap_err().contains("2 to 9"));
    assert!(game.start(&json!({"play_as": "green"})).is_err());
    let text = game.start(&json!({"play_as": "black", "setup": "9"})).unwrap();
    assert!(text.contains("You are Black"), "{text}");
}

#[test]
fn two_people_and_the_model_watching() {
    let (session, game) = game("9");
    session.lock().new_game(Opponent::Person, Stone::Black, 9, 0);
    assert!(describe(&session.lock()).contains("no side"));
    assert!(game.play("E5", None).is_err());
    person(&session, "E5");
    person(&session, "D5");
    assert_eq!(session.lock().game.moves().len(), 2);
    assert!(game.wait(SHORT), "the model has no side: nothing to wait for");
    // One Accept at the board ends a count between two people.
    person(&session, "pass");
    person(&session, "pass");
    assert!(session.lock().board_accept());
    assert!(session.lock().game.outcome().is_some());
}
