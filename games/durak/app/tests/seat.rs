//! The seat for the person: a model plays the person's cards; the table waits meanwhile. It
//! sees the person's hand, never the model's.

use agon_durak::live::DurakGame;
use agon_durak::session::{PERSON, Session};
use durak_core::{Move, Variant};
use game_mcp::hub::LiveGame;

/// The first fixed deal whose first move of the person's (after the model's, if it leads) lays
/// or beats a card, played on to that move.
fn to_the_persons_move(variant: Variant) -> (Session, DurakGame) {
    for seed in 1..100 {
        let session = Session::new();
        session.lock().new_game(2, variant, seed);
        let game = DurakGame::new(session.clone());
        while session.lock().to_move() == Some(1) {
            let mv = plain_move(&session);
            game.play(&mv.to_string(), None).unwrap();
        }
        if session.lock().to_move() == Some(PERSON) && matches!(plain_move(&session), Move::Attack(_) | Move::Beat { .. }) {
            return (session, game);
        }
    }
    panic!("no deal of the first hundred lets the person lay or beat");
}

/// A move that lays or beats a card when one may, so the other side moves next.
fn plain_move(session: &Session) -> Move {
    let legal = session.lock().game.legal();
    legal
        .iter()
        .find(|m| matches!(m, Move::Beat { .. }))
        .or_else(|| legal.iter().find(|m| matches!(m, Move::Attack(_))))
        .copied()
        .unwrap_or(legal[0])
}

/// The words cut at anything not a letter or digit.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

#[test]
fn the_seat_for_you_plays_the_persons_side() {
    let (session, game) = to_the_persons_move(Variant::Transfer);
    assert!(game.has_your_seat());
    game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let mv = plain_move(&session);
    assert!(!session.lock().person_plays(mv), "the table waits while Helper plays");
    let state = game.your_state();
    assert!(state.starts_with("You play for the person") && state.contains("It is your move"), "{state}");
    assert!(!state.contains("the person's move"), "{state}");
    let played = game.your_play(&mv.to_string(), Some("Low card first.")).unwrap();
    assert!(!played.ends_with('.'), "{played}");
    let (card, seen) = match mv {
        Move::Attack(c) => (c.to_string(), format!("The person laid {c}.")),
        Move::Beat { attack, with } => (with.to_string(), format!("The person beat {attack} with {with}.")),
        other => panic!("a plain move lays or beats: {other}"),
    };
    assert!(played.contains(&card), "{played}");
    let against = game.state();
    assert!(against.contains("Since your last move:") && against.contains(&seen), "{against}");
    let record = session.lock().record();
    let moves = record["moves"].as_array().unwrap();
    let last = moves.last().unwrap();
    assert_eq!(last["by"], "model for you");
    assert_eq!(last["reason"], "Low card first.");
    assert_eq!(record["players"]["person"]["played_for_by"], "Helper");
    assert_eq!(session.lock().to_move(), Some(1));
    assert!(game.your_play("take", None).unwrap_err().contains("not your turn"));
    game.your_leave();
    assert!(session.lock().you.is_none());
    // Once the person took their seat back, nothing more is played for them.
    while session.lock().to_move() == Some(1) {
        let mv = plain_move(&session);
        game.play(&mv.to_string(), None).unwrap();
    }
    if session.lock().to_move() == Some(PERSON) {
        let mv = plain_move(&session);
        let refused = game.your_play(&mv.to_string(), None).unwrap_err();
        assert!(refused.contains("took their seat back"), "{refused}");
        assert!(session.lock().person_plays(mv), "the board is the person's again");
    }
}

#[test]
fn the_seat_for_you_sees_only_the_persons_hidden_things() {
    let (session, game) = to_the_persons_move(Variant::ThrowIn);
    game.your_seen(Some(("gemini-cli", "1.0")), None);
    let hand = |seat: usize| session.lock().game.hands[seat].iter().map(ToString::to_string).collect::<Vec<_>>();
    let check = |when: &str| {
        let (mine, theirs) = (hand(PERSON), hand(1));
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
    check("at the person's first move");
    let mv = plain_move(&session);
    assert!(!matches!(mv, Move::Take), "nothing is picked up here");
    game.your_play(&mv.to_string(), None).unwrap();
    check("after it");

    // The pictures draw only their own side's hand face up: other cards across leave them alike.
    let picture = |for_you: bool| if for_you { game.your_picture(448).1 } else { game.picture(448).1 };
    let (for_you, against) = (picture(true), picture(false));
    let swap = |seat: usize| {
        let mut state = session.lock();
        let n = state.game.hands[seat].len();
        let fresh: Vec<_> = state.game.talon.iter().take(n).copied().collect();
        assert_eq!(fresh.len(), n, "the talon has cards enough");
        state.game.hands[seat] = fresh;
    };
    swap(1);
    assert_eq!(picture(true), for_you, "the model's hand is not drawn for you");
    assert_ne!(picture(false), against, "the model's hand is drawn for the model");
    let against = picture(false);
    swap(PERSON);
    assert_eq!(picture(false), against, "the person's hand is not drawn for the model");
}
