//! Durak at a table of three or four, through the live game the hub serves: each model seat sees
//! its own hand only, moves out of turn are refused, a model opening the game sits at a free
//! seat of the person's table, and the record names every seat and marks each pass.

use agon_durak::live::DurakGame;
use agon_durak::session::{PERSON, Session};
use durak_core::{Move, Variant};
use game_mcp::hub::LiveGame;
use serde_json::json;

/// The words cut at anything not a letter or digit.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

/// The state without its line of what happened since the last move: what was laid and picked up
/// there was seen by everyone at the table.
fn private(state: &str) -> String {
    state.lines().filter(|l| !l.starts_with("Since your last move")).collect::<Vec<_>>().join("\n")
}

/// A table of `players` dealt from `seed`, with a model at every model seat.
fn table(players: usize, variant: Variant, seed: u64) -> (Session, DurakGame) {
    let session = Session::new();
    session.lock().new_game(players, variant, seed);
    let game = DurakGame::new(session.clone());
    for k in 0..players - 1 {
        game.seen_at(k, Some(("test-client", "1")));
    }
    (session, game)
}

/// A move that passes when it may, else beats, else lays, else the first allowed.
fn plain_move(session: &Session) -> Move {
    let legal = session.lock().game.legal();
    legal
        .iter()
        .find(|m| matches!(m, Move::Transfer(_)))
        .or_else(|| legal.iter().find(|m| matches!(m, Move::Beat { .. })))
        .or_else(|| legal.iter().find(|m| matches!(m, Move::Attack(_))))
        .copied()
        .unwrap_or(legal[0])
}

/// Plays `steps` moves (or to the end), the person's from the table and each model's through
/// its own seat, checking at every model's turn what each seat is shown.
fn play_on(session: &Session, game: &DurakGame, steps: usize) {
    let players = session.lock().players();
    for _ in 0..steps {
        let Some(seat) = session.lock().to_move() else { break };
        let mv = plain_move(session);
        if seat == PERSON {
            assert!(session.lock().person_plays(mv));
            continue;
        }
        for k in 0..players - 1 {
            let state = private(&game.state_at(k));
            let (hands, trump) = {
                let state = session.lock();
                (state.game.hands.clone(), state.game.trump)
            };
            for (s, hand) in hands.iter().enumerate() {
                // The turned trump was seen by everyone, whoever drew it.
                for card in hand.iter().filter(|c| **c != trump) {
                    let shown = words(&state).contains(&card.to_string().as_str());
                    if s == k + 1 {
                        assert!(shown, "seat {s} sees its own {card}: {state}");
                    } else {
                        assert!(!shown, "seat {} must not see seat {s}'s {card}: {state}", k + 1);
                    }
                }
            }
        }
        // Every other model seat is refused; the one to move plays.
        for k in (0..players - 1).filter(|k| k + 1 != seat) {
            let refused = game.play_at(k, &mv.to_string(), None).unwrap_err();
            assert!(refused.contains("not your turn"), "{refused}");
        }
        let played = game.play_at(seat - 1, &mv.to_string(), Some("Plain play.")).unwrap();
        assert!(!played.ends_with('.'), "the hub adds the period: {played}");
    }
}

#[test]
fn three_players_each_see_their_own_hand_and_wait_their_turn() {
    let (session, game) = table(3, Variant::ThrowIn, 11);
    assert_eq!(game.model_seats(), 2);
    let state = game.state_at(1);
    assert!(state.contains("Durak for three") && state.contains("Your hand (6)"), "{state}");
    assert!(state.contains("the person (6 cards)"), "the others are counts: {state}");
    play_on(&session, &game, 400);
    assert!(session.lock().finished(), "the game ends");
}

