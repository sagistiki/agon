//! The seat for the person: a model plays the person's colour; the board waits while it does.

use agon_go::live::GoGame;
use agon_go::session::{Opponent, Session};
use game_mcp::hub::LiveGame;
use go_core::{Game, Move, Stone};

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Stone::Black, 9, 0);
    let game = GoGame::new(session.clone());
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert!(!session.lock().board_may_play(), "the board waits while Helper plays");
    let state = game.your_state();
    assert!(state.starts_with("You play for the person") && state.contains("You are Black (X)") && state.contains("It is your move"), "{state}");
    assert!(!state.contains("The person") && !state.contains("the person's"), "the other side is your opponent: {state}");
    let played = game.your_play("E5", Some("The centre.")).unwrap();
    assert!(played.starts_with("E5; your opponent moves next"), "{played}");
    let against = game.state();
    assert!(against.contains("The person's last move: E5"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "The centre.");
    assert!(record["sgf"].as_str().unwrap().contains("PB[Person (played by Helper)]"));
    assert!(game.your_play("A1", None).unwrap_err().contains("not your turn"));
    game.your_leave();
    assert!(session.lock().you.is_none());
}

#[test]
fn the_seat_for_you_takes_part_in_the_count() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Stone::White, 9, 0);
    session.lock().game = Game::from_rows(&[". . . X O . . . ."; 9], Stone::Black).unwrap();
    let game = GoGame::new(session.clone());
    game.your_seen(None, Some("Helper"));
    game.play("pass", None).unwrap();
    let played = game.your_play("pass", None).unwrap();
    assert!(played.contains("count"), "{played}");
    assert!(!session.lock().board_may_count(), "the board waits while Helper counts");
    assert!(game.your_state().contains("What you may send"));
    game.your_play("accept", None).unwrap();
    assert!(!game.your_wait(std::time::Duration::from_millis(20)), "Helper waits for the other side");
    game.play("accept", None).unwrap();
    assert_eq!(session.lock().game.result(), "W+16.5");
    let steps = session.lock().record()["count_steps"].clone();
    assert_eq!(steps[0]["by"], "model for you");
}

#[test]
fn take_back_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    {
        let mut s = session.lock();
        s.new_game(Opponent::Model, Stone::Black, 9, 0);
        assert!(s.board_play(Move::parse("E5", 9).unwrap()), "the person plays");
    }
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert_eq!(session.lock().take_back(), 0, "nothing is taken back while Helper plays for the person");
    session.you_leave();
    assert!(session.lock().take_back() > 0, "the person's move comes back once the seat is theirs");
}
