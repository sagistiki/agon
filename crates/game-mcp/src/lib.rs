//! A Model Context Protocol server, from scratch, sized for games a model plays against a
//! person. No SDK underneath: JSON-RPC 2.0 messages (`protocol`), carried over Streamable
//! HTTP on loopback (`http`) or over stdin and stdout (`stdio`).
//!
//! A game implements [`Host`]: it names itself, lists its tools, and answers calls. The same
//! host can be served over both transports at once, so a desktop app can hold the live game
//! and let any MCP client reach it.

pub mod client;
pub mod http;
pub mod hub;
pub mod protocol;
pub mod records;
pub mod seat;
pub mod stdio;

use serde_json::Value;

/// Who the server is, as `initialize` tells the client.
#[derive(Clone, Debug)]
pub struct ServerInfo {
    pub name: String,
    pub title: String,
    pub version: String,
    /// How to use the tools, in a few sentences: the client gives this to the model.
    pub instructions: String,
}

/// One tool the model may call.
#[derive(Clone, Debug)]
pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// A JSON Schema object for the arguments.
    pub input_schema: Value,
    /// The tool only reads: it changes nothing in the game.
    pub read_only: bool,
}

/// A picture a tool answers with, for models that read images.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// "image/png".
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

/// What a tool answered. A failed move is an answer too (`is_error`), so the model reads why.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolOutput {
    pub text: String,
    pub is_error: bool,
    /// Sent after the text as an image, when there is one.
    pub picture: Option<Picture>,
}

impl ToolOutput {
    pub fn ok(text: impl Into<String>) -> ToolOutput {
        ToolOutput {
            text: text.into(),
            is_error: false,
            picture: None,
        }
    }

    pub fn error(text: impl Into<String>) -> ToolOutput {
        ToolOutput {
            text: text.into(),
            is_error: true,
            picture: None,
        }
    }

    /// A line of words and a PNG: how a game shows its board to a model that sees.
    pub fn png(text: impl Into<String>, png: Vec<u8>) -> ToolOutput {
        ToolOutput {
            text: text.into(),
            is_error: false,
            picture: Some(Picture {
                mime: "image/png",
                bytes: png,
            }),
        }
    }
}

/// Bytes as base64, the way the protocol carries a picture.
pub fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = u32::from(chunk[0]) << 16
            | u32::from(*chunk.get(1).unwrap_or(&0)) << 8
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

/// A call the server could not even start: these become JSON-RPC errors.
#[derive(Clone, Debug, PartialEq)]
pub enum CallError {
    UnknownTool,
    /// The arguments do not fit the tool's schema; the words say how.
    BadArguments(String),
}

/// A reply to a plain HTTP request outside the protocol (a health page, a debug hook).
#[derive(Clone, Debug)]
pub struct HttpReply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

/// The game behind the server.
pub trait Host: Send + Sync + 'static {
    fn info(&self) -> ServerInfo;

    fn tools(&self) -> Vec<Tool>;

    /// Runs a tool. May block (a tool that waits for the person's move).
    fn call(&self, name: &str, arguments: &Value) -> Result<ToolOutput, CallError>;

    /// A client introduced itself (`initialize`): its name and version.
    fn client_connected(&self, _name: &str, _version: &str) {}

    /// Any protocol message arrived: the client is alive.
    fn client_seen(&self) {}

    /// Plain HTTP GETs under other paths, for the app's own use. `None` is a 404.
    fn http_get(&self, _path: &str, _query: &str) -> Option<HttpReply> {
        None
    }

    /// The host answering at `/mcp/you`: the seat for the person, where a second model plays
    /// in their place. `None`: there is no such seat.
    fn second(&self) -> Option<std::sync::Arc<dyn Host>> {
        None
    }
}

/// Reads a string argument, required or not.
pub fn arg_str<'a>(arguments: &'a Value, key: &str) -> Option<&'a str> {
    arguments.get(key).and_then(Value::as_str)
}

/// Reads a required string argument, or says which one is missing.
pub fn require_str<'a>(arguments: &'a Value, key: &str) -> Result<&'a str, CallError> {
    arg_str(arguments, key)
        .ok_or_else(|| CallError::BadArguments(format!("missing string argument '{key}'")))
}
