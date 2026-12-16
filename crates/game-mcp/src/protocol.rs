//! The protocol itself, with no transport: one JSON-RPC message in, at most one out.

use serde_json::{Value, json};

use crate::{CallError, Host};

/// The revisions of the protocol this server speaks, newest first. The parts it uses
/// (initialize, ping, tools) are the same in all of them.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;

fn error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

fn result(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// Handles the text of one HTTP body or one stdio line: a message, or a batch of them.
/// `None` means there is nothing to send back (notifications only).
pub fn handle_text(host: &dyn Host, text: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(batch)) => {
            if batch.is_empty() {
                return Some(error(Value::Null, INVALID_REQUEST, "empty batch"));
            }
            let replies: Vec<Value> = batch
                .into_iter()
                .filter_map(|message| handle_message(host, message))
                .collect();
            (!replies.is_empty()).then_some(Value::Array(replies))
        }
        Ok(message) => handle_message(host, message),
        Err(e) => Some(error(Value::Null, PARSE_ERROR, format!("parse error: {e}"))),
    }
}

/// Handles one message. A request gets a response; a notification, or a response the client
/// sent us, gets nothing.
pub fn handle_message(host: &dyn Host, message: Value) -> Option<Value> {
    let Some(object) = message.as_object() else {
        return Some(error(Value::Null, INVALID_REQUEST, "a message must be an object"));
    };
    let id = object.get("id").cloned();
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        // A response to something we never asked: nothing to say. Anything else is malformed.
        return if object.contains_key("result") || object.contains_key("error") {
            None
        } else {
            Some(error(id.unwrap_or(Value::Null), INVALID_REQUEST, "no method"))
        };
    };
    host.client_seen();
    let params = object.get("params").cloned().unwrap_or(Value::Null);
    let Some(id) = id else {
        // Notifications (initialized, cancelled, ...): nothing to answer.
        return None;
    };
    Some(match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let version = asked
                .filter(|v| PROTOCOL_VERSIONS.contains(v))
                .unwrap_or(PROTOCOL_VERSIONS[0]);
            let client = params.get("clientInfo");
            let field = |key: &str| {
                client
                    .and_then(|c| c.get(key))
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
            };
            host.client_connected(field("name"), field("version"));
            let info = host.info();
            result(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": info.name, "title": info.title, "version": info.version},
                    "instructions": info.instructions,
                }),
            )
        }
        "ping" => result(id, json!({})),
        "tools/list" => {
            let tools: Vec<Value> = host
                .tools()
                .into_iter()
                .map(|tool| {
                    json!({
                        "name": tool.name,
                        "title": tool.title,
                        "description": tool.description,
                        "inputSchema": tool.input_schema,
                        "annotations": {
                            "title": tool.title,
                            "readOnlyHint": tool.read_only,
                            "destructiveHint": false,
                            "openWorldHint": false,
                        },
                    })
                })
                .collect();
            result(id, json!({"tools": tools}))
        }
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(error(id, INVALID_PARAMS, "tools/call needs a tool name"));
            };
            let empty = json!({});
            let arguments = match params.get("arguments") {
                None | Some(Value::Null) => &empty,
                Some(arguments) if arguments.is_object() => arguments,
                Some(_) => return Some(error(id, INVALID_PARAMS, "arguments must be an object")),
            };
            match host.call(name, arguments) {
                Ok(output) => {
                    let mut content = vec![json!({"type": "text", "text": output.text})];
                    if let Some(picture) = &output.picture {
                        content.push(json!({
                            "type": "image",
                            "data": crate::base64(&picture.bytes),
                            "mimeType": picture.mime,
                        }));
                    }
                    result(id, json!({"content": content, "isError": output.is_error}))
                }
                Err(CallError::UnknownTool) => {
                    error(id, INVALID_PARAMS, format!("unknown tool: {name}"))
                }
                Err(CallError::BadArguments(why)) => error(id, INVALID_PARAMS, why),
            }
        }
        // Not offered, but some clients ask anyway: an empty list is kinder than an error.
        "resources/list" => result(id, json!({"resources": []})),
        "resources/templates/list" => result(id, json!({"resourceTemplates": []})),
        "prompts/list" => result(id, json!({"prompts": []})),
        other => error(id, METHOD_NOT_FOUND, format!("method not found: {other}")),
    })
}
