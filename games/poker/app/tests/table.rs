//! A table of three to six: each model seat reads the table from its own seat (its own two
//! cards, never another's before a showdown), acts only on its turn, hears of side pots, and a
//! seat out of chips is skipped.

use std::time::Duration;

use agon_poker::live::PokerGame;
use agon_poker::session::Session;
use game_mcp::hub::LiveGame;
use poker_core::{Ring, Settings};

/// The words cut at anything not a letter or digit.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

/// A table of `players` with the person on the button of the first hand and a model in every
/// other seat.
fn table(players: usize, seed: u64) -> (Session, PokerGame) {
    let session = Session::new();
    session.lock().new_match(0, players, Settings::default(), seed);
    let game = PokerGame::new(session.clone());
    for k in 0..players - 1 {
        game.seen_at(k, Some((&format!("model-{k}"), "1.0")));
    }
    (session, game)
}

/// Each seat's two cards as written, by table seat.
fn holes(session: &Session) -> Vec<Vec<String>> {
    let state = session.lock();
    state.game.hand().holes.iter().map(|h| h.iter().map(ToString::to_string).collect()).collect()
}

#[test]
fn each_seat_reads_only_its_own_two_cards() {
    for players in [3, 6] {
        let (session, game) = table(players, 11);
        let cards = holes(&session);
        let check = |when: &str| {
            for k in 0..players - 1 {
                let seat = session.lock().seat_of_model(k);
                let text = game.state_at(k);
                for (other, two) in cards.iter().enumerate() {
                    for card in two {
                        let seen = words(&text).contains(&card.as_str());
                        if other == seat {
                            assert!(seen, "{players} players, {when}: model seat {k} misses its own {card}: {text}");
                        } else {
                            assert!(!seen, "{players} players, {when}: model seat {k} reads seat {other}'s {card}: {text}");
                        }
                    }
                }
                let (caption, png) = game.picture_at(k, 448);
                assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
                for (other, two) in cards.iter().enumerate() {
                    if other != seat {
                        assert!(two.iter().all(|c| !words(&caption).contains(&c.as_str())), "{caption}");
                    }
                }
            }
            // The model playing for the person reads the person's cards only.
            game.your_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
            let for_you = game.your_state();
            for (other, two) in cards.iter().enumerate() {
                for card in two {
                    assert_eq!(words(&for_you).contains(&card.as_str()), other == 0, "{when}: {card}: {for_you}");
                }
            }
            game.your_leave();
        };
        check("before anyone acts");
        // Everyone calls round the table: the flop comes, and still nobody reads another's cards.
        while session.lock().game.hand().board.is_empty() {
            let to_act = session.lock().to_act().unwrap();
            let text = if session.lock().game.legal().call.is_some() { "call" } else { "check" };
            let model = session.lock().model_of_seat(to_act);
            match model {
                Some(k) => {
                    game.play_at(k, text, None).unwrap();
                }
                None => {
                    let action = session.lock().game.read(text).unwrap();
                    assert!(session.lock().person_acts(action));
                }
            }
        }
        check("on the flop");
        let first = game.state_at(0);
        assert!(first.contains(&format!("a table of {players}")), "{first}");
        assert!(first.contains("Since your last action") || first.contains("It is your move"), "{first}");
    }
}

#[test]
fn a_model_out_of_turn_is_refused_and_nothing_changes() {
    let (session, game) = table(3, 4);
    // The person has the button; before the flop the seat after the big blind acts: the person.
    assert_eq!(session.lock().to_act(), Some(0));
    for k in 0..2 {
        let why = game.play_at(k, "call", None).unwrap_err();
        assert!(why.contains("not your turn"), "{why}");
        assert!(game.state_at(k).contains("call game_wait"));
    }
    assert!(session.lock().person_acts(poker_core::Action::Call));
    // The small blind, model seat 0, is next: the big blind may not act before it.
    assert!(game.play_at(1, "check", None).unwrap_err().contains("not your turn"));
    let played = game.play_at(0, "call", Some("Cheap.")).unwrap();
    assert!(played.starts_with("call ") && !played.ends_with('.'), "{played}");
    assert!(game.wait_at(1, Duration::from_millis(10)), "the big blind's turn now");
    assert!(!game.wait_at(0, Duration::from_millis(10)), "not the small blind's");
    let record = session.lock().record();
    assert_eq!(record["seats"], serde_json::json!(["person", "model 1", "model 2"]));
    assert_eq!(record["moves"][1]["by"], "model 1");
    assert_eq!(record["moves"][1]["reason"], "Cheap.");
    assert_eq!(record["players"]["model 1"]["name"], "Model 0");
}