#[test]
fn four_players_each_see_their_own_hand_and_wait_their_turn() {
    let (session, game) = table(4, Variant::Transfer, 5);
    assert_eq!(game.model_seats(), 3);
    let state = game.state_at(2);
    assert!(state.contains("Durak for four") && state.contains("Passing durak"), "{state}");
    play_on(&session, &game, 600);
    assert!(session.lock().finished(), "the game ends");
    let state = game.state_at(0);
    assert!(state.contains("The game is over"), "{state}");
}

#[test]
fn the_person_cannot_move_for_a_model_seat() {
    let (session, _game) = table(3, Variant::ThrowIn, 2);
    // Play to a model's turn, then the person's click is refused.
    loop {
        let seat = session.lock().to_move().unwrap();
        if seat != PERSON {
            break;
        }
        let mv = plain_move(&session);
        assert!(session.lock().person_plays(mv));
    }
    let mv = plain_move(&session);
    assert!(!session.lock().person_plays(mv), "not the person's turn");
}

#[test]
fn the_record_names_every_seat_and_marks_each_pass() {
    // A deal where someone passes the attack at a table of four.
    let (session, game) = (1..200u64)
        .find_map(|seed| {
            let (session, game) = table(4, Variant::Transfer, seed);
            for _ in 0..80 {
                let Some(seat) = session.lock().to_move() else { break };
                let mv = plain_move(&session);
                if seat == PERSON {
                    session.lock().person_plays(mv);
                } else {
                    game.play_at(seat - 1, &mv.to_string(), Some("Plain play.")).unwrap();
                }
                if matches!(mv, Move::Transfer(_)) {
                    return Some((session, game));
                }
            }
            None
        })
        .expect("a pass in one of the deals");
    game.act_at(0, "resign").unwrap();
    let record = game.record();
    let players = record["players"].as_object().unwrap();
    assert_eq!(players.len(), 4, "{record}");
    for key in ["person", "left", "across", "right"] {
        assert!(players[key]["name"].is_string(), "{key}: {record}");
    }
    assert_eq!(players["across"]["seat"], 2);
    assert_eq!(record["dealt"]["right"].as_str().unwrap().split(' ').count(), 6);
    let moves = record["moves"].as_array().unwrap();
    let pass = moves.iter().find(|m| m["move"].as_str().unwrap().starts_with("transfer")).expect("the pass is recorded");
    let (by, to) = (pass["side"].as_str().unwrap(), pass["passed_to"].as_str().unwrap());
    assert!(players.contains_key(by) && players.contains_key(to) && by != to, "{pass}");
    assert!(moves.iter().all(|m| players.contains_key(m["side"].as_str().unwrap())), "every move names its seat");
    assert_eq!(record["fool"], "left", "the one who resigned is the fool");
    assert_eq!(session.lock().status_word(), "finished");
}

#[test]
fn a_model_opening_the_game_sits_at_the_persons_table() {
    let session = Session::new();
    let game = DurakGame::new(session.clone());
    // The person deals for three at New game; no model sits there yet.
    session.lock().new_game(3, Variant::Transfer, 9);
    let dealt = session.lock().game.hands.clone();
    assert!(session.lock().models.iter().all(|m| m.client.is_none()));
    // The first model to open it sits on the person's left: nothing is dealt again.
    let words = game.start(&json!({"name": "Gemini"})).unwrap();
    assert!(words.contains("You sit down"), "{words}");
    game.seen(Some(("gemini-cli", "1.0")));
    assert_eq!(session.lock().game.hands, dealt, "the person's table goes on");
    assert_eq!(session.lock().model_name_at(0), "Gemini");
    // The next sits at the next free seat; with every seat taken, a third sits nowhere.
    assert_eq!(game.join(None, &json!({"name": "Llama"})), Some(1));
    assert_eq!(session.lock().model_name_at(1), "Llama");
    assert_eq!(game.join(None, &json!({})), None);
    let full = game.start(&json!({})).unwrap_err();
    assert!(full.contains("taken"), "{full}");
    assert_eq!(session.lock().game.hands, dealt, "a full table is not dealt again");
    // A model opening the game again keeps its own seat.
    assert_eq!(game.join(Some(1), &json!({})), Some(1));
}

