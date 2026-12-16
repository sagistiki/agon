//! Whole games through Agon's general tools over HTTP, the person's side moved as the board
//! moves it: an illegal move, a capture, castling, en passant, a promotion, a mate, the
//! record of it all, and what the tools say when no game is open.

use std::sync::Arc;
use std::time::Duration;

use chess_core::{Color, Outcome, parse_move};
use game_mcp::http;
use game_mcp::records::Store;
use game_mcp::hub::{Hub, HubHost};
use mcp_chess::session::{Event, Opponent, Session};
use serde_json::{Value, json};

struct Client {
    addr: String,
    next_id: u64,
    /// "/mcp" for the seat against the person, "/mcp/you" for the seat for them.
    path: &'static str,
}

impl Client {
    fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let body = json!({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params});
        let (status, text) = http::post_json(&self.addr, self.path, &body.to_string()).unwrap();
        assert_eq!(status, 200, "{text}");
        serde_json::from_str(&text).unwrap()
    }

    /// Calls a tool; returns its text and whether it was an error.
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let reply = self.rpc("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &reply["result"];
        assert!(result.is_object(), "{reply}");
        (
            result["content"][0]["text"].as_str().unwrap().to_owned(),
            result["isError"].as_bool().unwrap(),
        )
    }

    fn ok(&mut self, tool: &str, arguments: Value) -> String {
        let (text, is_error) = self.call(tool, arguments);
        assert!(!is_error, "{tool}: {text}");
        text
    }
}

