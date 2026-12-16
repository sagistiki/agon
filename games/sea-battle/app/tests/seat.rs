//! The seat for the person: a model lays out the person's fleet and shoots for them; the
//! board waits meanwhile. It sees the person's fleet, never the model's.

use agon_sea_battle::live::SeaBattleGame;
use agon_sea_battle::session::Session;
use game_mcp::hub::LiveGame;
use sea_battle_core::{Fleet, Side, Square, Waters};

/// The model's fleet and the person's, laid out by text: no ship of one lies where a ship of
/// the same kind lies in the other.
const MODEL_FLEET: &str = "a1-a5, c3-f3, h2-h4, e8-g8, j9-j10";
const PERSON_FLEET: &str = "a10-e10, b6-b9, d5-d7, g1-i1, j3-j4";

/// Each ship of a fleet as the state writes it: "carrier at a1-a5".
fn ships(fleet: &str) -> Vec<String> {
    let waters = Waters::read(Fleet::Classic, fleet).unwrap();
    waters.ships.iter().map(|s| format!("{} at {}", s.kind.name(), agon_sea_battle::live::span(s))).collect()
}

/// A game the person shoots first in, the model's fleet laid out by its own text.
fn game_with_model_fleet() -> (Session, SeaBattleGame) {
    let session = Session::new();
    session.lock().new_game(Side::One, Fleet::Classic, Side::One, 11);
    let game = SeaBattleGame::new(session.clone());
    game.play(&format!("fleet {MODEL_FLEET}"), None).unwrap();
    (session, game)
}

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let (session, game) = game_with_model_fleet();
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    {
        let mut state = session.lock();
        assert!(!state.shuffle() && !state.ready(), "the board waits while Helper lays out");
        assert!(!state.person_shoots(Square::parse("e5").unwrap()));
    }
    let state = game.your_state();
    assert!(state.starts_with("You play for the person") && state.contains("Lay out your fleet now"), "{state}");
    let laid = game.your_play(&format!("fleet {PERSON_FLEET}"), Some("Along the edges.")).unwrap();
    assert!(laid.contains("carrier at a10-e10") && laid.contains("You shoot first") && !laid.ends_with('.'), "{laid}");
    assert_eq!(session.lock().game.waters(Side::One), &Waters::read(Fleet::Classic, PERSON_FLEET).unwrap());
    let state = game.your_state();
    assert!(state.contains("It is your shot"), "{state}");
    assert!(!state.contains("the person's shot"), "{state}");
    assert!(!session.lock().person_shoots(Square::parse("e5").unwrap()), "the board waits while Helper shoots");
    let played = game.your_play("e5", Some("The middle first.")).unwrap();
    assert!(played.starts_with("e5: a miss") && !played.ends_with('.'), "{played}");
    let against = game.state();
    assert!(against.contains("The person's last shot: e5: a miss"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "The middle first.");
    assert_eq!(record["players"]["person"]["played_for_by"], "Helper");
    assert_eq!(record["laid_out"]["for_you"], "own");
    assert_eq!(record["laid_out"]["for_you_reason"], "Along the edges.");
    assert!(game.your_play("f5", None).unwrap_err().contains("not your turn"));
    game.your_leave();
    assert!(session.lock().you.is_none());
}

#[test]
fn the_seat_for_you_sees_only_the_persons_hidden_things() {
    let (session, game) = game_with_model_fleet();
    game.your_seen(Some(("gemini-cli", "1.0")), None);
    game.your_play(&format!("fleet {PERSON_FLEET}"), None).unwrap();
    // A hit on the model's carrier (a1), not a sinking; then the model hits the person's (a10).
    game.your_play("a1", None).unwrap();
    game.play("a10", None).unwrap();

    let (theirs, mine) = {
        let state = session.lock();
        (state.game.waters(Side::Two).clone(), state.game.waters(Side::One).clone())
    };
    let for_you = game.your_state();
    for ship in ships(MODEL_FLEET) {
        assert!(!for_you.contains(&ship), "the model's {ship}: {for_you}");
    }
    assert!(for_you.contains(&theirs.ascii(false)) && !for_you.contains(&theirs.ascii(true)), "the model's ships unhit, like c3: {for_you}");
    for ship in ships(PERSON_FLEET) {
        assert!(for_you.contains(&ship), "the person's own {ship}: {for_you}");
    }
    assert!(for_you.contains(&mine.ascii(true)), "{for_you}");
    let (caption, _) = game.your_picture(448);
    for ship in ships(MODEL_FLEET) {
        assert!(!caption.contains(&ship), "{caption}");
    }

    let against = game.state();
    for ship in ships(PERSON_FLEET) {
        assert!(!against.contains(&ship), "the person's {ship}: {against}");
    }
    assert!(against.contains(&mine.ascii(false)) && !against.contains(&mine.ascii(true)), "{against}");

    // The pictures draw only their own side's fleet: another fleet across leaves them alike.
    let picture = |model: &str, person: &str, for_you: bool| {
        let session = Session::new();
        session.lock().new_game(Side::One, Fleet::Classic, Side::One, 11);
        let game = SeaBattleGame::new(session.clone());
        game.play(&format!("fleet {model}"), None).unwrap();
        game.your_seen(None, None);
        game.your_play(&format!("fleet {person}"), None).unwrap();
        if for_you { game.your_picture(448).1 } else { game.picture(448).1 }
    };
    let other = "a1-e1, a3-d3, a5-c5, a7-c7, a9-b9";
    assert_eq!(picture(MODEL_FLEET, PERSON_FLEET, true), picture(other, PERSON_FLEET, true), "the model's fleet is not drawn for you");
    assert_eq!(picture(MODEL_FLEET, PERSON_FLEET, false), picture(MODEL_FLEET, other, false), "the person's fleet is not drawn for the model");
    assert_ne!(picture(MODEL_FLEET, PERSON_FLEET, true), picture(MODEL_FLEET, other, true), "the person's fleet is drawn for you");
}
