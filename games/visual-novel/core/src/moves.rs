//! The model's moves as it writes them: a first line naming the kind (`character`, `chapter`,
//! `ending`), then sections, each opened by its name and a colon at the start of a line.

use crate::art::Art;

pub const MAX_TEXT: usize = 1200;
pub const MAX_TITLE: usize = 60;
pub const MAX_PLACE: usize = 60;
pub const MAX_GOAL: usize = 100;
pub const MAX_NOTE: usize = 80;
pub const MAX_NOTES: usize = 4;
pub const MAX_OPTION: usize = 90;
pub const MAX_FIELD: usize = 500;
pub const OPTIONS: usize = 3;

/// The person's character as the model made them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Character {
    pub name: String,
    pub look: String,
    pub personality: String,
    pub backstory: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Move {
    Character {
        character: Character,
        art: Art,
        options: Vec<String>,
    },
    Chapter {
        title: String,
        place: Option<String>,
        goal: Option<String>,
        notes: Option<Vec<String>>,
        text: String,
        art: Art,
        options: Vec<String>,
    },
    Ending {
        title: String,
        place: Option<String>,
        notes: Option<Vec<String>>,
        text: String,
        art: Art,
    },
}

const SECTIONS: [&str; 13] = [
    "title",
    "place",
    "goal",
    "notes",
    "text",
    "art",
    "colors",
    "mask",
    "options",
    "name",
    "look",
    "personality",
    "backstory",
];

/// The section a line opens, and what follows the colon on it. Inside the art only a line
/// that starts at its first column opens a section, so the picture's own letters stay its own.
fn opens(line: &str, in_art: bool) -> Option<(&'static str, &str)> {
    if in_art && line.starts_with(char::is_whitespace) {
        return None;
    }
    let start = if in_art { line } else { line.trim_start() };
    let start = start.strip_prefix("**").unwrap_or(start);
    let (word, rest) = start.split_once(':')?;
    let word = word.trim_end_matches("**").trim();
    let word = if word.eq_ignore_ascii_case("colours") { "colors" } else { word };
    let name = SECTIONS.iter().find(|s| s.eq_ignore_ascii_case(word))?;
    Some((name, rest.strip_prefix("**").unwrap_or(rest)))
}

/// A list item without its list mark: "1. ", "2) ", "- ", "• ".
fn bare_item(line: &str) -> String {
    let l = line.trim();
    let digits = l.chars().take_while(char::is_ascii_digit).count();
    let rest = if digits > 0 {
        l[digits..].strip_prefix(['.', ')', ':']).filter(|r| r.is_empty() || r.starts_with(' ')).unwrap_or(l)
    } else {
        l.strip_prefix(['-', '*', '•']).filter(|r| r.is_empty() || r.starts_with(' ')).unwrap_or(l)
    };
    rest.trim().trim_matches('"').trim().to_owned()
}

