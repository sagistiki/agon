//! A session per client: the server hands each a session id at `initialize`; at a game with
//! several model seats each session plays its own seat, and a client with no session plays the
//! first, as before.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use game_mcp::hub::{Action, GameInfo, Hub, HubHost, LiveGame, Skills};
use game_mcp::http;
use game_mcp::records::Store;
use serde_json::{Value, json};

/// A table of two model seats that only counts moves.
#[derive(Default)]
struct Two {
    moves: Mutex<Vec<(usize, String)>>,
    seated: Mutex<Vec<bool>>,
    /// The name each opening came with, in order.
    names: Mutex<Vec<Option<String>>>,
    starts: Mutex<u32>,
    over: Mutex<bool>,
    /// Whether a seat may be added before play.
    growable: bool,
}

impl LiveGame for Two {
    fn info(&self) -> GameInfo {
        GameInfo { id: "two", title: "Two", about: "A test table.", ready: true }
    }
    fn help(&self) -> &'static str {
        "help"
    }
    fn state(&self) -> String {
        self.state_at(0)
    }
    fn picture(&self, _size: u32) -> (String, Vec<u8>) {
        (String::new(), Vec::new())
    }
    fn start(&self, options: &Value) -> Result<String, String> {
        *self.seated.lock().unwrap() = vec![true, false];
        *self.starts.lock().unwrap() += 1;
        *self.over.lock().unwrap() = false;
        self.names.lock().unwrap().push(options.get("name").and_then(Value::as_str).map(str::to_owned));
        Ok("Started.".to_owned())
    }
    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.play_at(0, text, reason)
    }
    fn wait(&self, _timeout: Duration) -> bool {
        true
    }
    fn actions(&self) -> Vec<Action> {
        Vec::new()
    }
    fn act(&self, _action: &str) -> Result<String, String> {
        Err("none".to_owned())
    }
    fn record(&self) -> Value {
        json!({"status": if *self.over.lock().unwrap() { "finished" } else { "in progress" }})
    }
    fn save(&self) -> Result<PathBuf, String> {
        Err("no".to_owned())
    }
    fn store(&self) -> Option<Store> {
        None
    }
    fn model_name(&self) -> String {
        "Claude".to_owned()
    }
    fn seen(&self, _introduced: Option<(&str, &str)>) {}
    fn state_at(&self, seat: usize) -> String {
        format!("You sit at seat {seat}.")
    }
    fn play_at(&self, seat: usize, text: &str, _reason: Option<&str>) -> Result<String, String> {
        self.moves.lock().unwrap().push((seat, text.to_owned()));
        Ok(text.to_owned())
    }
    fn grow(&self, _options: &Value) -> Option<usize> {
        if !self.growable || !self.moves.lock().unwrap().is_empty() {
            return None;
        }
        let mut seated = self.seated.lock().unwrap();
        seated.push(true);
        Some(seated.len() - 1)
    }
    fn model_seats(&self) -> usize {
        self.seated.lock().unwrap().len().max(2)
    }
    fn join(&self, already: Option<usize>, options: &Value) -> Option<usize> {
        let mut seated = self.seated.lock().unwrap();
        self.names.lock().unwrap().push(options.get("name").and_then(Value::as_str).map(str::to_owned));
        if let Some(seat) = already {
            return Some(seat);
        }
        let free = seated.iter().position(|s| !s)?;
        seated[free] = true;
        Some(free)
    }
}

struct Client {
    addr: String,
    session: Option<String>,
    id: u64,
}

impl Client {
    fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let body = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params}).to_string();
        let (status, text, session) = http::post_json_session(&self.addr, "/mcp", &body, self.session.as_deref()).unwrap();
        assert_eq!(status, 200, "{text}");
        if method == "initialize" {
            self.session = session;
        }
        serde_json::from_str(&text).unwrap()
    }
    fn text(&mut self, tool: &str, arguments: Value) -> String {
        let reply = self.rpc("tools/call", json!({"name": tool, "arguments": arguments}));
        reply["result"]["content"][0]["text"].as_str().unwrap().to_owned()
    }
}