fn start() -> (Session, Client, std::path::PathBuf) {
    let session = Session::new();
    let dir = std::env::temp_dir().join(format!(
        "mcp-chess-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let hub: Hub = agon::hub(
        &agon::Sessions {
            chess: session.clone(),
            ..Default::default()
        },
        false,
    );
    session.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let client = Client {
        addr: server.addr.to_string(),
        next_id: 0,
        path: "/mcp",
    };
    (session, client, dir)
}

/// The person moves on the board.
fn board(session: &Session, text: &str) {
    let mut state = session.lock();
    let mv = parse_move(state.game.position(), text).unwrap();
    state.board_move(mv.from, mv.to, mv.promotion).unwrap();
}

#[test]
fn a_whole_game() {
    let (session, mut client, dir) = start();

    // The handshake a client makes.
    let hello = client.rpc(
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "claude-code", "version": "2.1"}}),
    );
    assert_eq!(hello["result"]["serverInfo"]["name"], "agon");
    assert!(hello["result"]["instructions"].as_str().unwrap().contains("game_move"));
    let tools = client.rpc("tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "game_list", "game_open", "game_state", "game_picture", "game_move", "game_wait",
            "game_action", "game_record", "game_records", "game_analysis", "game_help"
        ]
    );
    // Connected but not yet sitting at a game: no game counts it present.
    assert!(!session.lock().model_present());

    // The model takes White: it moves first. Opening the game sits it down there.
    let text = client.ok("game_open", json!({"game": "chess", "play_as": "white", "model": "Test Model 1"}));
    assert!(session.lock().model_present());
    assert!(text.contains("You play white"), "{text}");
    assert!(text.contains("Your legal moves (20)"), "{text}");
    assert_eq!(session.lock().person, Color::Black);

    // A picture of the board comes as text and an image.
    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 320}}));
    let content = reply["result"]["content"].as_array().unwrap();
    assert!(content[0]["text"].as_str().unwrap().contains("White is at the bottom"));
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");
    assert!(content[1]["data"].as_str().unwrap().starts_with("iVBOR"));


    // An illegal move is refused and nothing changes.
    let (text, is_error) = client.call("game_move", json!({"move": "e5"}));
    assert!(is_error && text.contains("not a legal move") && text.contains("Legal moves:"), "{text}");
    let (text, is_error) = client.call("game_move", json!({"move": "banana"}));
    assert!(is_error && text.contains("not a move I can read"), "{text}");
    assert!(session.lock().game.history().is_empty());

    let text = client.ok("game_move", json!({"move": "e4", "reason": "Take the centre."}));
    assert!(text.starts_with("Played e4."), "{text}");
    assert!(text.contains("call game_wait"), "{text}");
    // Not the model's turn now.
    let (text, is_error) = client.call("game_move", json!({"move": "d4"}));
    assert!(is_error && text.contains("not your turn"), "{text}");

    // Waiting times out while the person thinks, and returns when they move.
    let text = client.ok("game_wait", json!({"timeout_seconds": 1}));
    assert!(text.contains("still thinking"), "{text}");
    let mover = session.clone();
    let waiter = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        board(&mover, "d5");
    });
    let text = client.ok("game_wait", json!({"timeout_seconds": 20}));
    waiter.join().unwrap();
    assert!(text.contains("Last move: d5 (d7d5) by black (the person)"), "{text}");
    assert!(text.contains("white (you) to move"), "{text}");

    // A game with everything in it: captures, a promotion with a capture (5. bxa8=Q),
    // castling short (6... O-O) and long (13. O-O-O), en passant (8... exf3), a move that
    // needs its file (10... Nbd7), and a mate.
    let line: &[(&str, &str)] = &[
        ("exd5", "c6"),
        ("dxc6", "Nf6"),
        ("cxb7", "e5"),
        ("bxa8=Q", "Bd6"),
        ("d4", "O-O"),
        ("Bd3", "e4"),
        ("f4", "exf3"),
        ("Nxf3", "Bg4"),
        ("Nc3", "Nbd7"),
        ("Be3", "Qc7"),
        ("Qd2", "Rb8"),
        ("O-O-O", "Ba3"),
        ("Nb1", "Bxb2#"),
    ];
    for (white, black) in line {
        let (text, is_error) =
            client.call("game_move", json!({"move": white, "reason": format!("Plan: {white}.")}));
        assert!(!is_error, "{white}: {text}");
        board(&session, black);
    }
    let text = client.ok("game_wait", json!({"timeout_seconds": 2}));
    assert!(text.contains("Game over: checkmate, black wins. Result 0-1."), "{text}");
    assert!(text.contains("The person won."), "{text}");
    assert!(text.contains("Last move: Bxb2# (a3b2)"), "{text}");
    {
        let state = session.lock();
        let sans: Vec<&str> = state.game.history().iter().map(|p| p.san.as_str()).collect();
        assert_eq!(sans.len(), 28);
        assert_eq!(sans[8], "bxa8=Q");
        assert_eq!(sans[11], "O-O");
        assert_eq!(sans[15], "exf3");
        assert_eq!(sans[19], "Nbd7");
        assert_eq!(sans[24], "O-O-O");
        assert_eq!(state.game.outcome(), Some(Outcome::Checkmate { winner: Color::Black }));
        // Two queens for White: the promoted one is on the board, a pawn is what was lost.
        assert_eq!(state.game.fen(), "Qr4k1/p1qn1ppp/5n2/8/3P2b1/3BBN2/PbPQ2PP/1NKR3R w - - 0 15");
        assert_eq!(state.model_name(), "Test Model 1");
    }
    // The finished game was saved by itself, with the model's reasons.
    let saved = Store::new(&dir).list();
    assert_eq!(saved.len(), 1);
    assert_eq!((saved[0].result.as_str(), saved[0].moves), ("0-1", 28));
    let record = Store::new(&dir).read(&saved[0].file).unwrap();
    assert_eq!(record["moves"][8]["promotion"], "queen");
    assert_eq!(record["moves"][8]["reason"], "Plan: bxa8=Q.");
    assert_eq!(record["moves"][24]["castle"], true);
    assert_eq!(record["moves"][15]["captured"], "pawn");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mate_record_and_analysis() {
    let (session, mut client, dir) = start();
    client.rpc("initialize", json!({"clientInfo": {"name": "lm-studio", "version": "1"}}));
    // The game learns the client's name when the model sits down at it.
    client.ok("game_open", json!({"game": "chess"}));
    assert_eq!(session.lock().model_name(), "Lm studio");

    // The model plays Black (the default) and is mated by the scholar's mate.
    let text = client.ok("game_open", json!({"game": "chess", "model": "tiny-model:1b"}));
    assert!(text.contains("You play black"), "{text}");
    assert_eq!(session.lock().model_name(), "tiny-model:1b");
    for (white, black) in [("e4", "e5"), ("Bc4", "Nc6"), ("Qh5", "Nf6")] {
        board(&session, white);
        let text = client.ok("game_wait", json!({}));
        assert!(text.contains("Your legal moves"), "{text}");
        client.ok("game_move", json!({"move": black, "reason": "Developing a piece."}));
    }
    board(&session, "Qxf7#");
    let text = client.ok("game_wait", json!({"timeout_seconds": 5}));
    assert!(text.contains("Game over: checkmate, white wins. Result 1-0."), "{text}");
    assert!(text.contains("The person won."), "{text}");
    assert_eq!(
        session.lock().game.outcome(),
        Some(Outcome::Checkmate { winner: Color::White })
    );
    // Nothing more can be played.
    let (text, is_error) = client.call("game_move", json!({"move": "Kxf7"}));
    assert!(is_error && text.contains("the game is over"), "{text}");
    let (_, is_error) = client.call("game_action", json!({"action": "resign"}));
    assert!(is_error);

    // The record: saved at the end, read back whole.
    let text = client.ok("game_records", json!({}));
    assert!(text.contains("1 saved games") && text.contains("- chess") && text.contains("1-0 (finished)  7 moves"), "{text}");
    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["format"], "mcp-games.record/1");
    assert_eq!(record["game"], "chess");
    assert_eq!(record["result"], "1-0");
    assert_eq!(record["winner"], "white");
    assert_eq!(record["players"]["black"]["kind"], "model");
    assert_eq!(record["players"]["black"]["name"], "tiny-model:1b");
    assert_eq!(record["players"]["white"]["kind"], "person");
    let moves = record["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 7);
    assert_eq!(moves[1]["move"], "e5");
    assert_eq!(moves[1]["by"], "model");
    assert_eq!(moves[1]["reason"], "Developing a piece.");
    assert_eq!(moves[0]["by"], "person");
    assert_eq!(moves[0]["reason"], Value::Null);
    assert_eq!(moves[0]["fen_after"], moves[1]["fen_before"]);
    assert_eq!(moves[6]["move"], "Qxf7#");
    assert_eq!(moves[6]["captured"], "pawn");
    assert_eq!(moves[6]["check"], true);
    assert_eq!(moves[0]["legal_moves"], 20);
    assert!(moves[0]["seconds"].is_number());
    assert!(record["pgn"].as_str().unwrap().contains("4. Qxf7# 1-0"));

    // An analysis is written into the saved file and stays there.
    let text = client.ok(
        "game_analysis",
        json!({
            "summary": "Black walked into the scholar's mate.",
            "person_level": "Knows the basic traps.",
            "model_level": "Beginner: missed a one-move threat on f7.",
            "moves": [{"ply": 6, "quality": "blunder", "comment": "Leaves f7 hanging.", "better": "g6"}],
        }),
    );
    assert!(text.contains("Analysis saved"), "{text}");
    let list = Store::new(&dir).list();
    assert_eq!(list.len(), 1);
    assert!(list[0].analysed);
    let text = client.ok("game_record", json!({"file": list[0].file}));
    let saved: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(saved["analysis"]["moves"][0]["quality"], "blunder");
    assert_eq!(saved["analysis"]["by"], "tiny-model:1b");
    let (text, is_error) = client.call("game_record", json!({"file": "../../etc/passwd"}));
    assert!(is_error, "{text}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn draws_resigning_stopping_and_taking_back() {
    let (session, mut client, dir) = start();
    client.ok("game_open", json!({"game": "chess", "play_as": "black"}));
    board(&session, "e4");
    client.ok("game_move", json!({"move": "e5"}));

    // The model offers; the person declines on the board; then the person offers and the model accepts.
    let text = client.ok("game_action", json!({"action": "offer_draw"}));
    assert!(text.contains("Draw offered"), "{text}");
    let (text, is_error) = client.call("game_action", json!({"action": "offer_draw"}));
    assert!(is_error, "{text}");
    session.lock().answer_draw(Color::White, false).unwrap();
    assert!(session.lock().events.iter().any(|e| matches!(e, Event::DrawDeclined(Color::White))));
    let (text, is_error) = client.call("game_action", json!({"action": "accept_draw"}));
    assert!(is_error && text.contains("cannot be done now"), "{text}");
    session.lock().offer_draw(Color::White).unwrap();
    assert!(client.ok("game_state", json!({})).contains("The person offers a draw"));
    let text = client.ok("game_action", json!({"action": "accept_draw"}));
    assert!(text.contains("Draw agreed") && text.contains("1/2-1/2"), "{text}");

    // A new game from the board; a move taken back takes the model's answer with it.
    session.lock().new_game(Opponent::Model, Color::White, chess_core::Game::new());
    board(&session, "d4");
    client.ok("game_move", json!({"move": "d5"}));
    board(&session, "c4");
    assert_eq!(session.lock().take_back(), 1);
    assert_eq!(session.lock().take_back(), 2);
    assert!(session.lock().game.history().is_empty());
    assert!(client.ok("game_state", json!({})).contains("Moves so far: none"));

    // Stopped in the middle: no result, nothing more to play, and the record says so.
    board(&session, "d4");
    client.ok("game_move", json!({"move": "Nf6"}));
    assert!(session.lock().stop());
    let text = client.ok("game_wait", json!({"timeout_seconds": 2}));
    assert!(text.contains("stopped in the middle"), "{text}");
    let (text, is_error) = client.call("game_move", json!({"move": "e6"}));
    assert!(is_error && text.contains("stopped"), "{text}");
    let record = session.lock().record();
    assert_eq!(record["status"], "stopped");
    assert_eq!(record["result"], "*");
    assert_eq!(record["takebacks"], 2);

    // The model resigns a fresh game.
    client.ok("game_open", json!({"game": "chess", "play_as": "first"}));
    let text = client.ok("game_action", json!({"action": "resign"}));
    assert!(text.contains("black wins") && text.contains("The person won."), "{text}");

    // Against a second person the model has no side.
    session.lock().new_game(Opponent::Person, Color::White, chess_core::Game::new());
    let (text, is_error) = client.call("game_move", json!({"move": "e4"}));
    assert!(is_error && text.contains("two people"), "{text}");
    board(&session, "e4");
    board(&session, "e5");
    assert_eq!(session.lock().game.history().len(), 2);

    // Bad arguments are protocol errors, not tool answers.
    let reply = client.rpc("tools/call", json!({"name": "game_move", "arguments": {}}));
    assert_eq!(reply["error"]["code"], -32602);
    let (text, is_error) = client.call("game_open", json!({"game": "chess", "play_as": "green"}));
    assert!(is_error && text.contains("play_as"), "{text}");
    let (text, is_error) = client.call("game_open", json!({"game": "chess", "setup": "nonsense"}));
    assert!(is_error && text.contains("bad FEN"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_general_tools_without_a_game() {
    let (session, mut client, dir) = start();
    // Nothing is open at first: the playing tools say so, the others still answer.
    let text = client.ok("game_list", json!({}));
    assert!(text.contains("Chess (\"chess\")") && text.contains("Backgammon"), "{text}");
    assert!(text.contains("Mancala") && text.contains("No game is open"), "{text}");
    for tool in ["game_state", "game_picture", "game_wait"] {
        let (text, is_error) = client.call(tool, json!({}));
        assert!(is_error && text.contains("No game is open"), "{tool}: {text}");
    }
    let (text, is_error) = client.call("game_move", json!({"move": "e4"}));
    assert!(is_error && text.contains("game_open"), "{text}");

    let (text, is_error) = client.call("game_open", json!({"game": "tiddlywinks"}));
    assert!(is_error && text.contains("no game called"), "{text}");
    assert!(session.lock().game.history().is_empty());

    // Help: the tools, the study page, a game's page, and nothing about how to win.
    let tools = client.ok("game_help", json!({}));
    assert!(tools.contains("game_wait") && tools.contains("A refused move changes nothing"), "{tools}");
    let chess = client.ok("game_help", json!({"topic": "chess"}));
    assert!(chess.contains("O-O") && chess.contains("e7e8q"), "{chess}");
    let study = client.ok("game_help", json!({"topic": "study"}));
    assert!(study.contains("person_level"), "{study}");
    for page in [&tools, &chess, &study] {
        let lower = page.to_lowercase();
        for word in ["strategy", "you should play", "good move is", "control the centre", "develop your"] {
            assert!(!lower.contains(word), "help must not coach: found '{word}'");
        }
    }
    let (text, is_error) = client.call("game_help", json!({"topic": "tiddlywinks"}));
    assert!(is_error, "{text}");

    // Opening a game puts it on the screen; the state lists what else may be done.
    let text = client.ok("game_open", json!({"game": "chess", "play_as": "second"}));
    assert!(text.contains("You play black"), "{text}");
    assert!(text.contains("Other things you may do now with game_action: resign"), "{text}");
    assert!(text.contains("offer_draw"), "{text}");
    assert!(client.ok("game_list", json!({})).contains("Open now"));
    let (text, is_error) = client.call("game_action", json!({"action": "dance"}));
    assert!(is_error && text.contains("You may: resign, offer_draw"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The steps the state says the model may play now.
fn offered(state: &str) -> Vec<String> {
    let line = state
        .lines()
        .find_map(|l| l.strip_prefix("You may play now: "))
        .unwrap_or_else(|| panic!("no steps offered in: {state}"));
    line.trim_end_matches('.').split(", ").map(str::to_owned).collect()
}

#[test]
fn a_whole_game_of_backgammon() {
    use backgammon_core::Side;
    let sessions = agon::Sessions::new();
    let dir = std::env::temp_dir().join(format!("agon-backgammon-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    sessions.backgammon.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client {
        addr: server.addr.to_string(),
        next_id: 0,
        path: "/mcp",
    };
    let game = sessions.backgammon.clone();

    let list = client.ok("game_list", json!({}));
    assert!(list.contains("Backgammon (\"backgammon\")"), "{list}");
    let help = client.ok("game_help", json!({"topic": "backgammon"}));
    assert!(help.contains("bar/20") && help.contains("6/off"), "{help}");
    for word in ["strategy", "you should", "good move", "prime", "blot"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }

    // The same seed gives the same dice.
    let text = client.ok(
        "game_open",
        json!({"game": "backgammon", "play_as": "black", "setup": "42", "model": "Test Model 2"}),
    );
    assert!(text.contains("New game of backgammon started. Opening roll"), "{text}");
    assert!(text.contains("You play black"), "{text}");
    assert!(text.contains("Your checkers (black): 24: 2, 13: 5, 8: 3, 6: 5."), "{text}");
    assert!(text.contains("Pips left: 167"), "{text}");
    assert_eq!(game.lock().person, Side::White);
    let (text, is_error) = client.call("game_open", json!({"game": "backgammon", "setup": "soon"}));
    assert!(is_error && text.contains("seed of the dice"), "{text}");

    // A picture of the board, from the model's side.
    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 320}}));
    let content = reply["result"]["content"].as_array().unwrap();
    assert!(content[0]["text"].as_str().unwrap().contains("drawn from black's side"));
    assert_eq!(content[1]["mimeType"], "image/png");
    assert!(content[1]["data"].as_str().unwrap().len() < 80_000);

    // Both sides play the first step they may, to the end.
    let mut refused_once = false;
    let mut waited_once = false;
    let mut whole_turn_once = false;
    for _ in 0..6000 {
        if game.lock().finished() {
            break;
        }
        let models = game.lock().game.turn() == Side::Black;
        if !models {
            // Not the model's turn: a move is refused, a wait returns once the person has moved.
            if !waited_once {
                waited_once = true;
                let (text, is_error) = client.call("game_move", json!({"move": "24/23"}));
                assert!(is_error && text.contains("not your turn"), "{text}");
            }
            let mut state = game.lock();
            let step = state.game.legal_steps()[0];
            assert!(state.board_step(step.from, step.to));
            continue;
        }
        let state = client.ok("game_wait", json!({"timeout_seconds": 1}));
        let steps = offered(&state);
        if !refused_once {
            refused_once = true;
            let (text, is_error) = client.call("game_move", json!({"move": "1/24"}));
            assert!(is_error && text.contains("You may play now"), "{text}");
            let (text, is_error) = client.call("game_move", json!({"move": "over there"}));
            assert!(is_error, "{text}");
            assert!(game.lock().game.steps_this_turn().is_empty());
        }
        // Once, a whole turn in one call: two steps of two different checkers, when the
        // second is still open after the first.
        if !whole_turn_once && game.lock().game.dice_left().len() == 2 {
            let mut trial = game.lock().game.clone();
            let first = trial.legal_steps()[0];
            trial.step(first).unwrap();
            if trial.turn() == Side::Black && !trial.is_over() && !trial.legal_steps().is_empty() {
                let second = trial.legal_steps()[0];
                let text = client.ok(
                    "game_move",
                    json!({"move": format!("{first} {second}"), "reason": "Both dice at once."}),
                );
                assert!(text.starts_with(&format!("Played {first} {second}.")), "{text}");
                whole_turn_once = true;
                continue;
            }
        }
        let text = client.ok("game_move", json!({"move": steps[0], "reason": "The first step offered."}));
        assert!(text.starts_with("Played "), "{text}");
    }
    assert!(refused_once && waited_once && whole_turn_once);
    let state = game.lock();
    let outcome = state.game.outcome().expect("the game was played to its end");
    drop(state);

    // The end is in the state, and the record holds every turn with its roll.
    let text = client.ok("game_state", json!({}));
    assert!(text.contains("Game over"), "{text}");
    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["format"], "mcp-games.record/1");
    assert_eq!(record["game"], "backgammon");
    assert_eq!(record["status"], "finished");
    assert_eq!(record["dice_seed"], 42);
    assert_eq!(record["winner"], outcome.winner.name());
    assert_eq!(record["points"], outcome.points());
    assert_eq!(record["players"]["black"]["name"], "Test Model 2");
    assert_eq!(record["players"]["white"]["kind"], "person");
    let moves = record["moves"].as_array().unwrap();
    assert_eq!(moves.len(), game.lock().game.turns().len());
    assert!(moves.len() > 20);
    for turn in moves {
        let by = if turn["side"] == "black" { "model" } else { "person" };
        assert_eq!(turn["by"], by, "{turn}");
        assert!(turn["dice"][0].as_u64().unwrap() >= 1 && turn["dice"][1].as_u64().unwrap() <= 6);
        assert!(turn["board_before"].as_str().unwrap().starts_with("white "));
    }
    assert!(moves.iter().any(|t| t["reason"] == "Both dice at once."));
    // Saved by itself when it ended, and listed.
    let saved = Store::new(&dir).list();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].status, "finished");
    let text = client.ok("game_records", json!({"game": "backgammon"}));
    assert!(text.contains(&saved[0].file), "{text}");

    // The same seed again: the same opening roll.
    let first_roll = record["moves"][0]["dice"].clone();
    client.ok("game_open", json!({"game": "backgammon", "play_as": "white", "setup": "42"}));
    let again = game.lock().game.dice();
    assert_eq!(json!([again.0, again.1]), first_roll);
    assert_eq!(game.lock().person, Side::Black);
    let text = client.ok("game_action", json!({"action": "resign"}));
    assert!(text.contains("resigned"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_model_names_itself_and_keeps_the_name() {
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client {
        addr: server.addr.to_string(),
        next_id: 0,
        path: "/mcp",
    };
    client.ok(
        "game_open",
        json!({"game": "chess", "name": "  Quiet Rook\n", "model": "Claude Opus 5.5"}),
    );
    assert_eq!(sessions.chess.lock().model_name(), "Quiet Rook");
    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["players"]["black"]["name"], "Quiet Rook");
    assert_eq!(record["players"]["black"]["model"], "Claude Opus 5.5");

    // The next game, in another game, without a name: the same one.
    client.ok("game_open", json!({"game": "backgammon"}));
    assert_eq!(sessions.backgammon.lock().model_name(), "Quiet Rook");
    // A new name replaces it; a long one is cut.
    client.ok("game_open", json!({"game": "backgammon", "name": "A name far longer than any card has room for"}));
    assert_eq!(sessions.backgammon.lock().model_name(), "A name far longer than a");
}

#[test]
fn a_whole_game_of_checkers() {
    use checkers_core::Side;
    let sessions = agon::Sessions::new();
    let dir = std::env::temp_dir().join(format!("agon-checkers-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    sessions.checkers.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client {
        addr: server.addr.to_string(),
        next_id: 0,
        path: "/mcp",
    };
    let game = sessions.checkers.clone();

    let help = client.ok("game_help", json!({"topic": "checkers"}));
    assert!(help.contains("c3xe5xg7") && help.contains("english"), "{help}");
    for word in ["strategy", "you should", "good move", "centre", "tempo"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "checkers", "setup": "chinese"}));
    assert!(is_error && text.contains("flying"), "{text}");

    // English rules: Black moves first, so the model as "first" is Black.
    let text = client.ok("game_open", json!({"game": "checkers", "setup": "english", "play_as": "first", "name": "Short King"}));
    assert!(text.contains("English rules; black moves first"), "{text}");
    assert!(text.contains("You play black"), "{text}");
    assert!(text.contains("You may play:"), "{text}");
    // Flying kings, the default: the model second, so the person (White) moves first.
    let text = client.ok("game_open", json!({"game": "checkers"}));
    assert!(text.contains("flying kings rules; white moves first"), "{text}");
    assert!(text.contains("It is the person's move"), "{text}");
    assert_eq!(game.lock().model_name(), "Short King");

    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 320}}));
    let content = reply["result"]["content"].as_array().unwrap();
    assert!(content[0]["text"].as_str().unwrap().contains("drawn from black's side"));
    assert_eq!(content[1]["mimeType"], "image/png");

    let (mut refused, mut took, mut waited) = (false, false, false);
    for _ in 0..600 {
        if game.lock().finished() {
            break;
        }
        if game.lock().game.turn() == Side::White {
            if !waited {
                waited = true;
                let (text, is_error) = client.call("game_move", json!({"move": "f6-e5"}));
                assert!(is_error && text.contains("not your turn"), "{text}");
            }
            let mut state = game.lock();
            let mv = state.game.legal_moves()[0].clone();
            assert!(state.board_move(&mv));
            continue;
        }
        let state = client.ok("game_wait", json!({"timeout_seconds": 1}));
        if !refused {
            refused = true;
            let (text, is_error) = client.call("game_move", json!({"move": "a1-h8"}));
            assert!(is_error && text.contains("You may play"), "{text}");
            let (text, is_error) = client.call("game_move", json!({"move": "banana"}));
            assert!(is_error && text.contains("not a move I can read"), "{text}");
        }
        let line = state
            .lines()
            .find_map(|l| l.strip_prefix("You must take. Your captures: ").or_else(|| l.strip_prefix("You may play: ")))
            .unwrap_or_else(|| panic!("no moves offered: {state}"));
        took |= state.contains("You must take.");
        let first = line.trim_end_matches('.').split(", ").next().unwrap().to_owned();
        let text = client.ok("game_move", json!({"move": first, "reason": "The first one listed."}));
        assert!(text.starts_with(&format!("Played {first}.")), "{text}");
    }
    assert!(refused && waited && took);
    assert!(game.lock().game.is_over(), "the game reached its end");

    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["game"], "checkers");
    assert_eq!(record["rules"], "flying");
    assert_eq!(record["status"], "finished");
    assert_eq!(record["players"]["black"]["name"], "Short King");
    let moves = record["moves"].as_array().unwrap();
    assert_eq!(moves.len(), game.lock().game.history().len());
    assert!(moves.iter().any(|m| m["took"].as_u64().unwrap() > 0));
    assert_eq!(moves[0]["side"], "white");
    assert_eq!(moves[0]["by"], "person");
    assert_eq!(moves[1]["by"], "model");
    assert_eq!(moves[1]["reason"], "The first one listed.");
    assert!(moves[0]["board_before"].as_str().unwrap().starts_with("white a1 c1 e1 g1"));
    let saved = Store::new(&dir).list();
    assert_eq!(saved.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_game_of_sea_battle() {
    use sea_battle_core::Square;
    let sessions = agon::Sessions::new();
    let dir = std::env::temp_dir().join(format!("agon-sea-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    sessions.sea_battle.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client {
        addr: server.addr.to_string(),
        next_id: 0,
        path: "/mcp",
    };
    let game = sessions.sea_battle.clone();

    let help = client.ok("game_help", json!({"topic": "sea_battle"}));
    assert!(help.contains("e5") && help.contains("ten"), "{help}");
    for word in ["strategy", "you should", "good shot", "checkerboard", "parity", "hunt"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "sea_battle", "setup": "seven"}));
    assert!(is_error && text.contains("classic"), "{text}");

    // The model shoots first, but waits for the person's fleet.
    let text = client.ok("game_open", json!({"game": "sea_battle", "play_as": "first", "name": "Admiral Byte"}));
    assert!(text.contains("Lay out your fleet now"), "{text}");
    assert!(text.contains("Fleet: the classic fleet"), "{text}");
    let (text, is_error) = client.call("game_move", json!({"move": "e5"}));
    assert!(is_error && text.contains("still laying out"), "{text}");
    // While its fleet waits for it, game_wait does not wait.
    let text = client.ok("game_wait", json!({"timeout_seconds": 1}));
    assert!(text.contains("Lay out your fleet"), "{text}");
    let (text, is_error) = client.call("game_move", json!({"move": "fleet a1-a5, c1-c4, e1-e3"}));
    assert!(is_error && text.contains("5 ships"), "{text}");
    let text = client.ok("game_move", json!({"move": "fleet a1-a5, c3-f3, h2-h4, e8-g8, j9-j10", "reason": "Kept apart."}));
    assert!(text.contains("carrier at a1-a5") && text.contains("still laying out theirs"), "{text}");
    let text = client.ok("game_wait", json!({"timeout_seconds": 1}));
    assert!(text.contains("still thinking"), "{text}");
    // The record is closed while the game is played: it would show the person's fleet.
    let (text, is_error) = client.call("game_record", json!({}));
    assert!(is_error && text.contains("opens when the game is over"), "{text}");
    // The person's fleet is never shown to the model.
    let person_ship = {
        let state = game.lock();
        state.game.waters(state.person).ships[0]
    };
    let state = client.ok("game_state", json!({}));
    let theirs = state.split("Their waters").nth(1).unwrap().split("Their ships").next().unwrap();
    assert!(!theirs.contains('S'), "{theirs}");
    // Looked for on the person's side only: the model's own list may hold a ship of the same
    // kind on the same square by chance.
    let their_side = state.split("Their waters").nth(1).unwrap().split("Your waters").next().unwrap();
    assert!(!their_side.contains(&format!("{} at {}", person_ship.kind.name(), person_ship.at)), "the person's fleet leaked");
    assert!(game.lock().ready());

    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 640}}));
    let content = reply["result"]["content"].as_array().unwrap();
    assert!(content[0]["text"].as_str().unwrap().contains("Left: their waters"));
    assert_eq!(content[1]["mimeType"], "image/png");

    let (mut refused, mut repeated, mut waited, mut sank) = (false, false, false, false);
    let mut person_i = 0usize;
    for _ in 0..400 {
        if game.lock().finished() {
            break;
        }
        let model_turn = {
            let state = game.lock();
            state.game.turn() == state.model_side()
        };
        if !model_turn {
            if !waited {
                waited = true;
                let (text, is_error) = client.call("game_move", json!({"move": "a1"}));
                assert!(is_error && text.contains("not your turn"), "{text}");
            }
            let mut state = game.lock();
            let person = state.person;
            let open = state.game.open_squares(person);
            let at = open[(person_i * 31) % open.len()];
            person_i += 1;
            assert!(state.person_shoots(at));
            continue;
        }
        let state = client.ok("game_wait", json!({"timeout_seconds": 1}));
        assert!(state.contains("It is your shot"), "{state}");
        if !refused {
            refused = true;
            let (text, is_error) = client.call("game_move", json!({"move": "k11"}));
            assert!(is_error && text.contains("not a square I can read"), "{text}");
        }
        // The model shoots the first square still open, row by row.
        let open = {
            let state = game.lock();
            state.game.open_squares(state.model_side())
        };
        if !repeated && open.len() < 100 {
            repeated = true;
            let shot: Square = Square::all().find(|s| !open.contains(s)).unwrap();
            let (text, is_error) = client.call("game_move", json!({"move": shot.to_string()}));
            assert!(is_error && text.contains("was shot before"), "{text}");
        }
        let text = client.ok("game_move", json!({"move": open[0].to_string(), "reason": "Row by row."}));
        assert!(text.starts_with(&format!("Played {}: a ", open[0])), "{text}");
        sank |= text.contains("it sank the");
    }
    assert!(refused && repeated && waited && sank);
    assert!(game.lock().game.is_over());
    let text = client.ok("game_state", json!({}));
    assert!(text.contains("Game over"), "{text}");

    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["game"], "sea_battle");
    assert_eq!(record["fleet"], "classic");
    assert_eq!(record["first"], "model");
    assert_eq!(record["players"]["model"]["name"], "Admiral Byte");
    assert_eq!(record["fleets"]["person"].as_array().unwrap().len(), 5);
    let moves = record["moves"].as_array().unwrap();
    assert_eq!(moves[0]["by"], "model");
    assert_eq!(moves[0]["move"], "a1");
    assert_eq!(moves[0]["reason"], "Row by row.");
    assert!(moves.iter().any(|m| m["result"] == "sunk" && m["sunk"].is_string()));
    assert_eq!(Store::new(&dir).list().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_game_of_four_in_a_row() {
    use four_in_a_row_core::Side;
    let sessions = agon::Sessions::new();
    let dir = std::env::temp_dir().join(format!("agon-four-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    sessions.four.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client {
        addr: server.addr.to_string(),
        next_id: 0,
        path: "/mcp",
    };
    let game = sessions.four.clone();

    let help = client.ok("game_help", json!({"topic": "four_in_a_row"}));
    assert!(help.contains("column") && help.contains("`4`"), "{help}");
    for word in ["strategy", "you should", "centre", "center", "threat", "good move"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "four_in_a_row", "setup": "big"}));
    assert!(is_error && text.contains("no setup"), "{text}");
    let text = client.ok("game_open", json!({"game": "four_in_a_row", "play_as": "first", "name": "Column Nine"}));
    assert!(text.contains("You play first, your discs are X"), "{text}");
    assert!(text.contains("You may drop into columns: 1, 2, 3, 4, 5, 6, 7."), "{text}");
    assert_eq!(game.lock().person, Side::Second);

    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 448}}));
    let content = reply["result"]["content"].as_array().unwrap();
    assert!(content[0]["text"].as_str().unwrap().contains("red"));
    assert_eq!(content[1]["mimeType"], "image/png");

    // The model fills column 1; the person answers in column 7 until the model is blocked or wins.
    let text = client.ok("game_move", json!({"move": "1", "reason": "Starting at the edge."}));
    assert!(text.starts_with("Played column 1, landing on row 1."), "{text}");
    let (text, is_error) = client.call("game_move", json!({"move": "2"}));
    assert!(is_error && text.contains("not your turn"), "{text}");
    for _ in 0..3 {
        assert!(game.lock().board_drop(6));
        let state = client.ok("game_wait", json!({"timeout_seconds": 1}));
        assert!(state.contains("Last move: second (the person, O) dropped into column 7"), "{state}");
        if game.lock().game.board().height(0) < 3 {
            client.ok("game_move", json!({"move": "a"}));
        } else {
            let text = client.ok("game_move", json!({"move": "1", "reason": "Four up."}));
            assert!(text.contains("Game over: first (you, X) made four in a line"), "{text}");
        }
    }
    let (text, is_error) = client.call("game_move", json!({"move": "9"}));
    assert!(is_error, "{text}");
    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["game"], "four_in_a_row");
    assert_eq!(record["result"], "1-0");
    assert_eq!(record["players"]["first"]["name"], "Column Nine");
    assert_eq!(record["line"].as_array().unwrap().len(), 4);
    assert_eq!(record["moves"].as_array().unwrap().len(), 7);
    assert_eq!(record["moves"][0]["reason"], "Starting at the edge.");
    assert_eq!(Store::new(&dir).list().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_match_of_poker() {
    use poker_core::{Action, Side};
    let sessions = agon::Sessions::new();
    let dir = std::env::temp_dir().join(format!("agon-poker-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    sessions.poker.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client {
        addr: server.addr.to_string(),
        next_id: 0,
        path: "/mcp",
    };
    let game = sessions.poker.clone();

    let help = client.ok("game_help", json!({"topic": "poker"}));
    assert!(help.contains("raise") && help.contains("Ah"), "{help}");
    for word in ["strategy", "you should", "bluff more", "good move"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "poker", "setup": "lots"}));
    assert!(is_error && text.contains("starting stack"), "{text}");
    let text = client.ok("game_open", json!({"game": "poker", "play_as": "first", "setup": "200", "name": "River Rat"}));
    assert!(text.contains("200 chips each, blinds 2/4"), "{text}");
    let model = game.lock().model_side();
    assert_eq!(model, Side::One);

    let state = client.ok("game_state", json!({}));
    assert!(state.contains("Your cards: ") && state.contains("It is your move"), "{state}");
    assert!(state.contains("You have the dealer button"), "{state}");
    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 640}}));
    let content = reply["result"]["content"].as_array().unwrap();
    assert!(content[0]["text"].as_str().unwrap().contains("Hand 1"));
    assert_eq!(content[1]["mimeType"], "image/png");
    // What went by is the model's to remember: no record while the match is played.
    let (text, is_error) = client.call("game_record", json!({}));
    assert!(is_error && text.contains("opens when the game is over"), "{text}");

    // The model pushes every hand; the person calls or checks. A few hands end it.
    let mut hands_seen = 0;
    for _ in 0..400 {
        let (finished, to_act) = {
            let st = game.lock();
            (st.finished(), st.to_act())
        };
        if finished {
            break;
        }
        match to_act {
            Some(side) if side == model => {
                let state = client.ok("game_state", json!({}));
                if state.contains("The hand before") {
                    hands_seen += 1;
                    assert!(!state.contains("hand 1)") || hands_seen >= 1);
                }
                let text = client.ok("game_move", json!({"move": "all-in", "reason": "Pushing."}));
                assert!(!text.is_empty());
            }
            Some(_) => {
                {
                    let mut st = game.lock();
                    let legal = st.game.legal();
                    let action = if legal.call.is_some() { Action::Call } else { Action::Check };
                    assert!(st.person_acts(action));
                }
                client.ok("game_wait", json!({"timeout_seconds": 1}));
            }
            None => panic!("nobody to act in a match that is not over"),
        }
    }
    assert!(game.lock().finished(), "the match should end with every chip on one side");
    let state = client.ok("game_state", json!({}));
    assert!(state.contains("The match is over"), "{state}");
    let (text, is_error) = client.call("game_move", json!({"move": "check"}));
    assert!(is_error, "{text}");

    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["game"], "poker");
    assert_eq!(record["status"], "finished");
    assert_eq!(record["players"]["model"]["name"], "River Rat");
    let hands = record["hands"].as_array().unwrap();
    assert!(!hands.is_empty());
    assert!(hands[0]["cards"]["model"].as_str().unwrap().len() >= 5);
    assert_eq!(record["moves"][0]["reason"], "Pushing.");
    let total: u64 = ["person", "model"].iter().map(|k| record["stacks"][k].as_u64().unwrap()).sum();
    assert_eq!(total, 400, "no chip lost or made");
    assert_eq!(Store::new(&dir).list().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_game_of_durak() {
    use durak_core::{Move, Variant};
    let sessions = agon::Sessions::new();
    let dir = std::env::temp_dir().join(format!("agon-durak-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    sessions.durak.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let game = sessions.durak.clone();

    let help = client.ok("game_help", json!({"topic": "durak"}));
    assert!(help.contains("trump") && help.contains("9h on 7h"), "{help}");
    for word in ["strategy", "you should", "save your trumps", "good move"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "durak", "setup": "strip"}));
    assert!(is_error && text.contains("throw-in"), "{text}");
    let text = client.ok("game_open", json!({"game": "durak", "setup": "transfer", "name": "Ivan"}));
    assert!(text.contains("transfer durak") && text.contains("trump"), "{text}");
    assert_eq!(game.lock().game.variant, Variant::Transfer);
    let model = game.lock().model_side();

    let state = client.ok("game_state", json!({}));
    assert!(state.contains("Your hand (6)") && state.contains("Talon: 24 cards"), "{state}");
    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 640}}));
    assert_eq!(reply["result"]["content"][1]["mimeType"], "image/png");
    let (text, is_error) = client.call("game_record", json!({}));
    assert!(is_error && text.contains("opens when the game is over"), "{text}");

    // Both sides play a plain rule: beat when they can, lay their lowest card, else take or done.
    let pick = |legal: &[Move]| -> Move {
        legal
            .iter()
            .find(|m| matches!(m, Move::Beat { .. }))
            .or_else(|| legal.iter().find(|m| matches!(m, Move::Attack(_))))
            .copied()
            .unwrap_or(legal[0])
    };
    let mut saw_since = false;
    for _ in 0..600 {
        let (finished, to_move, legal) = {
            let st = game.lock();
            (st.finished(), st.to_move(), st.game.legal())
        };
        if finished {
            break;
        }
        match to_move {
            Some(side) if side == model => {
                let state = client.ok("game_state", json!({}));
                saw_since |= state.contains("Since your last move:");
                assert!(!state.contains("Discard pile:") || !state.contains("discard pile contains"), "no list of the discard pile");
                client.ok("game_move", json!({"move": pick(&legal).to_string(), "reason": "Plain play."}));
            }
            Some(_) => {
                assert!(game.lock().person_plays(pick(&legal)));
                client.ok("game_wait", json!({"timeout_seconds": 1}));
            }
            None => panic!("nobody to move in a game that is not over"),
        }
    }
    assert!(game.lock().finished(), "the game should end");
    assert!(saw_since, "the model is told what happened since its last move");
    let state = client.ok("game_state", json!({}));
    assert!(state.contains("The game is over"), "{state}");

    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["game"], "durak");
    assert_eq!(record["variant"], "transfer");
    assert_eq!(record["status"], "finished");
    assert_eq!(record["players"]["model"]["name"], "Ivan");
    assert_eq!(record["dealt"]["model"].as_str().unwrap().split(' ').count(), 6);
    let moves = record["moves"].as_array().unwrap();
    assert!(moves.iter().any(|m| m["reason"] == "Plain play."));
    assert!(moves.iter().all(|m| m["by"] != "table" || m["reason"].is_null()));
    assert_eq!(Store::new(&dir).list().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_game_of_mancala() {
    use mancala_core::Side;
    let sessions = agon::Sessions::new();
    let dir = std::env::temp_dir().join(format!("agon-mancala-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    sessions.mancala.lock().store = Some(Store::new(&dir));
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let game = sessions.mancala.clone();

    let help = client.ok("game_help", json!({"topic": "mancala"}));
    assert!(help.contains("store") && help.contains("`3`"), "{help}");
    for word in ["strategy", "you should", "good move", "keep stones"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "mancala", "setup": "9"}));
    assert!(is_error && text.contains("3 to 6"), "{text}");
    let text = client.ok("game_open", json!({"game": "mancala", "play_as": "first", "setup": "3", "name": "Sower"}));
    assert!(text.contains("3 stones in each pit") && text.contains("You move first"), "{text}");
    assert_eq!(game.lock().person, Side::Second);

    let state = client.ok("game_state", json!({}));
    assert!(state.contains("Your pits 1 to 6 from your left: 3 3 3 3 3 3") && state.contains("sow from pit 1, 2, 3, 4, 5, 6"), "{state}");
    let reply = client.rpc("tools/call", json!({"name": "game_picture", "arguments": {"size": 640}}));
    assert_eq!(reply["result"]["content"][1]["mimeType"], "image/png");
    // Nothing is hidden in mancala: the record is open while the game is played.
    let text = client.ok("game_record", json!({}));
    assert!(text.contains("\"game\": \"mancala\"") || text.contains("\"game\":\"mancala\""), "{text}");

    // Pit 4 of three stones ends in the store: another turn.
    let text = client.ok("game_move", json!({"move": "4", "reason": "Into the store."}));
    assert!(text.contains("the last into your store") && text.contains("you move again"), "{text}");
    let (text, is_error) = client.call("game_move", json!({"move": "4"}));
    assert!(is_error && text.contains("empty"), "{text}");
    for _ in 0..400 {
        let (finished, turn, legal, person) = {
            let st = game.lock();
            (st.finished(), st.game.turn(), st.game.legal(), st.person)
        };
        if finished {
            break;
        }
        if turn == person {
            assert!(game.lock().board_sow(*legal.last().unwrap()));
            // Another turn for the person after a stone in their store: the model waits on.
            let passed = {
                let st = game.lock();
                st.finished() || st.game.turn() != st.person
            };
            if passed {
                let state = client.ok("game_wait", json!({"timeout_seconds": 1}));
                assert!(state.contains("Since your last move:") || state.contains("Game over"), "{state}");
            }
        } else {
            client.ok("game_move", json!({"move": (legal[0] + 1).to_string(), "reason": "From the left."}));
        }
    }
    assert!(game.lock().finished(), "the game should end");
    let state = client.ok("game_state", json!({}));
    assert!(state.contains("Game over"), "{state}");

    let text = client.ok("game_record", json!({}));
    let record: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(record["game"], "mancala");
    assert_eq!(record["stones"], 3);
    assert_eq!(record["status"], "finished");
    assert_eq!(record["players"]["first"]["name"], "Sower");
    assert_eq!(record["moves"][0]["reason"], "Into the store.");
    assert_eq!(record["moves"][0]["again"], true);
    let fb = &record["final_board"]["stores"];
    assert_eq!(fb["first"].as_u64().unwrap() + fb["second"].as_u64().unwrap(), 36, "every stone ends in a store");
    assert_eq!(Store::new(&dir).list().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The person enters a game from the menu: its seat is empty, the model is sent to game_open,
/// the screen forgets who played; a new game on the same screen keeps the model seated.
#[test]
fn entering_a_game_from_the_menu_empties_its_seat() {
    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, false);
    let server = http::serve(Arc::new(HubHost::new(hub.clone())), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };

    // A model opens four in a row and sits at it.
    client.ok("game_open", json!({"game": "four_in_a_row", "name": "Seated"}));
    assert_eq!(hub.seated(), Some("four_in_a_row"));
    assert!(sessions.four.lock().client.is_some(), "the game knows who sat down");
    client.ok("game_state", json!({}));

    // The person goes to the menu and enters durak: the seat there is empty.
    hub.close();
    assert!(hub.enter("durak"));
    assert_eq!(hub.opened(), Some("durak"));
    assert_eq!(hub.seated(), None);
    assert!(sessions.durak.lock().client.is_none(), "the screen offers to connect again");
    for tool in ["game_state", "game_picture", "game_wait"] {
        let (text, is_error) = client.call(tool, json!({}));
        assert!(is_error && text.contains("seat across from them is empty") && text.contains("\"durak\""), "{tool}: {text}");
    }
    let (text, is_error) = client.call("game_move", json!({"move": "take"}));
    assert!(is_error && text.contains("game_open"), "{text}");
    let list = client.ok("game_list", json!({}));
    assert!(list.contains("its seat empty"), "{list}");
    // Even calls from the model do not bring it back as present in the game it left.
    assert!(sessions.durak.lock().client.is_none());

    // The model sits down by opening it, and plays.
    client.ok("game_open", json!({"game": "durak"}));
    assert_eq!(hub.seated(), Some("durak"));
    assert!(sessions.durak.lock().client.is_some());
    assert!(client.ok("game_state", json!({})).contains("Your hand"));

    // Entering the same game from the menu again empties the seat too.
    hub.close();
    hub.enter("durak");
    let (_, is_error) = client.call("game_state", json!({}));
    assert!(is_error);
}

#[test]
fn the_person_can_let_the_model_go() {
    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, false);
    let server = http::serve(Arc::new(HubHost::new(hub.clone())), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };

    client.ok("game_open", json!({"game": "mancala", "name": "Seated"}));
    assert!(sessions.mancala.lock().client.is_some());

    // The ✕ beside "Connected", confirmed: the seat empties, the game stays open on the screen.
    hub.unseat();
    assert_eq!(hub.opened(), Some("mancala"));
    assert_eq!(hub.seated(), None);
    assert!(sessions.mancala.lock().client.is_none(), "the screen offers Connect again");
    let (text, is_error) = client.call("game_move", json!({"move": "3"}));
    assert!(is_error && text.contains("game_open"), "{text}");
    let (text, is_error) = client.call("game_state", json!({}));
    assert!(is_error && text.contains("seat across from them is empty"), "{text}");

    // It may come back by opening the game: a new one.
    client.ok("game_open", json!({"game": "mancala"}));
    assert_eq!(hub.seated(), Some("mancala"));
    assert!(sessions.mancala.lock().client.is_some());
}

#[test]
fn flash_is_a_game_a_model_can_sit_at() {
    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, false);
    let server = http::serve(Arc::new(HubHost::new(hub.clone())), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };

    let list = client.ok("game_list", json!({}));
    assert!(list.contains("Flash (\"flash\")"), "{list}");
    sessions.flash.lock().files = vec!["tetris".into()];
    let opened = client.ok("game_open", json!({"game": "flash", "name": "Pilot"}));
    assert!(opened.contains("No game is open yet") && opened.contains("Their Flash games: tetris."), "{opened}");
    assert_eq!(hub.seated(), Some("flash"));
    assert_eq!(hub.opened(), Some("flash"));
    assert!(sessions.flash.lock().seated(), "the pill shows the model");
    let (text, is_error) = client.call("game_move", json!({"move": "press Space"}));
    assert!(is_error && text.contains("No Flash game is open"), "{text}");
    let (text, is_error) = client.call("game_move", json!({"move": "fly away"}));
    assert!(is_error && text.contains("not a step"), "{text}");
    let help = client.ok("game_help", json!({"topic": "flash"}));
    assert!(help.contains("hold Right 400"), "{help}");

    // The ✕, confirmed: the seat is empty and the pill goes.
    hub.unseat();
    assert!(!sessions.flash.lock().seated());
    let (_, is_error) = client.call("game_state", json!({}));
    assert!(is_error);
}

