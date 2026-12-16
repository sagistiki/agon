//! The protocol and both transports, against a host that counts.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use game_mcp::protocol::{handle_text, PROTOCOL_VERSIONS};
use game_mcp::{CallError, Host, HttpReply, ServerInfo, Tool, ToolOutput, http, require_str};
use serde_json::{Value, json};

#[derive(Default)]
struct Counter {
    count: AtomicU32,
    seen: AtomicU32,
}

impl Host for Counter {
    fn info(&self) -> ServerInfo {
        ServerInfo {
            name: "counter".into(),
            title: "Counter".into(),
            version: "1.0.0".into(),
            instructions: "Call add.".into(),
        }
    }

    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "add",
            title: "Add",
            description: "Adds to the count.",
            input_schema: json!({"type": "object", "properties": {"by": {"type": "string"}}, "required": ["by"]}),
            read_only: false,
        }]
    }

    fn call(&self, name: &str, arguments: &Value) -> Result<ToolOutput, CallError> {
        if name != "add" {
            return Err(CallError::UnknownTool);
        }
        let by = require_str(arguments, "by")?;
        match by.parse::<u32>() {
            Ok(by) => Ok(ToolOutput::ok(format!(
                "count is {}",
                self.count.fetch_add(by, Ordering::SeqCst) + by
            ))),
            Err(_) => Ok(ToolOutput::error(format!("'{by}' is not a number"))),
        }
    }

    fn client_seen(&self) {
        self.seen.fetch_add(1, Ordering::SeqCst);
    }

    fn http_get(&self, path: &str, _query: &str) -> Option<HttpReply> {
        (path == "/health").then(|| HttpReply {
            status: 200,
            content_type: "text/plain",
            body: b"up".to_vec(),
        })
    }
}

fn ask(host: &Counter, message: Value) -> Option<Value> {
    handle_text(host, &message.to_string())
}

#[test]
fn initialize_negotiates_the_version() {
    let host = Counter::default();
    let reply = ask(&host, json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}}))
    .unwrap();
    assert_eq!(reply["id"], 1);
    assert_eq!(reply["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(reply["result"]["serverInfo"]["name"], "counter");
    assert_eq!(reply["result"]["capabilities"]["tools"]["listChanged"], false);
    assert_eq!(reply["result"]["instructions"], "Call add.");
    // A version we do not know: we answer with our newest.
    let reply = ask(&host, json!({"jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {"protocolVersion": "1999-01-01"}})).unwrap();
    assert_eq!(reply["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
    assert_eq!(reply["id"], "a");
}

#[test]
fn tools_list_and_call() {
    let host = Counter::default();
    let reply = ask(&host, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
    let tool = &reply["result"]["tools"][0];
    assert_eq!(tool["name"], "add");
    assert_eq!(tool["inputSchema"]["type"], "object");
    assert_eq!(tool["annotations"]["readOnlyHint"], false);

    let call = |arguments: Value| {
        ask(&host, json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "add", "arguments": arguments}})).unwrap()
    };
    let reply = call(json!({"by": "2"}));
    assert_eq!(reply["result"]["content"][0]["text"], "count is 2");
    assert_eq!(reply["result"]["isError"], false);
    // A tool that fails answers with isError, not a protocol error.
    let reply = call(json!({"by": "two"}));
    assert_eq!(reply["result"]["isError"], true);
    // Arguments that do not fit, and a tool that is not there, are protocol errors.
    assert_eq!(call(json!({}))["error"]["code"], -32602);
    let reply = ask(&host, json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "nope"}})).unwrap();
    assert_eq!(reply["error"]["code"], -32602);
}

#[test]
fn base64_and_pictures() {
    for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
        assert_eq!(game_mcp::base64(plain.as_bytes()), coded);
    }
    struct Shows;
    impl Host for Shows {
        fn info(&self) -> ServerInfo {
            Counter::default().info()
        }
        fn tools(&self) -> Vec<Tool> {
            Vec::new()
        }
        fn call(&self, _: &str, _: &Value) -> Result<ToolOutput, CallError> {
            Ok(ToolOutput::png("The board.", vec![1, 2, 3]))
        }
    }
    let reply = handle_text(&Shows, r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"x"}}"#).unwrap();
    let content = reply["result"]["content"].as_array().unwrap();
    assert_eq!(content[0]["text"], "The board.");
    assert_eq!(content[1], json!({"type": "image", "data": "AQID", "mimeType": "image/png"}));
}