fn hello() -> Value {
    json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}})
}

#[test]
fn two_sessions_sit_at_two_seats() {
    let two = Arc::new(Two::default());
    let hub = Hub::new(vec![two.clone()], Vec::new(), Skills { tools: "", study: "" });
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let mut a = Client { addr: server.addr.to_string(), session: None, id: 0 };
    let mut b = Client { addr: server.addr.to_string(), session: None, id: 0 };
    a.rpc("initialize", hello());
    b.rpc("initialize", hello());
    assert!(a.session.is_some() && b.session.is_some() && a.session != b.session, "each client its own session");
    assert!(a.text("game_open", json!({"game": "two"})).contains("Started"));
    let joined = b.text("game_open", json!({"game": "two"}));
    assert!(joined.contains("seat 1"), "the second sits down without restarting: {joined}");
    assert!(a.text("game_state", json!({})).contains("seat 0"));
    assert!(b.text("game_state", json!({})).contains("seat 1"));
    b.text("game_move", json!({"move": "x"}));
    a.text("game_move", json!({"move": "y"}));
    assert_eq!(*two.moves.lock().unwrap(), vec![(1, "x".to_owned()), (0, "y".to_owned())]);
}

#[test]
fn a_client_without_a_session_still_plays() {
    let two = Arc::new(Two::default());
    let hub = Hub::new(vec![two.clone()], Vec::new(), Skills { tools: "", study: "" });
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let mut old = Client { addr: server.addr.to_string(), session: None, id: 0 };
    assert!(old.text("game_open", json!({"game": "two"})).contains("Started"));
    assert!(old.text("game_state", json!({})).contains("seat 0"));
    old.text("game_move", json!({"move": "z"}));
    assert_eq!(*two.moves.lock().unwrap(), vec![(0, "z".to_owned())]);
}

fn tables() -> (Arc<Two>, String) {
    let two = Arc::new(Two::default());
    let hub = Hub::new(vec![two.clone()], Vec::new(), Skills { tools: "", study: "" });
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let addr = server.addr.to_string();
    std::mem::forget(server);
    (two, addr)
}

