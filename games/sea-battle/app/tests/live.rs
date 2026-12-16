//! The model lays out its own fleet: through `fleet`, `fleet random`, or by shooting.

use std::time::Duration;

use agon_sea_battle::live::{SeaBattleGame, describe};
use agon_sea_battle::session::Session;
use game_mcp::hub::LiveGame;
use sea_battle_core::{Fleet, Side, Square, Waters};

const OWN: &str = "a1-a5, c1-c4, e1-e3, g1-g3, i1-i2";

/// A game where the person shoots first and has laid out their fleet.
fn person_first_and_ready() -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Side::One, Fleet::Classic, Side::One, 11);
        assert!(state.ready());
    }
    session
}

#[test]
fn the_model_lays_out_its_own_fleet() {
    let session = person_first_and_ready();
    let mut state = session.lock();
    assert!(!state.model_ready(), "a new game leaves the model's fleet to the model");
    assert!(describe(&state).contains("Lay out your fleet"), "{}", describe(&state));
    // The person may not shoot at a fleet that is still being laid out.
    assert!(!state.person_shoots(Square::parse("e5").unwrap()));
    let reply = state.model_shoots(&format!("fleet {OWN}"), Some("Spread along the top.")).unwrap();
    assert!(reply.contains("carrier at a1-a5") && reply.contains("The person shoots first"), "{reply}");
    // The hub writes "Played {reply}.": the reply reads on from "Played" and ends bare.
    assert!(reply.starts_with("your fleet (") && !reply.ends_with('.'), "{reply}");
    assert!(state.model_ready());
    let me = state.model_side();
    assert_eq!(state.game.waters(me), &Waters::read(Fleet::Classic, OWN).unwrap());
    let again = state.model_shoots(&format!("fleet {OWN}"), None).unwrap_err();
    assert!(again.contains("laid out already"), "{again}");
    assert!(state.person_shoots(Square::parse("e5").unwrap()));
    assert_eq!(state.record()["laid_out"]["model"], "own");
}

#[test]
fn a_fleet_written_wrong_is_refused_and_changes_nothing() {
    let session = person_first_and_ready();
    let mut state = session.lock();
    let before = state.game.waters(state.model_side()).clone();
    let why = state.model_shoots("fleet a1-a5, c1-c4", None).unwrap_err();
    assert!(why.contains("5 ships"), "{why}");
    assert!(!state.model_ready());
    assert_eq!(state.game.waters(state.model_side()), &before);
}

#[test]
fn fleet_random_lays_it_out_for_the_model() {
    let session = person_first_and_ready();
    let mut state = session.lock();
    let reply = state.model_shoots("fleet random", None).unwrap();
    assert!(reply.contains("laid out at random") && reply.contains("carrier at"), "{reply}");
    assert!(state.model_ready());
    assert_eq!(state.record()["laid_out"]["model"], "random");
}

#[test]
fn the_models_first_shot_keeps_the_layout_it_was_given() {
    let session = Session::new();
    let mut state = session.lock();
    state.new_game(Side::One, Fleet::Classic, Side::Two, 12);
    // While the person still lays out, a shot is refused and nothing is settled.
    assert!(state.model_shoots("e5", None).is_err());
    assert!(!state.model_ready());
    assert!(state.ready());
    let before = state.game.waters(state.model_side()).ships.clone();
    assert!(state.model_shoots("e5", Some("The middle first.")).is_ok());
    assert!(state.model_ready());
    assert_eq!(state.game.waters(state.model_side()).ships, before);
    assert_eq!(state.record()["laid_out"]["model"], "random");
}

#[test]
fn game_wait_returns_while_the_models_fleet_waits_for_it() {
    let session = Session::new();
    let game = SeaBattleGame::new(session.clone());
    game.start(&serde_json::json!({"play_as": "second"})).unwrap();
    // The person is still laying out, but the model has its own fleet to lay out: no waiting.
    assert!(game.wait(Duration::from_millis(50)));
    game.play("fleet random", None).unwrap();
    assert!(!game.wait(Duration::from_millis(50)), "now it waits for the person");
}

#[test]
fn the_examples_the_model_is_shown_are_fleets() {
    for fleet in [Fleet::Classic, Fleet::Ten] {
        let example = agon_sea_battle::live::fleet_example(fleet);
        let spans = example.strip_prefix("fleet ").unwrap();
        assert!(Waters::read(fleet, spans).is_ok(), "{example}: {:?}", Waters::read(fleet, spans).err());
    }
}
