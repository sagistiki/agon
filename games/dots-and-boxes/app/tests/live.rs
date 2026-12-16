//! The model's side of Dots and Boxes, through the live game the hub serves.

use std::time::Duration;

use agon_dots::live::{DotsGame, describe};
use agon_dots::session::{Opponent, Session};
use dots_core::{BoxAt, Line, Side};
use game_mcp::hub::LiveGame;
use serde_json::json;

/// A game against the model on 5 by 5, the person first.
fn game() -> (Session, DotsGame) {
    let session = Session::new();
    let game = DotsGame::new(session.clone());
    game.start(&json!({"play_as": "second", "name": "Tester"})).unwrap();
    (session, game)
}

fn person(session: &Session, text: &str) {
    let line = Line::parse(text, session.lock().game.n()).unwrap();
    assert!(session.lock().board_draw(line), "the person's {text}");
}

const SHORT: Duration = Duration::from_millis(50);

#[test]
fn a_model_turn_of_several_lines() {
    let (session, game) = game();
    person(&session, "b1-c1");
    game.play("b1-b2", None).unwrap();
    person(&session, "c1-c2");
    game.play("c1-d1", None).unwrap();
    person(&session, "d1-d2");
    let reply = game.play("b2-c2", Some("Take the box.")).unwrap();
    assert!(reply.contains("closes b1") && reply.contains("Draw again"), "{reply}");
    assert!(!reply.ends_with('.'), "the hub adds the period: {reply}");
    assert!(game.wait(SHORT), "still the model's turn: no waiting");
    let reply = game.play("c2-d2", None).unwrap();
    assert!(reply.contains("closes c1") && reply.contains("2 now"), "{reply}");
    let reply = game.play("a5-b5", None).unwrap();
    assert!(!reply.contains("Draw again"), "{reply}");
    assert!(!game.wait(SHORT), "the person's turn now");
}

#[test]
fn the_state_shows_the_board_and_the_open_lines() {
    let (session, game) = game();
    person(&session, "b1-c1");
    let state = game.state();
    for words in ["+---+", "Lines still open:", "a1-b1", "The person's last turn: b1-c1", "Boxes: you 0, the person 0"] {
        assert!(state.contains(words), "missing '{words}':\n{state}");
    }
    assert!(!state.contains("b1-c1,"), "a drawn line is not listed as open:\n{state}");
}

#[test]
fn refusals_say_how_a_line_is_written() {
    let (session, game) = game();
    assert!(game.play("a1-b1", None).unwrap_err().contains("game_wait"), "the person draws first");
    person(&session, "a1-b1");
    assert!(game.play("z9", None).unwrap_err().contains("a1-b1"));
    assert!(game.play("b1-a1", None).unwrap_err().contains("already"));
}

#[test]
fn take_back_undoes_the_persons_turn_and_the_models_reply() {
    let (session, game) = game();
    person(&session, "a1-b1");
    game.play("a1-a2", None).unwrap();
    person(&session, "b1-b2");
    game.play("e5-f5", None).unwrap();
    person(&session, "a2-b2");
    assert_eq!(session.lock().game.owner(BoxAt { col: 0, row: 0 }), Some(Side::First));
    person(&session, "c4-d4");
    game.play("e6-f6", None).unwrap();
    let mut state = session.lock();
    assert_eq!(state.take_back(), 3);
    assert_eq!(state.game.owner(BoxAt { col: 0, row: 0 }), None);
    assert_eq!(state.game.turn(), Some(state.person));
    drop(state);

    // Two people at one board: only the last turn goes.
    let mut state = session.lock();
    state.new_game(Opponent::Person, Side::First, 5);
    assert!(state.board_draw(Line::parse("a1-b1", 5).unwrap()));
    assert!(state.board_draw(Line::parse("c1-d1", 5).unwrap()));
    assert_eq!(state.take_back(), 1);
    assert_eq!(state.game.turn(), Some(Side::Second));
}

#[test]
fn two_people_and_the_model_watching() {
    let (session, game) = game();
    session.lock().new_game(Opponent::Person, Side::First, 5);
    assert!(describe(&session.lock()).contains("no side"));
    assert!(game.play("a1-b1", None).is_err());
    person(&session, "a1-b1");
    person(&session, "b1-c1");
    assert_eq!(session.lock().game.moves().len(), 2);
    assert_eq!(session.lock().blue(), Side::First);
}

#[test]
fn a_whole_game_through_the_live_game() {
    let session = Session::new();
    let game = DotsGame::new(session.clone());
    game.start(&json!({"play_as": "second", "setup": "3x3"})).unwrap();
    // Open while playing: nothing is hidden in this game.
    assert_eq!(game.record()["game"], "dots_and_boxes");
    loop {
        let (finished, models, next) = {
            let state = session.lock();
            (state.finished(), state.model_side() == state.game.turn(), state.game.open_lines().first().copied())
        };
        if finished {
            break;
        }
        let next = next.unwrap();
        if models {
            game.play(&next.to_string(), Some("The first open line.")).unwrap();
        } else {
            assert!(session.lock().board_draw(next));
        }
    }
    let record = game.record();
    assert_eq!(record["size"], 3);
    let moves = record["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 24);
    for key in ["ply", "by", "side", "move", "boxes", "again", "seconds", "reason"] {
        assert!(moves[0].get(key).is_some(), "moves carry '{key}'");
    }
    assert!(moves.iter().any(|m| m["reason"] == "The first open line."));
    assert_eq!(record["boxes"].as_object().unwrap().len(), 9);
    assert!(record["winner"].is_string() || record["result"] == "1/2-1/2");
}

#[test]
fn the_reason_stays_through_a_run_of_lines() {
    let (session, game) = game();
    person(&session, "b1-c1");
    game.play("b1-b2", None).unwrap();
    person(&session, "c1-c2");
    game.play("c1-d1", None).unwrap();
    person(&session, "d1-d2");
    game.play("b2-c2", Some("Take both boxes.")).unwrap();
    game.play("c2-d2", None).unwrap();
    assert_eq!(session.lock().last_reason(), Some("Take both boxes."));
}

#[test]
fn the_score_on_show_follows_the_tiles() {
    use agon_dots::motion::Shown;
    use agon_dots::session::Event;
    let (session, game) = game();
    person(&session, "b1-c1");
    game.play("b1-b2", None).unwrap();
    person(&session, "c1-c2");
    game.play("c1-d1", None).unwrap();
    person(&session, "d1-d2");
    let mut shown = Shown::default();
    {
        let state = session.lock();
        shown.catch_up(state.game.moves().len());
    }
    game.play("b2-c2", None).unwrap();
    let state = session.lock();
    let model = state.model_side().unwrap();
    let index = state.game.moves().len() - 1;
    shown.hear(&Event::Drawn { index }, &state, 1.0);
    shown.advance(10.0);
    assert_eq!(state.game.score(model), 1);
    assert_eq!(shown.boxes(&state, model, 10.0), 0, "the tile has not dropped in yet");
    for k in 1..=100 {
        shown.advance(10.0 + f64::from(k) * 0.01);
    }
    assert_eq!(shown.boxes(&state, model, 11.0), 1);
}
