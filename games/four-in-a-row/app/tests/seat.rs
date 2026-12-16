//! The seat for the person: a model drops the person's discs; the frame waits meanwhile.

use std::time::Duration;

use agon_four_in_a_row::live::FourGame;
use agon_four_in_a_row::session::{Opponent, Session};
use four_in_a_row_core::Side;
use game_mcp::hub::LiveGame;

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Side::First);
    let game = FourGame::new(session.clone());
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert!(!session.lock().board_may_move(), "the frame waits while Helper plays");
    assert!(!session.lock().board_drop(3), "a hand at the frame drops nothing");
    let state = game.your_state();
    assert!(
        state.starts_with("You play for the person")
            && state.contains("You play first, your discs are X")
            && state.contains("first (you, X) to move")
            && state.contains("You may drop into columns"),
        "{state}"
    );
    assert!(state.contains("Your opponent plays second (O)"), "{state}");
    assert!(!state.contains("The person") && !state.contains("the person's"), "the other side is your opponent: {state}");
    assert!(game.your_wait(Duration::from_millis(10)), "it is the person's move");
    let (words, png) = game.your_picture(256);
    assert!(!png.is_empty() && words.contains("your discs are red"), "{words}");
    let played = game.your_play("4", Some("The middle.")).unwrap();
    assert_eq!(played, "column 4, landing on row 1");
    let against = game.state();
    assert!(against.contains("Last move: first (the person, X) dropped into column 4"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "The middle.");
    assert_eq!(record["players"]["first"]["played_for_by"], "Helper");
    assert!(game.your_play("3", None).unwrap_err().contains("not your turn"));
    assert!(!game.your_wait(Duration::from_millis(10)), "the opponent is to move");
    game.play("4", None).unwrap();
    let state = game.your_state();
    assert!(state.contains("Last move: second (your opponent, O) dropped into column 4, landing on row 2"), "{state}");
    game.your_leave();
    assert!(session.lock().you.is_none());
    assert!(session.lock().board_may_move(), "the frame is the person's again");
}

#[test]
fn take_back_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    {
        let mut s = session.lock();
        s.new_game(Opponent::Model, Side::First);
        assert!(s.board_drop(3), "the person drops");
    }
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert_eq!(session.lock().take_back(), 0, "nothing is taken back while Helper plays for the person");
    session.you_leave();
    assert!(session.lock().take_back() > 0, "the person's move comes back once the seat is theirs");
}