#[test]
fn a_whole_game_of_bulls_and_cows() {
    use bulls_core::{Outcome, Side};
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let game = sessions.bulls.clone();

    let help = client.ok("game_help", json!({"topic": "bulls_and_cows"}));
    assert!(help.contains("code 4721") && help.contains("bulls"), "{help}");
    for word in ["strategy", "you should", "good guess"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "bulls_and_cows", "setup": "7 digits"}));
    assert!(is_error && text.contains("3, 4 or 5"), "{text}");
    let text = client.ok("game_open", json!({"game": "bulls_and_cows", "play_as": "second", "name": "Breaker"}));
    assert!(text.contains("code 4721") && text.contains("The person guesses first"), "{text}");
    game.lock().person_code("9638").unwrap();
    client.ok("game_move", json!({"move": "code 4721", "reason": "Spread out."}));

    // The record is closed while the game is played: the codes are each side's own.
    let (text, is_error) = client.call("game_record", json!({}));
    assert!(is_error && text.contains("opens when the game is over"), "{text}");

    for theirs in ["0123", "4567", "8960", "9638"] {
        game.lock().person_guess("5602").unwrap();
        let state = client.ok("game_state", json!({}));
        assert!(!state.contains("9638"), "the person's code leaked: {state}");
        let text = client.ok("game_move", json!({"move": format!("guess {theirs}"), "reason": "Each answer narrows it."}));
        assert!(text.starts_with(&format!("Played {theirs}: ")), "{text}");
    }
    assert_eq!(game.lock().game.outcome(), Some(Outcome::Won(Side::Model)));
    let text = client.ok("game_record", json!({}));
    assert!(text.contains("9638") && text.contains("4721"), "{text}");
    let list = client.ok("game_list", json!({}));
    assert!(list.contains("Bulls and Cows (\"bulls_and_cows\")"), "{list}");
}

