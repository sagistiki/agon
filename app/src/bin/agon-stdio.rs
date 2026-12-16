//! The stdio way in, for MCP clients that start a command (the Claude desktop app, most
//! local-model hosts). It holds no game of its own: tool calls go to Agon's window on
//! loopback, and the window is opened at the first call if it is not there.

use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use game_mcp::hub::HubHost;

fn window_is_up(addr: &str) -> bool {
    game_mcp::http::get(addr, "/health")
        .is_ok_and(|(status, body)| status == 200 && body.contains("agon"))
}

/// Opens the window (the `agon` program beside this one) and waits for its server.
fn open_window(addr: &str) {
    let Ok(me) = std::env::current_exe() else {
        return;
    };
    let window = me.with_file_name(if cfg!(windows) { "agon.exe" } else { "agon" });
    // Its output must not reach our stdout: that is the protocol's line.
    let started = Command::new(&window)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Err(e) = started {
        eprintln!("agon-stdio: could not start {}: {e}", window.display());
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline && !window_is_up(addr) {
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn main() -> std::io::Result<()> {
    let addr = format!("127.0.0.1:{}", game_mcp::hub::port());
    let check_addr = addr.clone();
    // Connecting and listing the tools is answered here; the window opens at the first call.
    let local = Arc::new(HubHost::new(agon::hub(&agon::Sessions::new(), false)));
    // One opener at a time, however many calls arrive together.
    let opening = Mutex::new(());
    game_mcp::stdio::bridge(&addr, "/mcp", local, move || {
        let _one = opening.lock().unwrap_or_else(|e| e.into_inner());
        if !window_is_up(&check_addr) {
            open_window(&check_addr);
        }
    })
}
