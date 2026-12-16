//! How a model writes what it does in a Flash game: a few presses, clicks and waits in one move,
//! played in time by the window. Steps are separated by `;` or new lines:
//!
//! - `press Space` taps a key; `press Left+Up` taps keys together
//! - `hold Right 400` holds keys for 400 ms
//! - `down Shift` and `up Shift` press and let go separately
//! - `click 120 340` rests the pointer there a moment (menus that open on hover open), then
//!   clicks the left button, at a point of the stage (its own pixels)
//! - `hover 120 340` rests the pointer there, to see what opens under it
//! - `rightclick 120 340`, `move 120 340`, `drag 10 20 200 20 300` (from, to, in ms)
//! - `type hello` types text into the game
//! - `wait 250` lets the game run without touching it
//! - `settle` lets the game run until the screen stops changing (3 s at most; `settle 5000`)
//! - `note …` keeps a line in this game's notes, shown the next time it opens (no game time)
//!
//! And short, for speed: `Right` taps a key (as `press`), `Right 300` holds it, `500` waits,
//! `196,210` clicks there, and `x3` at the end of a step plays it three times (`Left x3`).

use std::time::Duration;

use egui::Key;

/// One move may play this long at most.
pub const LONGEST: Duration = Duration::from_secs(10);
/// A tap lasts this long, so the game sees the key down for a frame or two.
const TAP: Duration = Duration::from_millis(60);
const CLICK: Duration = Duration::from_millis(50);
/// The pointer rests this long before a click, as a hand does: menus that open on hover open.
const REST: Duration = Duration::from_millis(80);
/// A hover rests this long, so what opens under the pointer has opened.
const HOVER: Duration = Duration::from_millis(300);
/// How long `settle` waits at most, unless told.
pub const SETTLE: Duration = Duration::from_secs(3);

/// A point on the stage, in the stage's own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub x: f64,
    pub y: f64,
}

/// One thing the window does, at a time from the start of the move.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    KeyDown(Key),
    KeyUp(Key),
    MouseMove(At),
    MouseDown(At, bool),
    MouseUp(At, bool),
    Text(String),
}

/// A piece of a move: touches at set times, or running until the screen stops changing.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Timed { touches: Vec<(Duration, Touch)>, length: Duration },
    /// At most this long.
    Settle(Duration),
}

/// A move ready to play: its parts in order, and in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub parts: Vec<Part>,
    /// The longest it may take (every settle at its most).
    pub length: Duration,
    /// What the screen shows the person: "hold → 400 ms · press ↑".
    pub words: Vec<String>,
    /// Lines for the game's notes.
    pub notes: Vec<String>,
}

impl Script {
    /// The touches of the timed parts on one line of time, settles counted as nothing (tests).
    pub fn timeline(&self) -> Vec<(Duration, Touch)> {
        let mut out = Vec::new();
        let mut offset = Duration::ZERO;
        for part in &self.parts {
            if let Part::Timed { touches, length } = part {
                out.extend(touches.iter().map(|(t, touch)| (offset + *t, touch.clone())));
                offset += *length;
            }
        }
        out
    }

    /// The time of the timed parts together.
    pub fn timed(&self) -> Duration {
        self.parts.iter().map(|p| if let Part::Timed { length, .. } = p { *length } else { Duration::ZERO }).sum()
    }
}

/// A key by the name a model writes.
pub fn key_named(name: &str) -> Option<Key> {
    let lower = name.trim().to_ascii_lowercase();
    let key = match lower.as_str() {
        "left" | "arrowleft" => Key::ArrowLeft,
        "right" | "arrowright" => Key::ArrowRight,
        "up" | "arrowup" => Key::ArrowUp,
        "down" | "arrowdown" => Key::ArrowDown,
        "space" | "spacebar" => Key::Space,
        "enter" | "return" => Key::Enter,
        "escape" | "esc" => Key::Escape,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "shift" => Key::ShiftLeft,
        "ctrl" | "control" => Key::ControlLeft,
        "alt" | "option" => Key::AltLeft,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "minus" | "-" => Key::Minus,
        "plus" | "+" => Key::Plus,
        "equals" | "=" => Key::Equals,
        "comma" | "," => Key::Comma,
        "period" | "." => Key::Period,
        "slash" | "/" => Key::Slash,
        _ => {
            let mut chars = lower.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_lowercase() => Key::from_name(&c.to_ascii_uppercase().to_string())?,
                (Some(c), None) if c.is_ascii_digit() => Key::from_name(&c.to_string())?,
                _ if lower.starts_with('f') => {
                    let n: u8 = lower[1..].parse().ok()?;
                    if !(1..=12).contains(&n) {
                        return None;
                    }
                    Key::from_name(&format!("F{n}"))?
                }
                _ => return None,
            }
        }
    };
    Some(key)
}