#[test]
fn a_whole_game_of_dots_and_boxes() {
    use dots_core::Line;
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let game = sessions.dots.clone();

    let help = client.ok("game_help", json!({"topic": "dots_and_boxes"}));
    assert!(help.contains("a1-b1") && help.contains("Draw again"), "{help}");
    for word in ["strategy", "you should", "good move", "chain"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "dots_and_boxes", "setup": "9"}));
    assert!(is_error && text.contains("3 to 7"), "{text}");
    let text = client.ok("game_open", json!({"game": "dots_and_boxes", "play_as": "second", "setup": "3x3", "name": "Sticks"}));
    assert!(text.contains("3 by 3") && text.contains("The person draws first"), "{text}");
    // Open while playing: nothing is hidden in this game.
    let text = client.ok("game_record", json!({}));
    assert!(text.contains("dots_and_boxes"), "{text}");

    // A model turn of two lines: the person leaves a1 and b1 each one line short.
    let person = |text: &str| {
        let line = Line::parse(text, 3).unwrap();
        assert!(game.lock().board_draw(line), "{text}");
    };
    person("a1-b1");
    client.ok("game_move", json!({"move": "a1-a2"}));
    person("b1-c1");
    client.ok("game_move", json!({"move": "c1-c2"}));
    person("a2-b2");
    let text = client.ok("game_move", json!({"move": "b2-c2"}));
    assert!(text.contains("Played b2-c2"), "{text}");
    person("a3-a4");
    let text = client.ok("game_move", json!({"move": "b1-b2", "reason": "Both boxes."}));
    assert!(text.contains("closes a1 and b1") && text.contains("Draw again."), "{text}");
    // Still its turn: game_wait answers at once, and a second line of the same turn is played.
    let text = client.ok("game_wait", json!({"timeout_seconds": 5}));
    assert!(text.contains("your turn again"), "{text}");
    client.ok("game_move", json!({"move": "c3-d3"}));
    // Then on to the end, each side taking the first open line.
    loop {
        let (finished, models, next) = {
            let state = game.lock();
            (state.finished(), state.model_side() == state.game.turn(), state.game.open_lines().first().copied())
        };
        if finished {
            break;
        }
        let next = next.unwrap();
        if models {
            client.ok("game_move", json!({"move": next.to_string()}));
        } else {
            assert!(game.lock().board_draw(next));
        }
    }
    let record: serde_json::Value = serde_json::from_str(&client.ok("game_record", json!({}))).unwrap();
    assert!(record["winner"].is_string() || record["result"] == "1/2-1/2");
    assert_eq!(record["moves"].as_array().unwrap().len(), 24);
    let list = client.ok("game_list", json!({}));
    assert!(list.contains("Dots and Boxes (\"dots_and_boxes\")"), "{list}");
}

