//! The seat for the person: a model plays white for the person; the board waits meanwhile.

use std::time::Duration;

use agon_checkers::live::CheckersGame;
use agon_checkers::session::{Opponent, Session};
use checkers_core::{Game, Rules, Side};
use game_mcp::hub::LiveGame;

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Side::White, Game::new(Rules::Flying));
    let game = CheckersGame::new(session.clone());
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    {
        let mut state = session.lock();
        assert!(!state.board_may_move(), "the board waits while Helper plays");
        let mv = state.game.read("c3-d4").unwrap();
        assert!(!state.board_move(&mv), "a hand at the board moves nothing");
    }
    let state = game.your_state();
    assert!(
        state.starts_with("You play for the person")
            && state.contains("You play white")
            && state.contains("white (you) to move")
            && state.contains("You may play:"),
        "{state}"
    );
    assert!(state.contains("Your opponent plays black") && state.contains("black (your opponent) pieces"), "{state}");
    assert!(!state.contains("The person") && !state.contains("the person's"), "the other side is your opponent: {state}");
    assert!(game.your_wait(Duration::from_millis(10)), "it is the person's move");
    let (words, png) = game.your_picture(256);
    assert!(!png.is_empty() && words.contains("drawn from white's side"), "{words}");
    let played = game.your_play("c3-d4", Some("Toward the centre.")).unwrap();
    assert_eq!(played, "c3-d4");
    let against = game.state();
    assert!(against.contains("Last move: white (the person) played c3-d4"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "Toward the centre.");
    assert_eq!(record["players"]["white"]["played_for_by"], "Helper");
    assert!(game.your_play("e3-f4", None).unwrap_err().contains("not your turn"));
    assert!(!game.your_wait(Duration::from_millis(10)), "the opponent is to move");
    game.play("f6-g5", None).unwrap();
    let state = game.your_state();
    assert!(state.contains("Last move: black (your opponent) played f6-g5"), "{state}");
    game.your_leave();
    assert!(session.lock().you.is_none());
    assert!(session.lock().board_may_move(), "the board is the person's again");
}

#[test]
fn take_back_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    {
        let mut s = session.lock();
        s.new_game(Opponent::Model, Side::White, Game::new(Rules::Flying));
        let first = s.game.legal_moves()[0].clone();
        assert!(s.board_move(&first), "the person moves");
    }
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert_eq!(session.lock().take_back(), 0, "nothing is taken back while Helper plays for the person");
    session.you_leave();
    assert!(session.lock().take_back() > 0, "the person's move comes back once the seat is theirs");
}
