//! The seat for the person: a model writes the person's code and guesses; the page waits
//! meanwhile. It reads the person's code, never the model's.

use agon_bulls::live::BullsGame;
use agon_bulls::session::Session;
use bulls_core::Side;
use game_mcp::hub::LiveGame;

/// The model's code and the person's: digits that no guess below and no example in the
/// state's words spell out.
const MODEL_CODE: &str = "2945";
const PERSON_CODE: &str = "6318";

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(4, Side::Person);
    let game = BullsGame::new(session.clone());
    game.play(&format!("code {MODEL_CODE}"), None).unwrap();
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert!(session.lock().person_code(PERSON_CODE).is_err(), "the page waits while Helper writes");
    let state = game.your_state();
    assert!(state.starts_with("You play for the person") && state.contains("choose your secret code"), "{state}");
    let written = game.your_play(&format!("code {PERSON_CODE}"), None).unwrap();
    assert!(written.contains(PERSON_CODE) && !written.ends_with('.'), "{written}");
    let state = game.your_state();
    assert!(state.contains(&format!("Your code: {PERSON_CODE}")) && state.contains("Now: your guess"), "{state}");
    assert!(!state.contains("the person is guessing"), "{state}");
    assert!(session.lock().person_guess("1234").is_err(), "the page waits while Helper guesses");
    let played = game.your_play("guess 1234", Some("Start wide.")).unwrap();
    assert!(played.starts_with("1234: ") && !played.ends_with('.'), "{played}");
    let against = game.state();
    assert!(against.contains("Their guesses at your code:\n  1) 1234"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "Start wide.");
    assert_eq!(record["players"]["person"]["played_for_by"], "Helper");
    assert!(game.your_play("guess 5678", None).unwrap_err().contains("not your turn"));
    game.your_leave();
    assert!(session.lock().you.is_none());
}

/// The words cut at anything not a letter or digit.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

#[test]
fn the_seat_for_you_sees_only_the_persons_hidden_things() {
    let session = Session::new();
    session.lock().new_game(4, Side::Person);
    let game = BullsGame::new(session.clone());
    game.your_seen(Some(("gemini-cli", "1.0")), None);
    game.play(&format!("code {MODEL_CODE}"), None).unwrap();
    game.your_play(&format!("code {PERSON_CODE}"), None).unwrap();
    game.your_play("guess 1234", None).unwrap();
    game.play("guess 5678", None).unwrap();
    game.your_play("guess 7890", None).unwrap();

    let for_you = game.your_state();

    assert!(!words(&for_you).contains(&MODEL_CODE), "the model's code: {for_you}");
    assert!(!for_you.contains("2 9 4 5"), "{for_you}");
    assert!(words(&for_you).contains(&PERSON_CODE), "the person's own code: {for_you}");
    let (caption, _) = game.your_picture(448);
    assert!(!caption.contains(MODEL_CODE), "{caption}");

    let against = game.state();
    assert!(!words(&against).contains(&PERSON_CODE), "the person's code: {against}");
    assert!(words(&against).contains(&MODEL_CODE), "the model's own code: {against}");

    // The pictures draw only their own side's code: another code across leaves them alike.
    let picture = |model: &str, person: &str, for_you: bool| {
        let session = Session::new();
        session.lock().new_game(4, Side::Person);
        let game = BullsGame::new(session.clone());
        game.play(&format!("code {model}"), None).unwrap();
        session.lock().person_code(person).unwrap();
        if for_you { game.your_picture(448).1 } else { game.picture(448).1 }
    };
    assert_eq!(picture(MODEL_CODE, PERSON_CODE, true), picture("8076", PERSON_CODE, true), "the model's code is not drawn for you");
    assert_ne!(picture(MODEL_CODE, PERSON_CODE, true), picture(MODEL_CODE, "7031", true), "the person's code is drawn for you");
    assert_eq!(picture(MODEL_CODE, PERSON_CODE, false), picture(MODEL_CODE, "7031", false), "the person's code is not drawn for the model");
}