#[test]
fn a_side_pot_is_reported_with_its_winners() {
    let session = Session::new();
    // The person 300, model seat 0 only 100, model seat 1 300: everyone all-in.
    session.lock().new_table(0, Ring::with_stacks(Settings { stack: 300, small: 10, double_every: 0 }, vec![300, 100, 300], 7));
    let game = PokerGame::new(session.clone());
    game.seen_at(0, Some(("short", "1")));
    game.seen_at(1, Some(("deep", "1")));
    assert!(session.lock().person_acts(poker_core::Action::To(300)));
    game.play_at(0, "all-in", None).unwrap();
    // While the hand is on, the state says what the short stack can win.
    let text = game.state_at(1);
    assert!(text.contains("side pot"), "{text}");
    game.play_at(1, "call", None).unwrap();
    let record = session.lock().record();
    let pots = record["hands"][0]["result"]["pots"].as_array().unwrap().clone();
    assert_eq!(pots.len(), 2, "{pots:?}");
    assert_eq!(pots[0]["amount"], 300);
    assert_eq!(pots[1]["amount"], 400);
    assert!(pots[1]["winners"].as_array().unwrap().iter().all(|w| w != "model 1"), "the short stack cannot win the side pot: {pots:?}");
    let shown = record["hands"][0]["result"]["shown"].as_object().unwrap();
    assert_eq!(shown.len(), 3, "everyone still in shows at the showdown");
    // The next state, the hand's end: who won which pot.
    let after = game.state_at(1);
    assert!(after.contains("side pot of 400"), "{after}");
}

#[test]
fn a_seat_out_of_chips_is_skipped_and_its_tag_says_out() {
    // Find a deal where the short stack loses its chips in the first hand.
    for seed in 0..200 {
        let session = Session::new();
        session.lock().new_table(0, Ring::with_stacks(Settings { stack: 1000, small: 10, double_every: 0 }, vec![1000, 30, 1000], seed));
        let game = PokerGame::new(session.clone());
        game.seen_at(0, Some(("short", "1")));
        game.seen_at(1, Some(("deep", "1")));
        assert!(session.lock().person_acts(poker_core::Action::To(1000)));
        game.play_at(0, "call", None).unwrap();
        game.play_at(1, "fold", None).unwrap();
        if !session.lock().game.out.contains(&1) {
            continue;
        }
        assert!(!session.lock().finished(), "two play on");
        assert!(!session.lock().game.hand().dealt[1], "the seat out of chips is not dealt in");
        let text = game.state_at(0);
        assert!(text.contains("out of chips"), "{text}");
        assert!(game.play_at(0, "call", None).is_err());
        // Play the hand to its end: seat 1 is never to act.
        for _ in 0..40 {
            let Some(seat) = session.lock().to_act() else { break };
            assert_ne!(seat, 1);
            let model = session.lock().model_of_seat(seat);
            match model {
                Some(k) => {
                    game.play_at(k, "check", None).or_else(|_| game.play_at(k, "call", None)).unwrap();
                }
                None => {
                    let mut state = session.lock();
                    let action = if state.game.legal().check { poker_core::Action::Check } else { poker_core::Action::Call };
                    assert!(state.person_acts(action));
                }
            }
            if session.lock().game.hand().number > 3 {
                break;
            }
        }
        assert!(!game.wait_at(0, Duration::from_millis(10)), "a seat that left waits for the match's end");
        assert_eq!(session.lock().record()["out"], serde_json::json!(["model 1"]));
        return;
    }
    panic!("no deal in 200 left the short stack out");
}

#[test]
fn a_model_joins_a_free_seat_and_a_full_table_or_a_finished_match_starts_anew() {
    let (session, game) = table(3, 2);
    game.forget();
    assert_eq!(game.model_seats(), 2);
    let options = serde_json::json!({"name": "Gemini"});
    assert_eq!(game.join(None, &options), Some(0));
    assert_eq!(game.join(Some(0), &options), Some(0), "a model already seated keeps its seat");
    assert_eq!(game.join(None, &serde_json::json!({})), Some(1));
    assert_eq!(game.join(None, &serde_json::json!({})), None, "the table is full");
    assert_eq!(session.lock().model_name_at(0), "Gemini");
    session.lock().stop();
    assert_eq!(game.join(Some(1), &options), None, "a stopped match starts anew");
}

#[test]
fn two_players_read_as_today() {
    let (session, game) = table(2, 5);
    let text = game.state();
    assert!(text.contains("Heads-up no-limit hold'em, you against the person"), "{text}");
    assert!(text.contains("Stacks: you 980, the person 990."), "{text}");
    assert_eq!(game.model_seats(), 1);
    assert_eq!(session.lock().model_side(), 1);
}
