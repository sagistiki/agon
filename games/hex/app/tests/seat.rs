//! The seat for the person: a model plays red for the person; the board and its Swap wait.

use agon_hex::live::HexGame;
use agon_hex::session::{Opponent, Session};
use agon_hex::ui::swap_offered;
use game_mcp::hub::LiveGame;
use hex_core::Colour;
use hex_core::Move;

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Colour::Red, 9, true);
    let game = HexGame::new(session.clone());
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert!(!session.lock().board_may_play(), "the board waits while Helper plays");
    let state = game.your_state();
    assert!(state.starts_with("You play for the person") && state.contains("You are red (R): join the top row") && state.contains("It is your move"), "{state}");
    assert!(!state.contains("The person") && !state.contains("the person's"), "the other side is your opponent: {state}");
    let played = game.your_play("e5", Some("The centre.")).unwrap();
    assert!(played.starts_with("e5; your opponent moves next"), "{played}");
    let against = game.state();
    assert!(against.contains("The person's last move: e5"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "The centre.");
    assert!(game.your_play("a1", None).unwrap_err().contains("not your turn"));
    game.your_leave();
    assert!(session.lock().you.is_none());
}

#[test]
fn the_swap_button_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Colour::Blue, 9, true);
    let game = HexGame::new(session.clone());
    game.play("c2", None).unwrap();
    assert!(swap_offered(&session.lock()));
    game.your_seen(None, Some("Helper"));
    assert!(!swap_offered(&session.lock()), "the Swap button waits too");
    let played = game.your_play("swap", Some("Take the tile.")).unwrap();
    assert!(played.contains("your opponent's first tile c2 is now yours as b3"), "{played}");
}

#[test]
fn take_back_waits_while_a_model_plays_for_you() {
    let session = Session::new();
    {
        let mut s = session.lock();
        s.new_game(Opponent::Model, Colour::Red, 9, false);
        assert!(s.board_play(Move::parse("e5", 9).unwrap()), "the person plays");
    }
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert_eq!(session.lock().take_back(), 0, "nothing is taken back while Helper plays for the person");
    session.you_leave();
    assert!(session.lock().take_back() > 0, "the person's move comes back once the seat is theirs");
}