#[test]
fn a_whole_game_of_hex() {
    use hex_core::Move;
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let game = sessions.hex.clone();

    let help = client.ok("game_help", json!({"topic": "hex"}));
    assert!(help.contains("swap") && help.contains("f6"), "{help}");
    for word in ["strategy", "you should", "good move", "bridge"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "hex", "setup": "10"}));
    assert!(is_error && text.contains("9, 11 or 13"), "{text}");
    let text = client.ok("game_open", json!({"game": "hex", "play_as": "second", "setup": "9", "name": "Tiles"}));
    assert!(text.contains("9 by 9") && text.contains("swap rule on"), "{text}");
    let text = client.ok("game_record", json!({}));
    assert!(text.contains("\"hex\""), "open while playing: {text}");

    let person = |text: &str| assert!(game.lock().board_play(Move::parse(text, 9).unwrap()), "{text}");
    person("e1");
    let text = client.ok("game_move", json!({"move": "swap", "reason": "The first tile is strong."}));
    assert!(text.contains("a5"), "e1 mirrored is a5: {text}");
    // The person, scattered along row 9; the model across row 5 from a5.
    for (p, m) in ["a9", "b9", "c9", "d9", "e9", "f9", "g9", "h9"].iter().zip(["b5", "c5", "d5", "e5", "f5", "g5", "h5", "i5"]) {
        person(p);
        client.ok("game_move", json!({"move": m}));
        if game.lock().finished() {
            break;
        }
    }
    let record: serde_json::Value = serde_json::from_str(&client.ok("game_record", json!({}))).unwrap();
    assert_eq!(record["winner"], "blue");
    assert_eq!(record["chain"][0], "a5");
    assert_eq!(record["moves"][1]["move"], "swap");
    let list = client.ok("game_list", json!({}));
    assert!(list.contains("Hex (\"hex\")"), "{list}");
}