#[test]
fn a_seat_left_empty_shows_connect_and_takes_the_next_model() {
    let (session, game) = table(3, Variant::ThrowIn, 4);
    assert!(session.lock().models.iter().all(|m| m.client.is_some()));
    play_on(&session, &game, 6);
    let moves = session.lock().game.moves.len();
    // The person lets the models go: every model seat empties, the game stays.
    game.forget();
    assert!(session.lock().models.iter().all(|m| m.client.is_none()), "each tag offers Connect");
    // A model opens durak: it sits at the first seat, the game goes on.
    let words = game.start(&json!({})).unwrap();
    assert!(words.contains("You sit down"), "{words}");
    assert_eq!(session.lock().game.moves.len(), moves);
    assert_eq!(game.join(None, &json!({})), Some(1));
}

#[test]
fn two_players_open_as_before() {
    let session = Session::new();
    let game = DurakGame::new(session.clone());
    assert_eq!(game.model_seats(), 1);
    let words = game.start(&json!({"setup": "transfer"})).unwrap();
    assert!(words.contains("transfer durak"), "{words}");
    assert_eq!(session.lock().players(), 2);
    let state = game.state();
    assert!(state.contains("Durak for two, you against the person") && state.contains("Your hand (6)"), "{state}");
    // A model asking for three gets a table of three; a bad count is refused.
    assert!(game.start(&json!({"players": 3})).unwrap().contains("three"));
    assert_eq!(session.lock().players(), 3);
    assert!(game.start(&json!({"players": 5})).unwrap_err().contains("2, 3 or 4"));
    // A client that sends only the known options names the players in `setup`.
    game.forget();
    session.lock().stop();
    assert!(game.start(&json!({"setup": "passing 4"})).unwrap().contains("for four"));
    let (players, variant) = {
        let state = session.lock();
        (state.players(), state.game.variant)
    };
    assert_eq!((players, variant), (4, Variant::Transfer));
    assert!(game.start(&json!({"setup": "passing 5"})).unwrap_err().contains("2 to 4"));
}

#[test]
fn a_seat_taken_away_by_a_smaller_deal_reads_that_it_has_none() {
    let session = Session::new();
    let game = DurakGame::new(session.clone());
    session.lock().new_game(3, Variant::ThrowIn, 8);
    let gemini = Some("gemini-session".to_owned());
    let llama = Some("llama-session".to_owned());
    game_mcp::client::with(gemini.clone(), || assert!(game.start(&json!({"name": "Gemini"})).unwrap().contains("You sit down")));
    assert_eq!(game_mcp::client::with(llama.clone(), || game.join(None, &json!({"name": "Llama"}))), Some(1));
    // The person deals for two: Llama's seat is gone; Gemini keeps the first.
    session.lock().new_game(2, Variant::ThrowIn, 9);
    let state = game_mcp::client::with(llama.clone(), || game.state());
    assert!(state.contains("no seat for you"), "{state}");
    let hand = session.lock().game.hands[1].clone();
    assert!(hand.iter().all(|c| !words(&state).contains(&c.to_string().as_str())), "{state}");
    let refused = game_mcp::client::with(llama.clone(), || game.play("take", None)).unwrap_err();
    assert!(refused.contains("no seat for you"), "{refused}");
    let own = game_mcp::client::with(gemini, || game.state());
    assert!(own.contains("Your hand (6)"), "{own}");
    // Opening it again at a table with room sits it down.
    session.lock().new_game(3, Variant::ThrowIn, 10);
    assert_eq!(game_mcp::client::with(llama.clone(), || game.join(None, &json!({}))), Some(1));
    assert!(game_mcp::client::with(llama, || game.state()).contains("Your hand"));
}
