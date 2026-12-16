//! The Streamable HTTP transport, on loopback only: a small HTTP/1.1 server written on
//! `std::net`, and the one-request client the stdio bridge uses to reach it.
//!
//! The server answers every POST with a single JSON body (it opens no event streams), which
//! the protocol allows: a GET for a stream gets 405. It listens on 127.0.0.1 and refuses
//! requests that carry an `Origin` from elsewhere, so a web page cannot reach the game.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;

use crate::Host;
use crate::protocol::handle_text;

const MAX_HEAD: usize = 64 * 1024;
const MAX_BODY: usize = 4 * 1024 * 1024;

/// A running server. It lives as long as the process: there is no stop.
#[derive(Clone, Debug)]
pub struct Server {
    pub addr: SocketAddr,
}

impl Server {
    /// The URL an MCP client connects to.
    pub fn url(&self) -> String {
        format!("http://{}/mcp", self.addr)
    }
}

/// Starts serving `host` on 127.0.0.1 at `port` (0 picks a free one). Each connection gets
/// its own thread, so a tool that waits for the person's move holds up nobody else.
pub fn serve(host: Arc<dyn Host>, port: u16) -> io::Result<Server> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let addr = listener.local_addr()?;
    std::thread::Builder::new()
        .name("mcp-http".to_owned())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let host = host.clone();
                let _ = std::thread::Builder::new()
                    .name("mcp-conn".to_owned())
                    .spawn(move || {
                        let _ = connection(host.as_ref(), stream);
                    });
            }
        })?;
    Ok(Server { addr })
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

fn bad_data(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_owned())
}

/// Reads one request, or `None` when the client closed the connection between requests.
fn read_request(reader: &mut BufReader<TcpStream>) -> io::Result<Option<Request>> {
    let mut line = String::new();
    // Blank lines before a request line are allowed.
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        if !line.trim().is_empty() {
            break;
        }
    }
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Err(bad_data("bad request line"));
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (method, path, query) = (method.to_owned(), path.to_owned(), query.to_owned());

    let mut headers = Vec::new();
    let mut head_size = line.len();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err(bad_data("headers cut short"));
        }
        head_size += line.len();
        if head_size > MAX_HEAD {
            return Err(bad_data("headers too large"));
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            headers.push((key.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let mut request = Request {
        method,
        path,
        query,
        headers,
        body: Vec::new(),
    };
    let chunked = request
        .header("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    if chunked {
        loop {
            line.clear();
            reader.read_line(&mut line)?;
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or(""), 16)
                .map_err(|_| bad_data("bad chunk size"))?;
            if request.body.len() + size > MAX_BODY {
                return Err(bad_data("body too large"));
            }
            if size == 0 {
                // Trailers, then the blank line.
                loop {
                    line.clear();
                    if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
                        break;
                    }
                }
                break;
            }
            let start = request.body.len();
            request.body.resize(start + size, 0);
            reader.read_exact(&mut request.body[start..])?;
            line.clear();
            reader.read_line(&mut line)?;
        }
    } else if let Some(length) = request.header("content-length") {
        let length: usize = length.parse().map_err(|_| bad_data("bad content-length"))?;
        if length > MAX_BODY {
            return Err(bad_data("body too large"));
        }
        request.body.resize(length, 0);
        reader.read_exact(&mut request.body)?;
    }
    Ok(Some(request))
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    }
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    extra: &str,
    body: &[u8],
    keep_alive: bool,
) -> io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Length: {}\r\nConnection: {}\r\n{extra}",
        reason(status),
        body.len(),
        if keep_alive { "keep-alive" } else { "close" },
    );
    if !body.is_empty() || status == 200 {
        head.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// Whether an `Origin` header names this machine. Requests without one (every MCP client
/// that is not a browser) pass; a page on another site does not.
fn local_origin(origin: &str) -> bool {
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .unwrap_or(origin);
    let host = rest.split('/').next().unwrap_or("");
    let host = if let Some(end) = host.strip_prefix('[').and_then(|h| h.find(']')) {
        &host[..end + 2]
    } else {
        host.split(':').next().unwrap_or("")
    };
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

fn connection(host: &dyn Host, stream: TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    // No read timeout: a client may keep a connection open between moves for as long as a
    // person thinks, and a closed idle connection would fail its next request.
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        let request = match read_request(&mut reader) {
            Ok(Some(request)) => request,
            Ok(None) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                let body = e.to_string();
                return respond(&mut writer, 400, "text/plain", "", body.as_bytes(), false);
            }
            Err(e) => return Err(e),
        };
        let keep_alive = !request
            .header("connection")
            .is_some_and(|v| v.eq_ignore_ascii_case("close"));
        if request.header("origin").is_some_and(|o| !local_origin(o)) {
            respond(&mut writer, 403, "text/plain", "", b"origin not allowed", keep_alive)?;
            if keep_alive {
                continue;
            }
            return Ok(());
        }
        // The seat for the person answers at /mcp/you, a second host over the same games.
        let second = matches!(request.path.as_str(), "/mcp/you" | "/mcp/you/").then(|| host.second()).flatten();
        let is_mcp = second.is_some() || matches!(request.path.as_str(), "/mcp" | "/mcp/" | "/");
        match (request.method.as_str(), is_mcp) {
            ("POST", true) => {
                let text = String::from_utf8_lossy(&request.body);
                let answering: &dyn Host = second.as_deref().unwrap_or(host);
                // Each client gets a session at `initialize` and sends it back on every request,
                // so several models can sit at one table.
                let given = request.header("mcp-session-id").map(str::to_owned);
                let fresh = (given.is_none() && text.contains("\"initialize\"")).then(crate::client::fresh);
                let session = given.or_else(|| fresh.clone());
                let extra = fresh.as_ref().map(|id| format!("Mcp-Session-Id: {id}\r\n")).unwrap_or_default();
                match crate::client::with(session, || handle_text(answering, &text)) {
                    Some(reply) => respond(
                        &mut writer,
                        200,
                        "application/json",
                        &extra,
                        reply.to_string().as_bytes(),
                        keep_alive,
                    )?,
                    None => respond(&mut writer, 202, "", "", b"", keep_alive)?,
                }
            }
            // No event stream is offered, and there are no sessions to end.
            ("GET" | "DELETE", true) => respond(
                &mut writer,
                405,
                "text/plain",
                "Allow: POST\r\n",
                b"this server answers POST only",
                keep_alive,
            )?,
            ("OPTIONS", _) => respond(&mut writer, 204, "", "Allow: POST\r\n", b"", keep_alive)?,
            ("GET", false) => match host.http_get(&request.path, &request.query) {
                Some(reply) => respond(
                    &mut writer,
                    reply.status,
                    reply.content_type,
                    "",
                    &reply.body,
                    keep_alive,
                )?,
                None => respond(&mut writer, 404, "text/plain", "", b"not found", keep_alive)?,
            },
            _ => respond(&mut writer, 404, "text/plain", "", b"not found", keep_alive)?,
        }
        if !keep_alive {
            return Ok(());
        }
    }
}

