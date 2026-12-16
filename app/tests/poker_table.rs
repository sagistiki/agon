//! Poker at a table of three through Agon's tools over HTTP: two models, each with its own MCP
//! session at `/mcp`. The first opens the table for three; the second sits down without
//! restarting it; each reads only its own two cards, and a move out of turn is refused.

use std::sync::Arc;
use std::time::Duration;

use game_mcp::http;
use game_mcp::hub::HubHost;
use serde_json::{Value, json};

/// A client with its own session, as `app/tests/tools.rs` has one without.
struct Client {
    addr: String,
    session: Option<String>,
    next_id: u64,
}

impl Client {
    fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let body = json!({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params});
        let (status, text, session) = http::post_json_session(&self.addr, "/mcp", &body.to_string(), self.session.as_deref()).unwrap();
        assert_eq!(status, 200, "{text}");
        if method == "initialize" {
            self.session = session;
        }
        serde_json::from_str(&text).unwrap()
    }

    /// Calls a tool; returns its text and whether it was an error.
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let reply = self.rpc("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &reply["result"];
        assert!(result.is_object(), "{reply}");
        (result["content"][0]["text"].as_str().unwrap().to_owned(), result["isError"].as_bool().unwrap())
    }

    fn ok(&mut self, tool: &str, arguments: Value) -> String {
        let (text, is_error) = self.call(tool, arguments);
        assert!(!is_error, "{tool}: {text}");
        text
    }

    fn hello(&mut self, name: &str) {
        self.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1.0"}}));
    }
}

/// The words cut at anything not a letter or digit.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

#[test]
fn two_models_at_a_table_of_three_each_read_only_their_own_cards() {
    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, false);
    hub.set_pace(Duration::ZERO);
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let addr = server.addr.to_string();
    let mut alpha = Client { addr: addr.clone(), session: None, next_id: 0 };
    let mut beta = Client { addr, session: None, next_id: 0 };
    let game = sessions.poker.clone();

    alpha.hello("alpha-cli");
    let opened = alpha.ok("game_open", json!({"game": "poker", "players": 3, "name": "Alpha"}));
    assert!(opened.contains("hold'em for 3"), "{opened}");
    let seed = game.lock().game.seed();

    beta.hello("beta-cli");
    assert!(beta.session.is_some() && beta.session != alpha.session, "each client its own session");
    let joined = beta.ok("game_open", json!({"game": "poker", "name": "Beta"}));
    assert!(joined.contains("You sit down at Poker"), "the second sits down without restarting: {joined}");
    assert_eq!(game.lock().game.seed(), seed, "the match was not dealt again");

    // The person has the button (seat 1); Alpha sits on their left (seat 2), Beta next (seat 3).
    let holes: Vec<Vec<String>> = game.lock().game.hand().holes.iter().map(|h| h.iter().map(ToString::to_string).collect()).collect();
    for (client, seat) in [(&mut alpha, 1usize), (&mut beta, 2usize)] {
        let state = client.ok("game_state", json!({}));
        assert!(state.contains(&format!("You sit at seat {}", seat + 1)), "{state}");
        for (other, two) in holes.iter().enumerate() {
            for card in two {
                assert_eq!(words(&state).contains(&card.as_str()), other == seat, "seat {seat} and seat {other}'s {card}: {state}");
            }
        }
    }

    // Before the flop the seat after the big blind acts first: the person. Both models wait.
    for client in [&mut alpha, &mut beta] {
        let (text, is_error) = client.call("game_move", json!({"move": "call"}));
        assert!(is_error && text.contains("not your turn"), "{text}");
    }
    {
        let mut state = game.lock();
        let call = state.game.read("call").unwrap();
        assert!(state.person_acts(call));
    }
    // Alpha, the small blind, is next: Beta may not act before it.
    let (text, is_error) = beta.call("game_move", json!({"move": "check"}));
    assert!(is_error && text.contains("not your turn"), "{text}");
    let played = alpha.ok("game_move", json!({"move": "call", "reason": "A cheap look."}));
    assert!(played.starts_with("Played call 10."), "{played}");
    assert!(beta.ok("game_wait", json!({"timeout_seconds": 1})).contains("It is your move"));
    beta.ok("game_move", json!({"move": "check"}));
    assert_eq!(game.lock().game.hand().board.len(), 3, "the flop is out");

    let record = game.lock().record();
    assert_eq!(record["players"]["model 1"]["name"], "Alpha");
    assert_eq!(record["players"]["model 2"]["name"], "Beta");
    assert_eq!(record["moves"][1]["reason"], "A cheap look.");
    // The record of a match in play stays closed to both.
    let (text, is_error) = beta.call("game_record", json!({}));
    assert!(is_error && text.contains("opens when the game is over"), "{text}");
}
