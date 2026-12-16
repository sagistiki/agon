//! The seat for the person: a model plays white for the person; the board waits meanwhile.

use std::time::Duration;

use chess_core::{Color, Game};
use game_mcp::hub::LiveGame;
use mcp_chess::live::ChessGame;
use mcp_chess::session::{Opponent, Session};
use chess_core::Square;

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Color::White, Game::new());
    let game = ChessGame::new(session.clone());
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    {
        let mut state = session.lock();
        assert!(!state.board_may_move(), "the board waits while Helper plays");
        let e4 = chess_core::parse_move(state.game.position(), "e4").unwrap();
        assert!(state.board_move(e4.from, e4.to, None).is_err(), "a hand at the board moves nothing");
    }
    let state = game.your_state();
    assert!(
        state.starts_with("You play for the person")
            && state.contains("You play white")
            && state.contains("white (you) to move")
            && state.contains("Your legal moves"),
        "{state}"
    );
    assert!(state.contains("Your opponent plays black"), "{state}");
    assert!(!state.contains("The person") && !state.contains("the person's"), "the other side is your opponent: {state}");
    assert!(game.your_wait(Duration::from_millis(10)), "it is the person's move");
    let (words, png) = game.your_picture(256);
    assert!(!png.is_empty() && words.contains("white (you) to move"), "{words}");
    let played = game.your_play("e4", Some("The centre.")).unwrap();
    assert_eq!(played, "e4");
    let against = game.state();
    assert!(against.contains("Last move: e4 (e2e4) by white (the person)"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "The centre.");
    assert_eq!(record["players"]["white"]["played_for_by"], "Helper");
    assert!(game.your_play("e5", None).unwrap_err().contains("not your turn"));
    assert!(!game.your_wait(Duration::from_millis(10)), "the opponent is to move");
    game.play("e5", None).unwrap();
    let state = game.your_state();
    assert!(state.contains("Last move: e5 (e7e5) by black (your opponent)"), "{state}");
    game.your_leave();
    assert!(session.lock().you.is_none());
    assert!(session.lock().board_may_move(), "the board is the person's again");
}

#[test]
fn a_draw_offer_is_answered_at_the_board() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Color::White, Game::new());
    let game = ChessGame::new(session.clone());
    game.your_seen(None, Some("Helper"));
    game.your_play("e4", None).unwrap();
    game.act("offer_draw").unwrap();
    let state = game.your_state();
    assert!(state.contains("Your opponent offers a draw") && !state.contains("game_action"), "the seat for the person has no actions: {state}");
}

#[test]
fn take_back_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    {
        let mut s = session.lock();
        s.new_game(Opponent::Model, Color::White, Game::new());
        s.board_move(Square::parse("e2").unwrap(), Square::parse("e4").unwrap(), None).unwrap();
    }
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert_eq!(session.lock().take_back(), 0, "nothing is taken back while Helper plays for the person");
    session.you_leave();
    assert!(session.lock().take_back() > 0, "the person's move comes back once the seat is theirs");
}