/// A key as the person reads it on the screen.
pub fn key_word(key: Key) -> String {
    match key {
        Key::ArrowLeft => "←".into(),
        Key::ArrowRight => "→".into(),
        Key::ArrowUp => "↑".into(),
        Key::ArrowDown => "↓".into(),
        Key::ShiftLeft | Key::ShiftRight => "Shift".into(),
        Key::ControlLeft | Key::ControlRight => "Ctrl".into(),
        Key::AltLeft | Key::AltRight => "Alt".into(),
        other => other.name().to_owned(),
    }
}

fn keys(text: &str) -> Result<Vec<Key>, String> {
    let keys: Vec<Key> = text
        .split('+')
        .filter(|k| !k.trim().is_empty())
        .map(|k| key_named(k).ok_or_else(|| format!("'{}' is not a key this game knows (help: game_help flash)", k.trim())))
        .collect::<Result<_, _>>()?;
    if keys.is_empty() {
        return Err("a key is missing".into());
    }
    Ok(keys)
}

fn number(word: Option<&str>, what: &str) -> Result<f64, String> {
    let word = word.ok_or_else(|| format!("{what} is missing"))?;
    word.trim_end_matches("ms").parse::<f64>().map_err(|_| format!("{what} is a number, not '{word}'"))
}

fn ms(word: Option<&str>, what: &str) -> Result<Duration, String> {
    let n = number(word, what)?;
    if !(0.0..=LONGEST.as_millis() as f64).contains(&n) {
        return Err(format!("{what} is 0 to {} ms", LONGEST.as_millis()));
    }
    Ok(Duration::from_millis(n as u64))
}

fn at(words: &mut std::str::SplitWhitespace<'_>) -> Result<At, String> {
    Ok(At { x: number(words.next(), "x")?, y: number(words.next(), "y")? })
}

fn names(keys: &[Key]) -> String {
    keys.iter().map(|k| key_word(*k)).collect::<Vec<_>>().join("+")
}

/// A short step as the long one it stands for: `Right` → `press Right`, `Right 300` →
/// `hold Right 300`, `500` → `wait 500`, `196,210` → `click 196 210`. Anything else stays.
fn shorthand(step: &str) -> String {
    const VERBS: [&str; 14] =
        ["press", "tap", "hold", "down", "up", "click", "rightclick", "move", "hover", "drag", "type", "wait", "settle", "note"];
    let number = |t: &str| t.trim().trim_end_matches("ms").parse::<f64>().is_ok();
    let words: Vec<&str> = step.split_whitespace().collect();
    let first = words.first().copied().unwrap_or("").to_ascii_lowercase();
    // `Up` and `Down` alone, or with a time, are the arrows; `up Shift` lets go of Shift.
    let arrow = (first == "up" || first == "down") && (words.len() == 1 || (words.len() == 2 && number(words[1])));
    if VERBS.contains(&first.as_str()) && !arrow {
        return step.to_owned();
    }
    if number(step) {
        return format!("wait {step}");
    }
    if let Some((x, y)) = step.split_once(',')
        && number(x)
        && number(y)
    {
        return format!("click {} {}", x.trim(), y.trim());
    }
    match words.as_slice() {
        [ks] if keys(ks).is_ok() => format!("press {ks}"),
        [ks, ms] if keys(ks).is_ok() && number(ms) => format!("hold {ks} {ms}"),
        _ => step.to_owned(),
    }
}

