//! The stdio transport: one JSON-RPC message per line on stdin, replies on stdout.
//!
//! Two ways to use it. `serve` answers from a host in this process. `bridge` passes every
//! line to a server that speaks Streamable HTTP (the game's window, which holds the live
//! game) and writes back what it answers: for clients that only start a command.

use std::io::{self, BufRead, Write};
use std::sync::{Arc, Mutex};

use crate::Host;
use crate::http::post_json_session;
use crate::protocol::handle_text;

fn write_line(out: &Mutex<io::Stdout>, text: &str) {
    let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
    // One message per line, no line breaks inside it.
    let _ = writeln!(out, "{}", text.replace(['\n', '\r'], " "));
    let _ = out.flush();
}

/// Answers stdin from a host in this process until stdin closes. Each message runs on its
/// own thread, so a tool that waits does not hold up a ping.
pub fn serve(host: Arc<dyn Host>) -> io::Result<()> {
    let out = Arc::new(Mutex::new(io::stdout()));
    let mut workers = Vec::new();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let (host, out) = (host.clone(), out.clone());
        workers.push(std::thread::spawn(move || {
            if let Some(reply) = handle_text(host.as_ref(), &line) {
                write_line(&out, &reply.to_string());
            }
        }));
        workers.retain(|w| !w.is_finished());
    }
    for worker in workers {
        let _ = worker.join();
    }
    Ok(())
}

/// What a line asks for, read just far enough to route it.
fn method_of(line: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(line)
        .ok()?
        .get("method")?
        .as_str()
        .map(str::to_owned)
}

/// Passes tool calls from stdin to the MCP endpoint at `addr` (such as "127.0.0.1:7878") and
/// `path` ("/mcp"), until stdin closes.
///
/// Everything a client asks when it merely connects (`initialize`, `tools/list`, `ping`) is
/// answered here from `local`, a host of the same game with nothing live behind it: so a
/// client that lists this server at every start does not open the game's window each time.
/// The first `tools/call` runs `ensure_up` (the place to open the window), introduces the
/// client to the live server, and from then on calls go there. A call that cannot be
/// delivered is answered with a JSON-RPC error, so the client is told instead of left waiting.
pub fn bridge(
    addr: &str,
    path: &str,
    local: Arc<dyn Host>,
    ensure_up: impl Fn() + Send + Sync + 'static,
) -> io::Result<()> {
    let out = Arc::new(Mutex::new(io::stdout()));
    let ensure_up = Arc::new(ensure_up);
    // The client's `initialize`, kept to replay to the live server when it is first needed.
    let hello: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    // The session the live server gave this client, sent on every call after.
    let session: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let mut workers = Vec::new();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let method = method_of(&line);
        if method.as_deref() != Some("tools/call") {
            if method.as_deref() == Some("initialize") {
                *hello.lock().unwrap_or_else(|e| e.into_inner()) = Some(line.clone());
            }
            if let Some(reply) = handle_text(local.as_ref(), &line) {
                write_line(&out, &reply.to_string());
            }
            continue;
        }
        let (out, ensure_up, hello, session) = (out.clone(), ensure_up.clone(), hello.clone(), session.clone());
        let (addr, path) = (addr.to_owned(), path.to_owned());
        workers.push(std::thread::spawn(move || {
            ensure_up();
            let introduce = hello.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(introduce) = introduce
                && let Ok((_, _, Some(id))) = post_json_session(&addr, &path, &introduce, None)
            {
                *session.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
            }
            let id = session.lock().unwrap_or_else(|e| e.into_inner()).clone();
            match post_json_session(&addr, &path, &line, id.as_deref()).map(|(s, b, _)| (s, b)) {
                Ok((200, body)) if !body.trim().is_empty() => write_line(&out, &body),
                Ok(_) => {}
                Err(e) => {
                    let id = serde_json::from_str::<serde_json::Value>(&line)
                        .ok()
                        .and_then(|m| m.get("id").cloned());
                    if let Some(id) = id {
                        let reply = serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {"code": -32000, "message": format!("the game is not reachable at {addr}: {e}")},
                        });
                        write_line(&out, &reply.to_string());
                    }
                }
            }
        }));
        workers.retain(|w| !w.is_finished());
    }
    for worker in workers {
        let _ = worker.join();
    }
    Ok(())
}
