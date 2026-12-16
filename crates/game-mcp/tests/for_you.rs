//! The seat for the person, at the hub: it never stays stuck on a game it left, each model
//! reads only its own reasons while a game is in play, nothing written mid-game hands a model
//! the other side's hidden things, a move after the person took the seat back is refused, and
//! with no model across the model for the person is told so.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use game_mcp::hub::{Action, GameInfo, Hub, HubHost, LiveGame, Skills};
use game_mcp::http;
use game_mcp::records::Store;
use game_mcp::seat::{self, ForYou};
use serde_json::{Value, json};

/// A game of turns: the model across moves, then the seat for the person, and so on.
struct Duo {
    id: &'static str,
    /// Whether its record is closed while it is in play (as sea battle's is).
    closed_records: bool,
    inner: Mutex<DuoState>,
}

#[derive(Default)]
struct DuoState {
    moves: Vec<(&'static str, String, Option<String>)>,
    you: Option<ForYou>,
    person_turn: bool,
    over: bool,
    saved: bool,
}

impl Duo {
    fn new(id: &'static str, closed_records: bool) -> Arc<Duo> {
        Arc::new(Duo { id, closed_records, inner: Mutex::new(DuoState::default()) })
    }

    fn you(&self) -> bool {
        self.inner.lock().unwrap().you.is_some()
    }
}

impl LiveGame for Duo {
    fn info(&self) -> GameInfo {
        GameInfo { id: self.id, title: self.id, about: "A test game.", ready: true }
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
        let mut s = self.inner.lock().unwrap();
        s.moves.clear();
        s.person_turn = false;
        s.over = false;
        Ok("Started".to_owned())
    }
    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let mut s = self.inner.lock().unwrap();
        s.moves.push(("model", text.to_owned(), reason.map(str::to_owned)));
        s.person_turn = true;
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
        let s = self.inner.lock().unwrap();
        let moves: Vec<Value> = s.moves.iter().map(|(by, m, r)| json!({"by": by, "move": m, "reason": r})).collect();
        json!({"status": if s.over { "finished" } else { "in progress" }, "moves": moves})
    }
    fn save(&self) -> Result<PathBuf, String> {
        self.inner.lock().unwrap().saved = true;
        Err("no store here".to_owned())
    }
    fn store(&self) -> Option<Store> {
        Some(Store::new(std::env::temp_dir().join("agon-for-you-test")))
    }
    fn model_name(&self) -> String {
        "Claude".to_owned()
    }
    fn seen(&self, _introduced: Option<(&str, &str)>) {}
    fn record_while_playing(&self) -> bool {
        !self.closed_records
    }
    fn has_your_seat(&self) -> bool {
        true
    }
    fn your_state(&self) -> String {
        "The person's side.".to_owned()
    }
    fn your_play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let mut s = self.inner.lock().unwrap();
        s.moves.push(("model for you", text.to_owned(), reason.map(str::to_owned)));
        s.person_turn = false;
        Ok(text.to_owned())
    }
    fn your_wait(&self, _timeout: Duration) -> bool {
        self.inner.lock().unwrap().person_turn
    }
    fn your_seen(&self, introduced: Option<(&str, &str)>, name: Option<&str>) {
        seat::seen(&mut self.inner.lock().unwrap().you, introduced, name);
    }
    fn your_leave(&self) {
        self.inner.lock().unwrap().you = None;
    }
}

struct Client {
    addr: String,
    path: &'static str,
    id: u64,
}

impl Client {
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        self.id += 1;
        let body = json!({"jsonrpc": "2.0", "id": self.id, "method": "tools/call", "params": {"name": tool, "arguments": arguments}}).to_string();
        let (status, text) = http::post_json(&self.addr, self.path, &body).unwrap();
        assert_eq!(status, 200, "{text}");
        let reply: Value = serde_json::from_str(&text).unwrap();
        (reply["result"]["content"][0]["text"].as_str().unwrap_or("").to_owned(), reply["result"]["isError"].as_bool().unwrap_or(false))
    }
}

fn table(games: Vec<Arc<dyn LiveGame>>) -> (Hub, Client, Client) {
    let hub = Hub::new(games, Vec::new(), Skills { tools: "", study: "" });
    let server = http::serve(Arc::new(HubHost::new(hub.clone())), 0).unwrap();
    let addr = server.addr.to_string();
    std::mem::forget(server);
    (hub, Client { addr: addr.clone(), path: "/mcp", id: 0 }, Client { addr, path: "/mcp/you", id: 0 })
}