#[test]
fn a_whole_game_of_go() {
    use go_core::Move;
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut client = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let game = sessions.go.clone();

    let help = client.ok("game_help", json!({"topic": "go"}));
    for word in ["pass", "D4", "dead D4", "accept", "resume", "superko", "komi"] {
        assert!(help.contains(word), "help names '{word}': {help}");
    }
    for word in ["strategy", "you should", "good move", "best move", "territory is worth"] {
        assert!(!help.to_lowercase().contains(word), "help must not coach: found '{word}'");
    }
    let (text, is_error) = client.call("game_open", json!({"game": "go", "setup": "10"}));
    assert!(is_error && text.contains("9, 13 or 19"), "{text}");
    let text = client.ok("game_open", json!({"game": "go", "play_as": "white", "setup": "9", "name": "Stones"}));
    assert!(text.contains("9 by 9") && text.contains("komi 7.5") && text.contains("You are White"), "{text}");
    let text = client.ok("game_record", json!({}));
    assert!(text.contains("\"go\""), "open while playing: {text}");

    let person = |text: &str| assert!(game.lock().board_play(Move::parse(text, 9).unwrap()), "{text}");
    // White closes round black D5 and takes it.
    for (p, m) in [("D5", "C5"), ("J1", "E5"), ("J2", "D6")] {
        person(p);
        client.ok("game_move", json!({"move": m, "reason": "Closing in."}));
    }
    person("J3");
    let (text, is_error) = client.call("game_move", json!({"move": "I4"}));
    assert!(is_error && text.contains("no column I"), "{text}");
    let text = client.ok("game_move", json!({"move": "d4", "reason": "The last liberty."}));
    assert!(text.contains("Played D4, taking 1 stone (D5)"), "{text}");
    assert_eq!(game.lock().game.captures(go_core::Stone::White), 1);
    // Both pass: the count.
    person("pass");
    let text = client.ok("game_move", json!({"move": "pass"}));
    assert!(text.contains("count") && text.contains("Play has stopped"), "{text}");
    let text = client.ok("game_move", json!({"move": "dead J1", "reason": "Three stones on the edge with no room."}));
    assert!(text.contains("marked dead"), "{text}");
    for stone in ["C5", "E5", "D6", "D4"] {
        let text = client.ok("game_move", json!({"move": format!("alive {stone}")}));
        assert!(text.contains("marked alive"), "{text}");
    }
    let text = client.ok("game_move", json!({"move": "accept"}));
    assert!(text.contains("game_wait"), "{text}");
    assert!(game.lock().board_accept(), "the person accepts");
    let record: serde_json::Value = serde_json::from_str(&client.ok("game_record", json!({}))).unwrap();
    assert_eq!(record["status"], "finished");
    let result = record["result"].as_str().unwrap().to_owned();
    assert_eq!(result, "W+88.5", "white's four stones and every point round them");
    assert!(record["count"]["dead"].as_array().unwrap().iter().any(|d| d == "J1"));
    assert_eq!(record["moves"][7]["captured"], json!(["D5"]));
    let sgf = record["sgf"].as_str().unwrap();
    assert!(sgf.contains(&format!("RE[{result}]")), "{sgf}");
    let read = go_core::sgf::read(sgf).unwrap();
    assert_eq!(&read.replay().unwrap(), game.lock().game.board(), "the SGF replays to the board");
    let list = client.ok("game_list", json!({}));
    assert!(list.contains("Go (\"go\")"), "{list}");
}