/// Reads a move. `Err` says what is wrong, in a line.
pub fn parse(text: &str) -> Result<Script, String> {
    let mut parts = Vec::new();
    let mut touches = Vec::new();
    let mut words = Vec::new();
    let mut notes = Vec::new();
    let mut now = Duration::ZERO;
    let steps: Vec<&str> = text.split([';', '\n']).map(str::trim).filter(|s| !s.is_empty()).collect();
    if steps.is_empty() {
        return Err("The move is empty. Write steps like: Space; Right 400; 120,340; settle".into());
    }
    // `x3` at the end of a step plays it three times.
    let mut expanded: Vec<String> = Vec::new();
    for step in steps {
        let (body, times) = match step.rsplit_once(char::is_whitespace) {
            Some((body, last)) if last.len() > 1 && last.starts_with(['x', 'X', '×']) && last[1..].chars().all(|c| c.is_ascii_digit()) => {
                let n: usize = last[1..].parse().map_err(|_| format!("In '{step}': the count after x is a number"))?;
                if !(1..=20).contains(&n) {
                    return Err(format!("In '{step}': a step repeats 1 to 20 times"));
                }
                (body.trim(), n)
            }
            _ => (step, 1),
        };
        expanded.extend(std::iter::repeat_n(shorthand(body), times));
    }
    if expanded.len() > 120 {
        return Err("A move has 120 steps at most.".into());
    }
    for step in expanded.iter().map(String::as_str) {
        let (verb, rest) = step.split_once(char::is_whitespace).unwrap_or((step, ""));
        let rest = rest.trim();
        let wrong = |e: String| format!("In '{step}': {e}");
        match verb.to_ascii_lowercase().as_str() {
            "press" | "tap" => {
                let ks = keys(rest).map_err(wrong)?;
                touches.extend(ks.iter().map(|k| (now, Touch::KeyDown(*k))));
                now += TAP;
                touches.extend(ks.iter().map(|k| (now, Touch::KeyUp(*k))));
                words.push(format!("press {}", names(&ks)));
            }
            "hold" => {
                let (what, how_long) = rest.rsplit_once(char::is_whitespace).ok_or_else(|| wrong("write the keys, then how many ms".into()))?;
                let ks = keys(what).map_err(wrong)?;
                let length = ms(Some(how_long), "how long").map_err(wrong)?;
                touches.extend(ks.iter().map(|k| (now, Touch::KeyDown(*k))));
                now += length;
                touches.extend(ks.iter().map(|k| (now, Touch::KeyUp(*k))));
                words.push(format!("hold {} {} ms", names(&ks), length.as_millis()));
            }
            "down" => {
                let ks = keys(rest).map_err(wrong)?;
                touches.extend(ks.iter().map(|k| (now, Touch::KeyDown(*k))));
                words.push(format!("down {}", names(&ks)));
            }
            "up" => {
                let ks = keys(rest).map_err(wrong)?;
                touches.extend(ks.iter().map(|k| (now, Touch::KeyUp(*k))));
                words.push(format!("up {}", names(&ks)));
            }
            "click" | "rightclick" => {
                let right = verb.eq_ignore_ascii_case("rightclick");
                let mut w = rest.split_whitespace();
                let p = at(&mut w).map_err(wrong)?;
                touches.push((now, Touch::MouseMove(p)));
                now += REST;
                touches.push((now, Touch::MouseDown(p, right)));
                now += CLICK;
                touches.push((now, Touch::MouseUp(p, right)));
                words.push(format!("{} {:.0},{:.0}", if right { "right-click" } else { "click" }, p.x, p.y));
            }
            "move" => {
                let mut w = rest.split_whitespace();
                let p = at(&mut w).map_err(wrong)?;
                touches.push((now, Touch::MouseMove(p)));
                words.push(format!("move {:.0},{:.0}", p.x, p.y));
            }
            "hover" => {
                let mut w = rest.split_whitespace();
                let p = at(&mut w).map_err(wrong)?;
                touches.push((now, Touch::MouseMove(p)));
                now += HOVER;
                words.push(format!("hover {:.0},{:.0}", p.x, p.y));
            }
            "settle" => {
                let most = if rest.is_empty() { SETTLE } else { ms(Some(rest), "how long at most").map_err(wrong)?.min(Duration::from_secs(5)) };
                parts.push(Part::Timed { touches: std::mem::take(&mut touches), length: now });
                now = Duration::ZERO;
                parts.push(Part::Settle(most));
                words.push("settle".to_owned());
            }
            "note" => {
                if rest.is_empty() {
                    return Err(wrong("the note is missing".into()));
                }
                notes.push(rest.chars().take(300).collect());
            }
            "drag" => {
                let mut w = rest.split_whitespace();
                let from = at(&mut w).map_err(wrong)?;
                let to = at(&mut w).map_err(wrong)?;
                let length = match w.next() {
                    Some(t) => ms(Some(t), "how long").map_err(wrong)?,
                    None => Duration::from_millis(300),
                };
                touches.push((now, Touch::MouseMove(from)));
                touches.push((now, Touch::MouseDown(from, false)));
                let parts = 10;
                for i in 1..=parts {
                    let f = i as f64 / parts as f64;
                    let p = At { x: from.x + (to.x - from.x) * f, y: from.y + (to.y - from.y) * f };
                    touches.push((now + length.mul_f64(f), Touch::MouseMove(p)));
                }
                now += length;
                touches.push((now, Touch::MouseUp(to, false)));
                words.push(format!("drag {:.0},{:.0} → {:.0},{:.0}", from.x, from.y, to.x, to.y));
            }
            "type" => {
                if rest.is_empty() {
                    return Err(wrong("the text is missing".into()));
                }
                touches.push((now, Touch::Text(rest.chars().take(200).collect())));
                now += TAP;
                words.push(format!("type \"{rest}\""));
            }
            "wait" => {
                let length = ms(Some(rest), "how long").map_err(wrong)?;
                now += length;
                words.push(format!("wait {} ms", length.as_millis()));
            }
            other => {
                return Err(format!(
                    "'{other}' is not a step or a key. Steps: a key (Right), a key held (Right 300), a wait (500), a click (196,210), or press, hold, down, up, click, hover, rightclick, move, drag, type, wait, settle, note."
                ));
            }
        }
        let timed: Duration = parts.iter().map(|p| if let Part::Timed { length, .. } = p { *length } else { Duration::ZERO }).sum::<Duration>() + now;
        if timed > LONGEST {
            return Err(format!("A move plays {} seconds at most; make it shorter.", LONGEST.as_secs()));
        }
    }
    if !touches.is_empty() || !now.is_zero() {
        parts.push(Part::Timed { touches, length: now });
    }
    parts.retain(|p| !matches!(p, Part::Timed { touches, length } if touches.is_empty() && length.is_zero()));
    let length = parts.iter().map(|p| match p { Part::Timed { length, .. } => *length, Part::Settle(most) => *most }).sum();
    Ok(Script { parts, length, words, notes })
}