/// Reads a move. Errors say what is missing or too long, and how a move is written.
pub fn parse(text: &str) -> Result<Move, String> {
    let text = text.replace("\r\n", "\n");
    let mut lines = text.split('\n').skip_while(|l| l.trim().is_empty());
    let first = lines.next().unwrap_or("").trim().trim_matches('*').trim_end_matches(':').trim().to_ascii_lowercase();
    let kind = first.split_whitespace().next().unwrap_or("");
    if !["character", "chapter", "ending"].contains(&kind) {
        return Err(format!(
            "A move starts with a line 'character', 'chapter' or 'ending', not '{}'. Then its sections, each as 'name:' at the start of a line: \
             title, place, goal, notes, text, art, colors, mask, options (a character: name, look, personality, backstory, art, colors, mask, options; \
             place, goal, notes, colors and mask are optional).",
            first.chars().take(40).collect::<String>()
        ));
    }
    let mut sections: Vec<(&'static str, String)> = Vec::new();
    for line in lines {
        let in_art = sections.last().is_some_and(|(name, _)| *name == "art" || *name == "mask");
        if let Some((name, rest)) = opens(line, in_art) {
            if sections.iter().any(|(n, _)| *n == name) {
                return Err(format!("'{name}:' is written twice."));
            }
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            sections.push((name, if rest.trim().is_empty() { String::new() } else { rest.to_owned() }));
        } else if let Some((_, body)) = sections.last_mut() {
            if !body.is_empty() || !line.trim().is_empty() {
                if !body.is_empty() {
                    body.push('\n');
                }
                body.push_str(line);
            }
        } else if !line.trim().is_empty() {
            return Err(format!("'{}' stands before any section: open one with 'title:', 'text:' and so on.", line.trim()));
        }
    }
    let get = |name: &str| sections.iter().find(|(n, _)| *n == name).map(|(_, b)| b.as_str());
    let words = |name: &str, most: usize| -> Result<String, String> {
        let body = get(name).ok_or_else(|| format!("The {kind} needs '{name}:'."))?;
        let body = body.trim().to_owned();
        if body.is_empty() {
            return Err(format!("'{name}:' is empty."));
        }
        let n = body.chars().count();
        if n > most {
            return Err(format!("'{name}:' is {n} letters long; at most {most}."));
        }
        Ok(body)
    };
    let opt_words = |name: &str, most: usize| -> Result<Option<String>, String> {
        let Some(body) = get(name) else {
            return Ok(None);
        };
        let body = body.trim().to_owned();
        if body.is_empty() {
            return Ok(None);
        }
        let n = body.chars().count();
        if n > most {
            return Err(format!("'{name}:' is {n} letters long; at most {most}."));
        }
        Ok(Some(body))
    };
    let opt_notes = || -> Result<Option<Vec<String>>, String> {
        let Some(body) = get("notes") else {
            return Ok(None);
        };
        let mut list: Vec<String> = Vec::new();
        for line in body.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !body.contains('\n') && trimmed.contains(';') {
                for part in trimmed.split(';') {
                    let item = bare_item(part);
                    if !item.is_empty() {
                        list.push(item);
                    }
                }
            } else {
                let item = bare_item(trimmed);
                if !item.is_empty() {
                    list.push(item);
                }
            }
        }
        if list.is_empty() {
            return Ok(None);
        }
        if list.len() > MAX_NOTES {
            return Err(format!("'notes:' has {} items; at most {MAX_NOTES}.", list.len()));
        }
        if let Some(long) = list.iter().find(|n| n.chars().count() > MAX_NOTE) {
            return Err(format!("A note is at most {MAX_NOTE} letters: '{}…' is longer.", long.chars().take(30).collect::<String>()));
        }
        Ok(Some(list))
    };
    let art = || {
        let drawn = get("art").ok_or_else(|| format!("The {kind} needs 'art:': the moment drawn in ASCII."))?;
        Art::coloured(drawn, get("colors").unwrap_or(""), get("mask").unwrap_or(""))
    };
    let options = || -> Result<Vec<String>, String> {
        let body = get("options").ok_or_else(|| format!("The {kind} needs 'options:': three suggestions, one a line."))?;
        let list: Vec<String> = body.lines().map(bare_item).filter(|l| !l.is_empty()).collect();
        if list.len() != OPTIONS {
            return Err(format!("'options:' needs exactly {OPTIONS} suggestions, one a line; it has {}.", list.len()));
        }
        if let Some(long) = list.iter().find(|o| o.chars().count() > MAX_OPTION) {
            return Err(format!("A suggestion is at most {MAX_OPTION} letters: '{}…' is longer.", long.chars().take(30).collect::<String>()));
        }
        Ok(list)
    };
    let unwanted = |allowed: &[&str]| -> Result<(), String> {
        match sections.iter().find(|(n, _)| !allowed.contains(n)) {
            Some((n, _)) => Err(format!("A {kind} has no '{n}:' section (it has {}).", allowed.join(", "))),
            None => Ok(()),
        }
    };
    match kind {
        "character" => {
            unwanted(&["name", "look", "personality", "backstory", "art", "colors", "mask", "options"])?;
            let character = Character {
                name: words("name", MAX_TITLE)?,
                look: words("look", MAX_FIELD)?,
                personality: words("personality", MAX_FIELD)?,
                backstory: words("backstory", MAX_FIELD)?,
            };
            Ok(Move::Character { character, art: art()?, options: options()? })
        }
        "chapter" => {
            unwanted(&["title", "place", "goal", "notes", "text", "art", "colors", "mask", "options"])?;
            Ok(Move::Chapter {
                title: words("title", MAX_TITLE)?,
                place: opt_words("place", MAX_PLACE)?,
                goal: opt_words("goal", MAX_GOAL)?,
                notes: opt_notes()?,
                text: words("text", MAX_TEXT)?,
                art: art()?,
                options: options()?,
            })
        }
        _ => {
            unwanted(&["title", "place", "notes", "text", "art", "colors", "mask"])?;
            Ok(Move::Ending {
                title: words("title", MAX_TITLE)?,
                place: opt_words("place", MAX_PLACE)?,
                notes: opt_notes()?,
                text: words("text", MAX_TEXT)?,
                art: art()?,
            })
        }
    }
}