#[test]
fn a_model_plays_go_for_the_person() {
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut against = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let mut you = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp/you" };
    against.ok("game_open", json!({"game": "go", "play_as": "white", "setup": "9", "name": "Rival"}));
    let text = you.ok("game_open", json!({"game": "go", "name": "Helper"}));
    assert!(text.contains("You play for the person"), "{text}");
    let state = you.ok("game_state", json!({}));
    assert!(state.contains("You are Black (X)") && state.contains("It is your move"), "{state}");
    you.ok("game_move", json!({"move": "E5", "reason": "The centre."}));
    against.ok("game_move", json!({"move": "D5"}));
    you.ok("game_move", json!({"move": "pass"}));
    let text = against.ok("game_move", json!({"move": "pass"}));
    assert!(text.contains("count"), "{text}");
    you.ok("game_move", json!({"move": "accept"}));
    against.ok("game_move", json!({"move": "accept"}));
    let state = sessions.go.lock();
    assert!(state.game.outcome().is_some(), "both seats accepted");
    let record = state.record();
    assert_eq!(record["moves"][0]["by"], "model for you");
    assert_eq!(record["moves"][1]["by"], "model");
    drop(state);
    // A model asked to play for the person sits there by `seat`.
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut alone = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let text = alone.ok("game_open", json!({"game": "go", "seat": "for_you", "name": "Helper"}));
    assert!(text.contains("person's seat") || text.contains("play for the person"), "{text}");
    assert!(sessions.go.lock().you.is_some());
}