/// Sends one JSON body to an MCP endpoint and returns the status and the body that came
/// back. One connection per call; no timeout on the answer, since a tool may wait for a
/// person. `addr` is "host:port".
pub fn post_json(addr: &str, path: &str, body: &str) -> io::Result<(u16, String)> {
    request("POST", addr, path, Some(body), None).map(|(status, body, _)| (status, body))
}

/// As `post_json`, sending `session` as `Mcp-Session-Id`; also returns the session the server
/// gave (at `initialize`).
pub fn post_json_session(addr: &str, path: &str, body: &str, session: Option<&str>) -> io::Result<(u16, String, Option<String>)> {
    request("POST", addr, path, Some(body), session)
}

/// A plain GET, for the app's own paths (health, debug).
pub fn get(addr: &str, path: &str) -> io::Result<(u16, String)> {
    request("GET", addr, path, None, None).map(|(status, body, _)| (status, body))
}

fn request(method: &str, addr: &str, path: &str, body: Option<&str>, session: Option<&str>) -> io::Result<(u16, String, Option<String>)> {
    let mut stream = TcpStream::connect(addr)?;
    stream.set_nodelay(true)?;
    let body = body.unwrap_or("");
    let session_line = session.map(|s| format!("Mcp-Session-Id: {s}\r\n")).unwrap_or_default();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\n{session_line}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let status: u16 = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| bad_data("bad status line"))?;
    let mut length: Option<usize> = None;
    let mut given: Option<String> = None;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            if key.trim().eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().ok();
            } else if key.trim().eq_ignore_ascii_case("mcp-session-id") {
                given = Some(value.trim().to_owned());
            }
        }
    }
    let mut bytes = Vec::new();
    match length {
        Some(length) => {
            bytes.resize(length, 0);
            reader.read_exact(&mut bytes)?;
        }
        None => {
            reader.read_to_end(&mut bytes)?;
        }
    }
    Ok((status, String::from_utf8_lossy(&bytes).into_owned(), given))
}
