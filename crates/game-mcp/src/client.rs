//! Which client a request comes from: the session id the server gave it at `initialize`
//! (`Mcp-Session-Id`), set for the length of each request so the hub can tell several models
//! apart at one table.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

thread_local! {
    static CURRENT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The session of the request being answered, if the client has one.
pub fn current() -> Option<String> {
    CURRENT.with(|c| c.borrow().clone())
}

/// Answers a request as `session`.
pub fn with<R>(session: Option<String>, f: impl FnOnce() -> R) -> R {
    let before = CURRENT.with(|c| c.replace(session));
    let out = f();
    CURRENT.with(|c| *c.borrow_mut() = before);
    out
}

/// A new session id: random enough for one machine.
pub fn fresh() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut x = nanos ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(std::process::id()).rotate_left(32);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    format!("{x:016x}{n:04x}")
}