#[test]
fn game_open_says_how_many_players() {
    let (_two, addr) = tables();
    let mut a = Client { addr, session: None, id: 0 };
    let tools = a.rpc("tools/list", json!({}));
    let open = tools["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "game_open").unwrap().clone();
    assert_eq!(open["inputSchema"]["properties"]["players"]["type"], "integer", "{open}");
}

#[test]
fn each_session_keeps_its_own_name() {
    let (two, addr) = tables();
    let mut a = Client { addr: addr.clone(), session: None, id: 0 };
    let mut b = Client { addr, session: None, id: 0 };
    a.rpc("initialize", hello());
    b.rpc("initialize", hello());
    a.text("game_open", json!({"game": "two", "name": "Gemini"}));
    b.text("game_open", json!({"game": "two"}));
    assert_eq!(*two.names.lock().unwrap(), vec![Some("Gemini".to_owned()), None], "the second model does not take the first one's name");
}

#[test]
fn a_full_table_in_play_is_not_restarted_by_a_newcomer() {
    let (two, addr) = tables();
    let mut a = Client { addr: addr.clone(), session: None, id: 0 };
    let mut b = Client { addr: addr.clone(), session: None, id: 0 };
    let mut c = Client { addr, session: None, id: 0 };
    for client in [&mut a, &mut b, &mut c] {
        client.rpc("initialize", hello());
    }
    a.text("game_open", json!({"game": "two"}));
    b.text("game_open", json!({"game": "two"}));
    let refused = c.text("game_open", json!({"game": "two"}));
    assert!(refused.contains("Every seat"), "{refused}");
    assert_eq!(*two.starts.lock().unwrap(), 1, "the table plays on");
}

#[test]
fn after_a_new_deal_the_old_sessions_must_sit_down_again() {
    let (two, addr) = tables();
    let mut a = Client { addr: addr.clone(), session: None, id: 0 };
    let mut b = Client { addr: addr.clone(), session: None, id: 0 };
    let mut c = Client { addr, session: None, id: 0 };
    for client in [&mut a, &mut b, &mut c] {
        client.rpc("initialize", hello());
    }
    a.text("game_open", json!({"game": "two"}));
    b.text("game_open", json!({"game": "two"}));
    *two.over.lock().unwrap() = true;
    c.text("game_open", json!({"game": "two"}));
    assert_eq!(*two.starts.lock().unwrap(), 2, "a finished table deals anew");
    let told = a.text("game_state", json!({}));
    assert!(told.contains("game_open"), "a's old seat is gone: it must sit down again: {told}");
    assert!(c.text("game_state", json!({})).contains("seat 0"));
}

/// A game for two: the model across and the person, with a seat for the person.
#[derive(Default)]
struct Pair {
    moves: Mutex<Vec<(&'static str, String)>>,
    you: Mutex<bool>,
    starts: Mutex<u32>,
}

impl LiveGame for Pair {
    fn info(&self) -> GameInfo {
        GameInfo { id: "pair", title: "Pair", about: "A game for two.", ready: true }
    }
    fn help(&self) -> &'static str {
        "help"
    }
    fn state(&self) -> String {
        "The model's side.".to_owned()
    }
    fn picture(&self, _size: u32) -> (String, Vec<u8>) {
        (String::new(), Vec::new())
    }
    fn start(&self, _options: &Value) -> Result<String, String> {
        *self.starts.lock().unwrap() += 1;
        Ok("Started".to_owned())
    }
    fn play(&self, text: &str, _reason: Option<&str>) -> Result<String, String> {
        self.moves.lock().unwrap().push(("model", text.to_owned()));
        Ok(text.to_owned())
    }
    fn wait(&self, _timeout: Duration) -> bool {
        true
    }
    fn actions(&self) -> Vec<Action> {
        Vec::new()
    }
    fn act(&self, _action: &str) -> Result<String, String> {
        Err("none".to_owned())
    }
    fn record(&self) -> Value {
        json!({"status": "in progress"})
    }
    fn save(&self) -> Result<PathBuf, String> {
        Err("no".to_owned())
    }
    fn store(&self) -> Option<Store> {
        None
    }
    fn model_name(&self) -> String {
        "Claude".to_owned()
    }
    fn seen(&self, _introduced: Option<(&str, &str)>) {}
    fn has_your_seat(&self) -> bool {
        true
    }
    fn your_state(&self) -> String {
        "The person's side.".to_owned()
    }
    fn your_play(&self, text: &str, _reason: Option<&str>) -> Result<String, String> {
        self.moves.lock().unwrap().push(("for you", text.to_owned()));
        Ok(text.to_owned())
    }
    fn your_seen(&self, _introduced: Option<(&str, &str)>, _name: Option<&str>) {
        *self.you.lock().unwrap() = true;
    }
    fn your_leave(&self) {
        *self.you.lock().unwrap() = false;
    }
}

fn pair_table() -> (Arc<Pair>, String) {
    let pair = Arc::new(Pair::default());
    let hub = Hub::new(vec![pair.clone()], Vec::new(), Skills { tools: "", study: "" });
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let addr = server.addr.to_string();
    std::mem::forget(server);
    (pair, addr)
}

#[test]
fn a_second_model_at_a_game_for_two_plays_for_the_person() {
    let (pair, addr) = pair_table();
    let mut a = Client { addr: addr.clone(), session: None, id: 0 };
    let mut b = Client { addr, session: None, id: 0 };
    a.rpc("initialize", hello());
    b.rpc("initialize", hello());
    a.text("game_open", json!({"game": "pair"}));
    let sat = b.text("game_open", json!({"game": "pair"}));
    assert!(sat.contains("person's seat"), "it sits for the person: {sat}");
    assert_eq!(*pair.starts.lock().unwrap(), 1, "nothing was dealt anew");
    assert!(*pair.you.lock().unwrap());
    assert!(b.text("game_state", json!({})).contains("The person's side"));
    assert!(a.text("game_state", json!({})).contains("The model's side"));
    b.text("game_move", json!({"move": "e4"}));
    a.text("game_move", json!({"move": "e5"}));
    assert_eq!(*pair.moves.lock().unwrap(), vec![("for you", "e4".to_owned()), ("model", "e5".to_owned())]);
}

#[test]
fn a_model_asked_to_sit_for_the_person_does() {
    let (pair, addr) = pair_table();
    let mut a = Client { addr, session: None, id: 0 };
    a.rpc("initialize", hello());
    let sat = a.text("game_open", json!({"game": "pair", "seat": "for_you"}));
    assert!(sat.contains("person's seat"), "{sat}");
    assert!(*pair.you.lock().unwrap());
    assert_eq!(*pair.starts.lock().unwrap(), 0, "it sits down; it deals nothing");
}

#[test]
fn a_new_model_adds_a_seat_before_play() {
    let two = Arc::new(Two { growable: true, ..Two::default() });
    let hub = Hub::new(vec![two.clone()], Vec::new(), Skills { tools: "", study: "" });
    let server = http::serve(Arc::new(HubHost::new(hub)), 0).unwrap();
    let addr = server.addr.to_string();
    std::mem::forget(server);
    let mut a = Client { addr: addr.clone(), session: None, id: 0 };
    let mut b = Client { addr: addr.clone(), session: None, id: 0 };
    let mut c = Client { addr, session: None, id: 0 };
    for client in [&mut a, &mut b, &mut c] {
        client.rpc("initialize", hello());
    }
    a.text("game_open", json!({"game": "two"}));
    b.text("game_open", json!({"game": "two"}));
    let sat = c.text("game_open", json!({"game": "two"}));
    assert!(sat.contains("seat 2"), "a third seat was added for it: {sat}");
    assert_eq!(*two.starts.lock().unwrap(), 1);
}

#[test]
fn a_client_with_no_session_still_finds_the_persons_seat() {
    // A model that calls the tools with plain posts, no initialize and no session id, opens a
    // game for two where a model already sits: it plays for the person, apart from that model.
    let (pair, addr) = pair_table();
    let mut a = Client { addr: addr.clone(), session: None, id: 0 };
    let mut plain = Client { addr, session: None, id: 0 };
    a.rpc("initialize", hello());
    a.text("game_open", json!({"game": "pair"}));
    let sat = plain.text("game_open", json!({"game": "pair"}));
    assert!(sat.contains("person's seat"), "{sat}");
    assert_eq!(*pair.starts.lock().unwrap(), 1, "nothing was dealt anew");
    assert!(plain.text("game_state", json!({})).contains("The person's side"));
    assert!(a.text("game_state", json!({})).contains("The model's side"));
    plain.text("game_move", json!({"move": "e4"}));
    a.text("game_move", json!({"move": "e5"}));
    assert_eq!(*pair.moves.lock().unwrap(), vec![("for you", "e4".to_owned()), ("model", "e5".to_owned())]);
}

#[test]
fn a_plain_client_first_and_a_session_second_still_split() {
    let (pair, addr) = pair_table();
    let mut plain = Client { addr: addr.clone(), session: None, id: 0 };
    let mut b = Client { addr, session: None, id: 0 };
    plain.text("game_open", json!({"game": "pair"}));
    b.rpc("initialize", hello());
    let sat = b.text("game_open", json!({"game": "pair"}));
    assert!(sat.contains("person's seat"), "{sat}");
    assert_eq!(*pair.starts.lock().unwrap(), 1);
}
