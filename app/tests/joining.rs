//! Every way a model joins a game, against the real games: with a session or with plain posts
//! (no initialize), first or second, at a game for two or a table of several. Each must sit
//! where the rules say and have its tools act for that seat.

use std::sync::Arc;

use game_mcp::http;
use game_mcp::hub::HubHost;
use serde_json::{Value, json};

struct Client {
    addr: String,
    session: Option<String>,
}

impl Client {
    fn new(addr: &str) -> Client {
        Client { addr: addr.to_owned(), session: None }
    }

    /// Says hello, as a real MCP client does, and keeps the session it is given.
    fn hello(mut self, name: &str) -> Client {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1"}}}).to_string();
        let (_, _, session) = http::post_json_session(&self.addr, "/mcp", &body, None).unwrap();
        self.session = session;
        self
    }

    fn call(&self, tool: &str, arguments: Value) -> (String, bool) {
        let body = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": tool, "arguments": arguments}}).to_string();
        let (status, text, _) = http::post_json_session(&self.addr, "/mcp", &body, self.session.as_deref()).unwrap();
        assert_eq!(status, 200, "{text}");
        let reply: Value = serde_json::from_str(&text).unwrap();
        let result = &reply["result"];
        (result["content"][0]["text"].as_str().unwrap_or("").to_owned(), result["isError"].as_bool().unwrap_or(false))
    }

    fn ok(&self, tool: &str, arguments: Value) -> String {
        let (text, error) = self.call(tool, arguments);
        assert!(!error, "{tool}: {text}");
        text
    }
}

fn agon() -> (agon::Sessions, String) {
    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, false);
    hub.set_pace(std::time::Duration::from_millis(5));
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let addr = server.addr.to_string();
    std::mem::forget(server);
    (sessions, addr)
}

#[test]
fn a_plain_client_second_at_hex_plays_for_the_person() {
    let (sessions, addr) = agon();
    let claude = Client::new(&addr).hello("claude-code");
    let plain = Client::new(&addr);
    claude.ok("game_open", json!({"game": "hex", "name": "Claude"}));
    let sat = plain.ok("game_open", json!({"game": "hex", "name": "Gemini"}));
    assert!(sat.contains("person's seat"), "{sat}");
    let played = plain.ok("game_move", json!({"move": "c2", "reason": "A start."}));
    assert!(played.starts_with("Played c2"), "the plain client plays red for the person: {played}");
    let state = plain.ok("game_state", json!({}));
    assert!(state.contains("You play for the person"), "{state}");
    let answer = claude.ok("game_move", json!({"move": "f6"}));
    assert!(answer.starts_with("Played f6"), "{answer}");
    assert_eq!(sessions.hex.lock().game.moves().len(), 2);
}

#[test]
fn a_session_client_second_at_hex_plays_for_the_person() {
    let (sessions, addr) = agon();
    let claude = Client::new(&addr).hello("claude-code");
    let gemini = Client::new(&addr).hello("gemini-cli");
    claude.ok("game_open", json!({"game": "hex"}));
    gemini.ok("game_open", json!({"game": "hex"}));
    assert!(gemini.ok("game_move", json!({"move": "c2"})).starts_with("Played c2"));
    assert!(claude.ok("game_move", json!({"move": "f6"})).starts_with("Played f6"));
    assert_eq!(sessions.hex.lock().game.moves().len(), 2);
}

#[test]
fn a_plain_client_first_then_a_session_client() {
    let (sessions, addr) = agon();
    let plain = Client::new(&addr);
    let claude = Client::new(&addr).hello("claude-code");
    plain.ok("game_open", json!({"game": "hex"}));
    let sat = claude.ok("game_open", json!({"game": "hex"}));
    assert!(sat.contains("person's seat"), "{sat}");
    assert!(claude.ok("game_move", json!({"move": "c2"})).starts_with("Played c2"));
    assert!(plain.ok("game_move", json!({"move": "f6"})).starts_with("Played f6"));
    assert_eq!(sessions.hex.lock().game.moves().len(), 2);
}

#[test]
fn a_model_asked_to_play_for_the_person_sits_there_alone() {
    let (sessions, addr) = agon();
    let claude = Client::new(&addr).hello("claude-code");
    let sat = claude.ok("game_open", json!({"game": "mancala", "seat": "for_you"}));
    assert!(sat.contains("person's seat"), "{sat}");
    assert!(sessions.mancala.lock().you.is_some());
}

