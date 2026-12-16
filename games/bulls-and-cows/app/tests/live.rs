//! The model's side of Bulls and Cows: codes first and once, the person's code never reaching
//! the model, the state it reads, a whole game.

use agon_bulls::live::BullsGame;
use agon_bulls::session::Session;
use bulls_core::{Outcome, Side};
use game_mcp::hub::LiveGame;
use game_mcp::records::Store;
use serde_json::json;

/// A game with the person first, their code 9638; the model sits as "Tester".
fn game() -> (Session, BullsGame) {
    let session = Session::new();
    let game = BullsGame::new(session.clone());
    game.start(&json!({"play_as": "second", "name": "Tester"})).unwrap();
    game.seen(Some(("claude-code", "2.1")));
    session.lock().person_code("9638").unwrap();
    (session, game)
}

#[test]
fn codes_come_first_and_once() {
    let (_, game) = game();
    assert!(game.play("guess 1234", None).unwrap_err().contains("code first"));
    let said = game.play("code 4721", Some("Spread out.")).unwrap();
    assert!(said.contains("4721"), "{said}");
    assert!(game.play("code 1234", None).unwrap_err().contains("already"));
    assert!(game.play("code 1123", None).is_err());
}

#[test]
fn the_persons_code_never_reaches_the_model() {
    let (session, game) = game();
    let dir = std::env::temp_dir().join(format!("agon-bulls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    session.lock().store = Some(Store::new(&dir));
    let mut said: Vec<String> = Vec::new();
    said.push(game.play("code 4721", None).unwrap());
    for (mine, theirs) in [("1234", "0123"), ("5678", "4567"), ("9630", "8920")] {
        session.lock().person_guess(mine).unwrap();
        said.push(game.play(&format!("guess {theirs}"), Some("Narrowing it down.")).unwrap());
        said.push(game.play("guess 1111", None).unwrap_err());
        said.push(game.play("guess 1234", None).unwrap_err());
    }
    said.push(game.state());
    said.push(game.picture(512).0);
    said.push(game.record().to_string());
    let saved = session.lock().save_record().unwrap();
    said.push(std::fs::read_to_string(saved).unwrap());
    for text in &said {
        assert!(!text.contains("9638"), "the person's code reached the model: {text}");
    }
    // Over: the record holds both codes.
    session.lock().person_guess("4721").unwrap();
    game.play("guess 1234", None).unwrap();
    assert_eq!(session.lock().game.outcome(), Some(Outcome::Won(Side::Person)));
    assert!(game.record().to_string().contains("9638"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_state_shows_both_columns_and_the_models_own_code() {
    let (session, game) = game();
    game.play("code 4721", None).unwrap();
    session.lock().person_guess("1234").unwrap();
    game.play("guess 0123", Some("Wide first.")).unwrap();
    let state = game.state();
    for words in ["Your code: 4721", "Your guesses at their code", "1) 0123: ", "Their guesses at your code", "1) 1234: no bulls, 3 cows", "guess"] {
        assert!(state.contains(words), "'{words}' missing in: {state}");
    }
    let (words, png) = game.picture(480);
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "{words}");
}

#[test]
fn a_whole_game_through_the_live_game() {
    let (session, game) = game();
    game.play("code 4721", None).unwrap();
    let mut n = 0;
    for theirs in ["0123", "4567", "8960", "9638"] {
        n += 1;
        session.lock().person_guess("5602").unwrap();
        game.play(&format!("guess {theirs}"), Some("Each answer narrows it.")).unwrap();
    }
    assert_eq!(session.lock().game.outcome(), Some(Outcome::Won(Side::Model)));
    let record = game.record();
    // Moves as in every game's record: the store counts them and analyses cite their ply.
    assert!(record.get("guesses").is_none());
    let moves = record["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 2 * n);
    assert_eq!(record["winner"], "model");
    assert_eq!(moves[1]["ply"], 2);
    assert_eq!(moves[1]["by"], "model");
    assert_eq!(moves[1]["move"], "guess 0123");
    assert_eq!((moves[1]["bulls"].as_u64(), moves[1]["cows"].as_u64()), (Some(0), Some(1)));
    assert_eq!(moves[1]["reason"], "Each answer narrows it.");
    assert_eq!(record["codes"]["person"], "9638");
    assert!(game.wait(std::time::Duration::from_millis(10)), "over: nothing to wait for");
}

#[test]
fn a_game_replaced_in_the_middle_is_saved_first() {
    let (session, game) = game();
    let dir = std::env::temp_dir().join(format!("agon-bulls-replace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    session.lock().store = Some(Store::new(&dir));
    game.play("code 4721", None).unwrap();
    session.lock().person_guess("5602").unwrap();
    game.play("guess 0123", Some("Wide first.")).unwrap();
    session.lock().new_game(4, Side::Person);
    let saved: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
    assert_eq!(saved.len(), 1, "the game in progress was saved before the new one");
    let text = std::fs::read_to_string(saved[0].path()).unwrap();
    assert!(text.contains("Wide first.") && !text.contains("9638"), "saved in progress, the codes still closed: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reasons_are_kept_on_one_line() {
    let (session, game) = game();
    game.play("code 4721", None).unwrap();
    session.lock().person_guess("5602").unwrap();
    game.play("guess 0123", Some("Left:\n  1234\n  5678\n\nTry the low digits.")).unwrap();
    assert_eq!(game.record()["moves"][1]["reason"], "Left: 1234 5678 Try the low digits.");
}

#[test]
fn the_last_guess_is_announced() {
    let (session, game) = game();
    game.play("code 4721", None).unwrap();
    session.lock().person_guess("4721").unwrap();
    let state = game.state();
    assert!(state.contains("The person cracked your code") && state.contains("one last guess"), "{state}");
    assert!(session.lock().last_guess_words().is_some_and(|w| w.contains("last guess")));
}

#[test]
fn the_persons_own_guess_is_written_without_a_second_scratch() {
    use agon_bulls::motion::{Cue, Shown};
    use agon_bulls::session::Event;
    let (session, game) = game();
    game.play("code 4721", None).unwrap();
    let mut shown = Shown::default();
    let cues = |shown: &mut Shown, index: usize| {
        let state = session.lock();
        shown.hear(&Event::Guessed { index }, &state, false);
        drop(state);
        let mut all = Vec::new();
        let start = 100.0 * (index as f64 + 1.0);
        for step in 0..400 {
            all.extend(shown.advance(start + f64::from(step) * 0.01));
        }
        all
    };
    session.lock().person_guess("5602").unwrap();
    let mine = cues(&mut shown, 0);
    assert!(!mine.contains(&Cue::Digit) && mine.contains(&Cue::Mark), "{mine:?}");
    game.play("guess 0123", None).unwrap();
    let theirs = cues(&mut shown, 1);
    assert!(theirs.contains(&Cue::Digit), "{theirs:?}");
}