#[test]
fn moving_to_another_game_frees_the_first() {
    let (a, b) = (Duo::new("a", false), Duo::new("b", false));
    let (_hub, _across, mut you) = table(vec![a.clone(), b.clone()]);
    you.call("game_open", json!({"game": "a"}));
    assert!(a.you(), "it sits at a");
    you.call("game_open", json!({"game": "b"}));
    assert!(b.you(), "it sits at b");
    assert!(!a.you(), "and a is the person's again");
}

#[test]
fn entering_a_game_from_the_menu_frees_its_seat_for_you() {
    let a = Duo::new("a", false);
    let (hub, _across, _you) = table(vec![a.clone()]);
    a.your_seen(Some(("left-over", "1")), None);
    hub.enter("a");
    assert!(!a.you(), "the person sits down themselves");
}

#[test]
fn a_call_after_the_seat_was_taken_back_seats_no_one() {
    let a = Duo::new("a", false);
    let (hub, _across, mut you) = table(vec![a.clone()]);
    you.call("game_open", json!({"game": "a"}));
    hub.unseat_you();
    assert!(!a.you());
    you.call("game_list", json!({}));
    assert!(!a.you(), "a later call from the same client does not sit it down again");
}

#[test]
fn each_seat_reads_only_its_own_reasons_while_the_game_is_in_play() {
    let a = Duo::new("a", false);
    let (_hub, mut across, mut you) = table(vec![a.clone()]);
    across.call("game_open", json!({"game": "a"}));
    across.call("game_move", json!({"move": "e4", "reason": "across-secret"}));
    you.call("game_open", json!({"game": "a"}));
    you.call("game_move", json!({"move": "e5", "reason": "for-you-secret"}));
    let (seen_across, _) = across.call("game_record", json!({}));
    assert!(seen_across.contains("across-secret") && !seen_across.contains("for-you-secret"), "{seen_across}");
    let (seen_you, _) = you.call("game_record", json!({}));
    assert!(seen_you.contains("for-you-secret") && !seen_you.contains("across-secret"), "{seen_you}");
    a.inner.lock().unwrap().over = true;
    let (after, _) = across.call("game_record", json!({}));
    assert!(after.contains("across-secret") && after.contains("for-you-secret"), "once over, everything: {after}");
}

#[test]
fn nothing_is_written_mid_game_when_the_record_is_closed() {
    let a = Duo::new("a", true);
    let (_hub, mut across, mut you) = table(vec![a.clone()]);
    across.call("game_open", json!({"game": "a"}));
    you.call("game_open", json!({"game": "a"}));
    let (text, is_error) = you.call("game_analysis", json!({"summary": "x"}));
    assert!(is_error, "{text}");
    let (text, is_error) = across.call("game_analysis", json!({"summary": "x"}));
    assert!(is_error, "{text}");
    assert!(!a.inner.lock().unwrap().saved, "no file was written while the game is in play");
}

#[test]
fn a_move_after_the_seat_was_taken_back_is_refused() {
    let a = Duo::new("a", false);
    let (hub, mut across, mut you) = table(vec![a.clone()]);
    hub.set_pace(Duration::from_millis(400));
    across.call("game_open", json!({"game": "a"}));
    you.call("game_open", json!({"game": "a"}));
    across.call("game_move", json!({"move": "e4"}));
    // The move for the person waits out the pace; the person takes the seat back meanwhile.
    let mover = std::thread::spawn(move || you.call("game_move", json!({"move": "e5"})));
    std::thread::sleep(Duration::from_millis(120));
    hub.unseat_you();
    let (text, is_error) = mover.join().unwrap();
    assert!(is_error && text.contains("took their seat back"), "{text}");
    assert_eq!(a.inner.lock().unwrap().moves.len(), 1, "no move was played for the person");
}

#[test]
fn with_no_model_across_the_seat_for_you_is_told() {
    let a = Duo::new("a", false);
    let (hub, _across, mut you) = table(vec![a.clone()]);
    hub.enter("a");
    let (opened, _) = you.call("game_open", json!({"game": "a"}));
    assert!(opened.contains("No model sits across"), "{opened}");
    let (state, _) = you.call("game_state", json!({}));
    assert!(state.contains("No model sits across"), "{state}");
    let (waited, _) = you.call("game_wait", json!({"timeout_seconds": 1}));
    assert!(waited.contains("No model sits across"), "{waited}");
}
