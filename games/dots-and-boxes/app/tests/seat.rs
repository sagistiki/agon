//! The seat for the person: a model draws the person's lines; the board waits meanwhile.

use agon_dots::live::DotsGame;
use agon_dots::session::{Opponent, Session};
use dots_core::Side;
use game_mcp::hub::LiveGame;
use dots_core::Line;

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Side::First, 3);
    let game = DotsGame::new(session.clone());
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert!(!session.lock().board_may_draw(), "the board waits while Helper draws");
    let state = game.your_state();
    assert!(state.starts_with("You play for the person") && state.contains("You play blue") && state.contains("It is your turn"), "{state}");
    assert!(!state.contains("the person's turn"), "{state}");
    let played = game.your_play("a1-b1", Some("A safe edge.")).unwrap();
    assert!(played.starts_with("a1-b1") && played.contains("your opponent draws next"), "{played}");
    let against = game.state();
    assert!(against.contains("The person's last turn: a1-b1"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "A safe edge.");
    assert!(game.your_play("b1-c1", None).unwrap_err().contains("not your turn"));
    game.your_leave();
    assert!(session.lock().you.is_none());
}

#[test]
fn take_back_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    {
        let mut s = session.lock();
        s.new_game(Opponent::Model, Side::First, 3);
        assert!(s.board_draw(Line::parse("a1-b1", 3).unwrap()), "the person draws");
    }
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert_eq!(session.lock().take_back(), 0, "nothing is taken back while Helper plays for the person");
    session.you_leave();
    assert!(session.lock().take_back() > 0, "the person's move comes back once the seat is theirs");
}