#[test]
fn notifications_and_errors() {
    let host = Counter::default();
    assert_eq!(ask(&host, json!({"jsonrpc": "2.0", "method": "notifications/initialized"})), None);
    assert_eq!(ask(&host, json!({"jsonrpc": "2.0", "id": 9, "result": {}})), None);
    assert_eq!(ask(&host, json!({"jsonrpc": "2.0", "id": 5, "method": "ping"})).unwrap()["result"], json!({}));
    assert_eq!(ask(&host, json!({"jsonrpc": "2.0", "id": 6, "method": "nope"})).unwrap()["error"]["code"], -32601);
    assert_eq!(handle_text(&host, "{not json").unwrap()["error"]["code"], -32700);
    assert_eq!(handle_text(&host, "[]").unwrap()["error"]["code"], -32600);
    // A batch: one request and one notification give one reply.
    let batch = json!([{"jsonrpc": "2.0", "id": 7, "method": "ping"}, {"jsonrpc": "2.0", "method": "notifications/initialized"}]);
    let reply = handle_text(&host, &batch.to_string()).unwrap();
    assert_eq!(reply.as_array().unwrap().len(), 1);
    assert!(host.seen.load(Ordering::SeqCst) >= 4);
}

#[test]
fn over_http() {
    let server = http::serve(Arc::new(Counter::default()), 0).unwrap();
    let addr = server.addr.to_string();
    assert!(server.url().ends_with("/mcp"));

    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "add", "arguments": {"by": "5"}}}).to_string();
    let (status, text) = http::post_json(&addr, "/mcp", &body).unwrap();
    assert_eq!(status, 200);
    let reply: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reply["result"]["content"][0]["text"], "count is 5");

    // A notification is accepted with no body.
    let (status, text) = http::post_json(&addr, "/mcp", r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).unwrap();
    assert_eq!((status, text.as_str()), (202, ""));

    // No event stream on GET; the app's own page elsewhere; nothing at other paths.
    assert_eq!(http::get(&addr, "/mcp").unwrap().0, 405);
    assert_eq!(http::get(&addr, "/health").unwrap(), (200, "up".to_owned()));
    assert_eq!(http::get(&addr, "/other").unwrap().0, 404);

    // Two requests on one connection, the second chunked, then a page from another site.
    let mut stream = TcpStream::connect(&addr).unwrap();
    let ping = r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#;
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{ping}", ping.len()).unwrap();
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{ping}\r\n0\r\n\r\n", ping.len()).unwrap();
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: x\r\nOrigin: https://evil.example\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{ping}", ping.len()).unwrap();
    let mut all = String::new();
    stream.read_to_string(&mut all).unwrap();
    assert_eq!(all.matches("HTTP/1.1 200 OK").count(), 2, "{all}");
    assert_eq!(all.matches(r#""result":{}"#).count(), 2, "{all}");
    assert!(all.contains("HTTP/1.1 403 Forbidden"), "{all}");

    // The same origin check lets this machine's own pages through.
    let mut stream = TcpStream::connect(&addr).unwrap();
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: x\r\nOrigin: http://localhost:3000\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{ping}", ping.len()).unwrap();
    let mut all = String::new();
    stream.read_to_string(&mut all).unwrap();
    assert!(all.starts_with("HTTP/1.1 200 OK"), "{all}");
}
