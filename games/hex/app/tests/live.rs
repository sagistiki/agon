//! The model's side of Hex, through the live game the hub serves.

use std::time::Duration;

use agon_hex::live::{HexGame, describe};
use agon_hex::session::{Opponent, Session};
use game_mcp::hub::LiveGame;
use hex_core::{Cell, Colour, Move};
use serde_json::json;

/// A game against the model on 11 by 11, the person (red) first, the swap rule on.
fn game() -> (Session, HexGame) {
    let session = Session::new();
    let game = HexGame::new(session.clone());
    game.start(&json!({"play_as": "second", "name": "Tester"})).unwrap();
    (session, game)
}

fn person(session: &Session, text: &str) {
    let n = session.lock().game.n();
    let m = Move::parse(text, n).unwrap();
    assert!(session.lock().board_play(m), "the person's {text}");
}

const SHORT: Duration = Duration::from_millis(50);

#[test]
fn the_state_shows_the_rhombus_and_the_sides() {
    let (session, game) = game();
    person(&session, "c2");
    let state = game.state();
    for words in ["You are blue (B)", "column a", "R", "empty tiles", "swap"] {
        assert!(state.contains(words), "missing '{words}':\n{state}");
    }
    // Each row is shifted one more space than the one above.
    let rows: Vec<&str> = state.lines().filter(|l| l.trim_start().starts_with(char::is_numeric) && l.contains(". ") && !l.contains("tiles")).collect();
    assert_eq!(rows.len(), 11, "{state}");
    let indent = |l: &str| l.find(|c: char| c == '.' || c == 'R' || c == 'B').unwrap();
    assert!(indent(rows[1]) > indent(rows[0]) && indent(rows[10]) > indent(rows[9]), "{state}");
    game.play("d4", None).unwrap();
    assert!(!game.state().contains("with swap"), "the swap is no longer offered after the first answer");
}

#[test]
fn the_model_may_swap_the_persons_first_tile() {
    let (session, game) = game();
    person(&session, "c2");
    let reply = game.play("swap", Some("The first tile is strong.")).unwrap();
    assert!(reply.contains("b3"), "{reply}");
    assert!(!reply.ends_with('.'), "the hub adds the period: {reply}");
    assert_eq!(session.lock().game.stone(Cell { col: 1, row: 2 }), Some(Colour::Blue));
    person(&session, "f6");
    assert!(game.play("swap", None).is_err());
}

#[test]
fn refusals_say_how_a_tile_is_written() {
    let (session, game) = game();
    assert!(game.play("f6", None).unwrap_err().contains("game_wait"), "the person moves first");
    person(&session, "f6");
    assert!(game.play("z99", None).unwrap_err().contains("f6"));
    assert!(game.play("f6", None).unwrap_err().contains("taken"));
}

#[test]
fn take_back_undoes_the_persons_move_and_the_models_reply() {
    let (session, game) = game();
    person(&session, "f6");
    game.play("e7", None).unwrap();
    person(&session, "g5");
    game.play("d8", None).unwrap();
    let mut state = session.lock();
    assert_eq!(state.take_back(), 2);
    assert_eq!(state.game.moves().len(), 2);
    assert_eq!(state.game.turn(), Some(Colour::Red));
}

#[test]
fn two_people_and_the_model_watching() {
    let (session, game) = game();
    session.lock().new_game(Opponent::Person, Colour::Red, 11, true);
    assert!(describe(&session.lock()).contains("no side"));
    assert!(game.play("f6", None).is_err());
    person(&session, "f6");
    person(&session, "e5");
    assert_eq!(session.lock().game.moves().len(), 2);
    assert!(game.wait(SHORT), "the model has no side: nothing to wait for");
}

#[test]
fn a_whole_game_through_the_live_game() {
    let session = Session::new();
    let game = HexGame::new(session.clone());
    game.start(&json!({"play_as": "second", "setup": "9 noswap"})).unwrap();
    assert_eq!(game.record()["game"], "hex", "open while playing");
    // The person scatters along row 1; the model joins row 5 from a to i.
    for c in "abcdefghi".chars() {
        person(&session, &format!("{c}1"));
        game.play(&format!("{c}5"), Some("Straight across.")).unwrap();
        if session.lock().finished() {
            break;
        }
    }
    assert!(game.wait(SHORT), "over: nothing to wait for");
    let record = game.record();
    assert_eq!(record["size"], 9);
    assert_eq!(record["swap_rule"], false);
    assert_eq!(record["winner"], "blue");
    let chain: Vec<&str> = record["chain"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    assert_eq!(chain.first(), Some(&"a5"));
    let moves = record["moves"].as_array().unwrap();
    for key in ["ply", "by", "colour", "move", "seconds", "reason"] {
        assert!(moves[0].get(key).is_some(), "moves carry '{key}'");
    }
}

#[test]
fn the_model_is_told_of_the_swap_both_ways() {
    let session = Session::new();
    let game = HexGame::new(session.clone());
    game.start(&json!({"play_as": "first"})).unwrap();
    let state = game.state();
    assert!(state.contains("The swap rule is on"), "{state}");
    game.play("c2", None).unwrap();
    assert!(session.lock().board_play(Move::Swap));
    let state = game.state();
    assert!(state.contains("your first tile c2 is now theirs as b3"), "{state}");
    assert!(!state.contains("Your last move: c2"), "{state}");
}

#[test]
fn the_letters_stand_over_their_columns() {
    let (_, game) = game();
    let state = game.state();
    let lines: Vec<&str> = state.lines().collect();
    let header = lines.iter().position(|l| l.trim_start().starts_with("a b c")).unwrap();
    let row1 = lines[header + 1];
    assert_eq!(lines[header].find('a'), row1.find('.'), "the a over a1:\n{}\n{row1}", lines[header]);
    // And again under the last row, aligned with it.
    let last = lines[header + 11];
    let under = lines[header + 12];
    assert_eq!(under.find('a'), last.find('.'), "{last}\n{under}");
}

#[test]
fn setup_reads_the_swap_rule_loosely() {
    for (setup, swap) in [("11 swap off", false), ("noswap", false), ("9 no swap", false), ("13", true)] {
        let session = Session::new();
        let game = HexGame::new(session.clone());
        game.start(&json!({"setup": setup})).unwrap();
        assert_eq!(session.lock().game.swap_rule(), swap, "{setup}");
    }
}
