//! The seat for the person: a model plays white's turns for the person; the board waits
//! meanwhile.

use std::time::Duration;

use agon_backgammon::live::BackgammonGame;
use agon_backgammon::session::{Opponent, Session};
use backgammon_core::{Game, Place, Side};
use game_mcp::hub::LiveGame;

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Side::White, Game::with_rolls(Side::White, &[(3, 1), (6, 5)]));
    let game = BackgammonGame::new(session.clone());
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert!(!session.lock().board_may_move(), "the board waits while Helper plays");
    assert!(!session.lock().board_step(Place::Point(8), Place::Point(5)), "a hand at the board moves nothing");
    let state = game.your_state();
    assert!(
        state.starts_with("You play for the person")
            && state.contains("You play white")
            && state.contains("white (you) to move, with a roll of 3 and 1")
            && state.contains("Points are numbered as you count them")
            && state.contains("You may play now"),
        "{state}"
    );
    assert!(state.contains("Your opponent plays black"), "{state}");
    assert!(!state.contains("The person") && !state.contains("the person's"), "the other side is your opponent: {state}");
    assert!(game.your_wait(Duration::from_millis(10)), "it is the person's roll to play");
    let (words, png) = game.your_picture(256);
    assert!(!png.is_empty() && words.contains("drawn from white's side, with your point numbers"), "{words}");
    // One step, then the rest of the turn.
    assert_eq!(game.your_play("8/5", Some("Making the five point.")).unwrap(), "8/5");
    assert!(game.your_state().contains("Played so far this turn: 8/5"));
    assert!(game.your_wait(Duration::from_millis(10)), "the turn is still the person's");
    assert_eq!(game.your_play("6/5", None).unwrap(), "6/5");
    let against = game.state();
    assert!(against.contains("Last turn: white (the person) rolled 3 and 1"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "Making the five point.");
    assert_eq!(record["players"]["white"]["played_for_by"], "Helper");
    assert!(game.your_play("13/7", None).unwrap_err().contains("not your turn"));
    assert!(!game.your_wait(Duration::from_millis(10)), "the opponent is to move");
    game.play("24/18 13/8", None).unwrap();
    let state = game.your_state();
    assert!(state.contains("Last turn: black (your opponent) rolled 6 and 5"), "{state}");
    game.your_leave();
    assert!(session.lock().you.is_none());
    assert!(session.lock().board_may_move(), "the board is the person's again");
}