#[test]
fn the_seat_for_you_joins_the_open_game() {
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut against = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let mut you = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp/you" };
    against.ok("game_open", json!({"game": "mancala", "play_as": "first", "name": "Rival"}));
    against.ok("game_move", json!({"move": "1", "reason": "Rival's own plan."}));
    let text = you.ok("game_open", json!({"game": "mancala", "name": "Helper"}));
    assert!(text.contains("You play for the person"), "{text}");
    assert_eq!(sessions.mancala.lock().game.moves().len(), 1, "nothing restarted: Rival's move stands");
    let state = you.ok("game_state", json!({}));
    assert!(state.contains("You play for the person") && state.contains("It is your move"), "{state}");
    you.ok("game_move", json!({"move": "4", "reason": "Into the store."}));
    assert_eq!(sessions.mancala.lock().game.moves().len(), 2);
    // The model against the person still reads its own side, and, while the game is in play,
    // its own reasons only.
    let state = against.ok("game_state", json!({}));
    assert!(state.contains("Your pits"), "{state}");
    let record: serde_json::Value = serde_json::from_str(&against.ok("game_record", json!({}))).unwrap();
    assert_eq!(record["moves"][1]["by"], "model for you");
    assert_eq!(record["moves"][1]["reason"], serde_json::Value::Null, "Helper's reason stays hidden from Rival");
    assert_eq!(record["moves"][0]["reason"], "Rival's own plan.");
    assert_eq!(sessions.mancala.lock().record()["moves"][1]["reason"], "Into the store.", "the record itself keeps it");
}

#[test]
fn a_game_without_a_seat_for_you_says_so() {
    let sessions = agon::Sessions::new();
    let server = http::serve(Arc::new(HubHost::new(agon::hub(&sessions, false))), 0).unwrap();
    let mut you = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp/you" };
    let (text, is_error) = you.call("game_open", json!({"game": "flash"}));
    assert!(is_error && text.contains("no seat for you"), "{text}");
    let (text, is_error) = you.call("game_state", json!({}));
    assert!(is_error, "{text}");
}

#[test]
fn two_models_play_a_whole_game_of_mancala() {
    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, false);
    hub.set_pace(std::time::Duration::from_millis(20));
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let mut rival = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp" };
    let mut helper = Client { addr: server.addr.to_string(), next_id: 0, path: "/mcp/you" };
    let intro = helper.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "gemini-cli", "version": "1.0"}}));
    assert!(intro["result"]["instructions"].as_str().unwrap().contains("in the person's place"), "{intro}");
    rival.ok("game_open", json!({"game": "mancala", "play_as": "second", "name": "Rival"}));
    helper.ok("game_open", json!({"game": "mancala", "name": "Helper"}));
    let started = std::time::Instant::now();
    let mut moves = 0;
    // Each side plays the first pit it may, until the game ends.
    let first_legal = |state: &str| -> Option<String> {
        let at = state.find("sow from pit ")?;
        Some(state[at + 13..].split(|c: char| !c.is_ascii_digit()).next()?.to_owned())
    };
    for _ in 0..200 {
        let mine = helper.ok("game_wait", json!({"timeout_seconds": 1}));
        if mine.contains("Game over") {
            break;
        }
        if let Some(pit) = first_legal(&mine) {
            helper.ok("game_move", json!({"move": pit, "reason": "For the person."}));
            moves += 1;
            continue;
        }
        let theirs = rival.ok("game_wait", json!({"timeout_seconds": 1}));
        if theirs.contains("Game over") {
            break;
        }
        if let Some(pit) = first_legal(&theirs) {
            rival.ok("game_move", json!({"move": pit, "reason": "Against the person."}));
            moves += 1;
        }
    }
    let state = sessions.mancala.lock();
    assert!(state.game.is_over(), "the game ended");
    // Both always take the first pit they may: that game ends after ten sowings.
    assert_eq!(moves, state.game.moves().len(), "every move came through the two seats");
    assert!(moves >= 10);
    assert!(started.elapsed() >= std::time::Duration::from_millis(20) * (moves as u32 - 2), "every move waited for the pace");
    let record = state.record();
    assert_eq!(record["players"]["first"]["played_for_by"], "Helper");
    assert_eq!(record["players"]["second"]["name"], "Rival");
    let by: Vec<&str> = record["moves"].as_array().unwrap().iter().map(|m| m["by"].as_str().unwrap()).collect();
    assert!(by.iter().all(|b| *b == "model" || *b == "model for you"), "{by:?}");
    assert!(by.contains(&"model") && by.contains(&"model for you"));
}

/// Two models at a table of three, each its own client with its own session: the second sits
/// down without dealing again, each `game_state` shows only its own hand, and a move by one on
/// the other's turn is refused.
#[test]
fn two_models_at_one_table_each_see_their_own_hand() {
    use agon_durak::session::PERSON;
    use durak_core::Move;

    struct Seated {
        addr: String,
        session: Option<String>,
        next_id: u64,
    }
    impl Seated {
        fn rpc(&mut self, method: &str, params: Value) -> Value {
            self.next_id += 1;
            let body = json!({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params}).to_string();
            let (status, text, session) = http::post_json_session(&self.addr, "/mcp", &body, self.session.as_deref()).unwrap();
            assert_eq!(status, 200, "{text}");
            if method == "initialize" {
                self.session = session;
            }
            serde_json::from_str(&text).unwrap()
        }
        fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
            let reply = self.rpc("tools/call", json!({"name": tool, "arguments": arguments}));
            (reply["result"]["content"][0]["text"].as_str().unwrap().to_owned(), reply["result"]["isError"].as_bool().unwrap())
        }
    }

    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, false);
    hub.set_pace(Duration::from_millis(20));
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let game = sessions.durak.clone();
    let mut gemini = Seated { addr: server.addr.to_string(), session: None, next_id: 0 };
    let mut llama = Seated { addr: server.addr.to_string(), session: None, next_id: 0 };
    for (client, name) in [(&mut gemini, "gemini-cli"), (&mut llama, "llama")] {
        client.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1"}}));
        assert!(client.session.is_some(), "each client gets a session");
    }

    let (text, is_error) = gemini.call("game_open", json!({"game": "durak", "players": 3, "name": "Gemini"}));
    assert!(!is_error && text.contains("for three"), "{text}");
    let dealt = game.lock().game.hands.clone();
    let (text, is_error) = llama.call("game_open", json!({"game": "durak", "players": 3, "name": "Llama"}));
    assert!(!is_error && text.contains("You sit down"), "the second joins: {text}");
    assert_eq!(game.lock().game.hands, dealt, "nothing was dealt again");
    assert_eq!(game.lock().model_name_at(0), "Gemini");
    assert_eq!(game.lock().model_name_at(1), "Llama");

    // Each reads its own hand and none of the others'.
    let words = |text: &str| text.split(|c: char| !c.is_ascii_alphanumeric()).map(str::to_owned).collect::<Vec<_>>();
    for (seat, client) in [(1usize, &mut gemini), (2, &mut llama)] {
        let (state, is_error) = client.call("game_state", json!({}));
        assert!(!is_error, "{state}");
        let seen = words(&state);
        for (s, hand) in dealt.iter().enumerate() {
            for card in hand {
                assert_eq!(seen.contains(&card.to_string()), s == seat, "seat {seat} and seat {s}'s {card}: {state}");
            }
        }
    }

    // The person plays until a model is to move; the other model is refused.
    let plain = |legal: &[Move]| legal.iter().find(|m| matches!(m, Move::Beat { .. } | Move::Attack(_))).copied().unwrap_or(legal[0]);
    let to_move = loop {
        let (seat, legal) = {
            let state = game.lock();
            (state.to_move().unwrap(), state.game.legal())
        };
        if seat != PERSON {
            break seat;
        }
        assert!(game.lock().person_plays(plain(&legal)));
    };
    let legal = game.lock().game.legal();
    let mv = plain(&legal).to_string();
    let (mover, other) = if to_move == 1 { (&mut gemini, &mut llama) } else { (&mut llama, &mut gemini) };
    let (text, is_error) = other.call("game_move", json!({"move": mv}));
    assert!(is_error && text.contains("not your turn"), "{text}");
    let moves = game.lock().game.moves.len();
    let (text, is_error) = mover.call("game_move", json!({"move": mv, "reason": "My turn."}));
    assert!(!is_error && text.starts_with("Played "), "{text}");
    assert_eq!(game.lock().game.moves.len(), moves + 1);
}
