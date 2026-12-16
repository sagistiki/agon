//! The seat for the person: a model acts for the person at the table; the action bar waits
//! meanwhile. It sees the person's two cards, never the model's before a showdown.

use agon_poker::live::PokerGame;
use agon_poker::session::Session;
use game_mcp::hub::LiveGame;
use poker_core::{Action, Settings};

/// A match with the person on the button of the first hand (so first to act), the deal fixed.
fn fixed_match() -> (Session, PokerGame) {
    let session = Session::new();
    session.lock().new_match(0, 2, Settings::default(), 5);
    let game = PokerGame::new(session.clone());
    (session, game)
}

/// Both seats' two cards as written: the person's, then the model's.
fn holes(session: &Session) -> (Vec<String>, Vec<String>) {
    let state = session.lock();
    let hand = state.game.hand();
    let of = |seat: usize| hand.holes[seat].iter().map(ToString::to_string).collect::<Vec<_>>();
    (of(state.person), of(state.model_side()))
}

/// The words cut at anything not a letter or digit.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let (session, game) = fixed_match();
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    assert!(!session.lock().person_acts(Action::Call), "the table waits while Helper acts");
    let state = game.your_state();
    assert!(state.starts_with("You play for the person") && state.contains("It is your move") && state.contains("You have the dealer button"), "{state}");
    assert!(!state.contains("the person's move"), "{state}");
    let played = game.your_play("call", Some("Cheap to see a flop.")).unwrap();
    assert!(played.starts_with("call ") && !played.ends_with('.'), "{played}");
    let against = game.state();
    assert!(against.contains("The person's last action, before the flop: called"), "{against}");
    let record = session.lock().record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][0]["reason"], "Cheap to see a flop.");
    assert_eq!(record["players"]["person"]["played_for_by"], "Helper");
    assert!(game.your_play("check", None).unwrap_err().contains("not your turn"));
    game.your_leave();
    assert!(session.lock().you.is_none());
    // Poker has no take back; a model whose seat the person took back moves no more.
    game.play("check", None).unwrap();
    game.play("check", None).unwrap();
    let refused = game.your_play("check", None).unwrap_err();
    assert!(refused.contains("took their seat back"), "{refused}");
    assert!(session.lock().person_acts(Action::Check), "the person plays their own seat again");
}

#[test]
fn the_seat_for_you_sees_only_the_persons_hidden_things() {
    let (session, game) = fixed_match();
    game.your_seen(Some(("gemini-cli", "1.0")), None);
    let (mine, theirs) = holes(&session);
    let check = |when: &str| {
        let for_you = game.your_state();
        for card in &theirs {
            assert!(!words(&for_you).contains(&card.as_str()), "{when}: the model's {card}: {for_you}");
        }
        for card in &mine {
            assert!(words(&for_you).contains(&card.as_str()), "{when}: the person's own {card}: {for_you}");
        }
        let (caption, _) = game.your_picture(448);
        for card in &theirs {
            assert!(!words(&caption).contains(&card.as_str()), "{when}: {caption}");
        }
        let against = game.state();
        for card in &mine {
            assert!(!words(&against).contains(&card.as_str()), "{when}: the person's {card}: {against}");
        }
        for card in &theirs {
            assert!(words(&against).contains(&card.as_str()), "{when}: the model's own {card}: {against}");
        }
    };
    check("before the flop");
    game.your_play("call", None).unwrap();
    game.play("check", None).unwrap();
    assert_eq!(session.lock().game.hand().board.len(), 3, "the flop is out");
    check("on the flop");
}