#[test]
fn three_session_models_fill_a_durak_table() {
    let (sessions, addr) = agon();
    let a = Client::new(&addr).hello("a");
    let b = Client::new(&addr).hello("b");
    let c = Client::new(&addr).hello("c");
    a.ok("game_open", json!({"game": "durak", "players": 4}));
    b.ok("game_open", json!({"game": "durak"}));
    c.ok("game_open", json!({"game": "durak"}));
    let seats: Vec<bool> = sessions.durak.lock().models.iter().map(|m| m.client.is_some()).collect();
    assert_eq!(seats, vec![true, true, true], "each model at its own seat");
    for (client, mine) in [(&a, "a"), (&b, "b"), (&c, "c")] {
        let state = client.ok("game_state", json!({}));
        assert!(state.contains("Your hand"), "{mine}: {state}");
    }
}

#[test]
fn opening_again_from_the_persons_seat_keeps_the_game() {
    for plain in [true, false] {
        let (sessions, addr) = agon();
        let claude = Client::new(&addr).hello("claude-code");
        let other = if plain { Client::new(&addr) } else { Client::new(&addr).hello("gemini-cli") };
        claude.ok("game_open", json!({"game": "hex"}));
        other.ok("game_open", json!({"game": "hex"}));
        other.ok("game_move", json!({"move": "c2"}));
        let again = other.ok("game_open", json!({"game": "hex"}));
        assert!(again.contains("person's seat"), "plain {plain}: {again}");
        assert_eq!(sessions.hex.lock().game.moves().len(), 1, "plain {plain}: nothing restarted");
        assert!(claude.ok("game_move", json!({"move": "f6"})).starts_with("Played f6"));
        assert!(other.ok("game_move", json!({"move": "e7"})).starts_with("Played e7"), "plain {plain}");
    }
}

#[test]
fn opening_again_from_the_seat_across_keeps_a_game_two_models_play() {
    let (sessions, addr) = agon();
    let claude = Client::new(&addr).hello("claude-code");
    let gemini = Client::new(&addr).hello("gemini-cli");
    claude.ok("game_open", json!({"game": "hex"}));
    gemini.ok("game_open", json!({"game": "hex"}));
    gemini.ok("game_move", json!({"move": "c2"}));
    claude.ok("game_move", json!({"move": "f6"}));
    let again = claude.ok("game_open", json!({"game": "hex"}));
    assert_eq!(sessions.hex.lock().game.moves().len(), 2, "a model across opening again sits down again: {again}");
    assert!(gemini.ok("game_move", json!({"move": "e7"})).starts_with("Played e7"));
}

#[test]
fn a_third_model_at_a_game_for_two_is_told_both_seats_are_taken() {
    let (sessions, addr) = agon();
    let a = Client::new(&addr).hello("a");
    let b = Client::new(&addr).hello("b");
    let c = Client::new(&addr).hello("c");
    a.ok("game_open", json!({"game": "hex"}));
    b.ok("game_open", json!({"game": "hex"}));
    b.ok("game_move", json!({"move": "c2"}));
    let (told, error) = c.call("game_open", json!({"game": "hex"}));
    assert!(error && told.contains("taken"), "{told}");
    assert_eq!(sessions.hex.lock().game.moves().len(), 1, "the game the two play goes on");
    assert!(a.ok("game_move", json!({"move": "f6"})).starts_with("Played f6"));
}

#[test]
fn three_models_sit_at_a_poker_table() {
    let (sessions, addr) = agon();
    let a = Client::new(&addr).hello("a");
    let b = Client::new(&addr).hello("b");
    let c = Client::new(&addr).hello("c");
    a.ok("game_open", json!({"game": "poker", "players": 4}));
    b.ok("game_open", json!({"game": "poker"}));
    c.ok("game_open", json!({"game": "poker"}));
    let seated = sessions.poker.lock().models.iter().filter(|m| m.seated()).count();
    assert_eq!(seated, 3, "each model at its own seat");
    for client in [&a, &b, &c] {
        assert!(!client.call("game_state", json!({})).1);
    }
}
