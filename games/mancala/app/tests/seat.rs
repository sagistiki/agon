//! The seat for the person: while a model plays for them the board takes no hand; once they
//! take the seat back it does again.

use agon_mancala::session::{Opponent, Session};
use mancala_core::Side;

#[test]
fn the_board_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Side::First, 4);
    session.you_seen(Some(("claude-code", "2.0")), Some("Helper"));
    assert!(!session.lock().board_may_move(), "the board holds still while Helper plays for the person");
    assert!(!session.lock().board_sow(3), "a click sows nothing");
    assert!(session.lock().game.moves().is_empty());
    session.you_leave();
    assert!(session.lock().board_sow(3), "the board is the person's again");
}

#[test]
fn the_model_for_you_plays_the_persons_side_only() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Side::Second, 4);
    session.you_seen(None, Some("Helper"));
    let refused = session.lock().you_move("3", None).unwrap_err();
    assert!(refused.contains("not your turn"), "{refused}");
    let state = agon_mancala::live::describe_for_you(&session.lock());
    assert!(state.contains("You play for the person") && state.contains("It is your opponent's move"), "{state}");
}

#[test]
fn take_back_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    {
        let mut s = session.lock();
        s.new_game(Opponent::Model, Side::First, 4);
        assert!(s.board_sow(0), "the person sows");
    }
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert_eq!(session.lock().take_back(), 0, "nothing is taken back while Helper plays for the person");
    session.you_leave();
    assert!(session.lock().take_back() > 0, "the person's move comes back once the seat is theirs");
}
