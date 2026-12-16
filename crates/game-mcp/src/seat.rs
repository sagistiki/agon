//! The seat for the person: a second model, at `/mcp/you`, playing in their place. Each game
//! keeps who sits there and words its state from the person's side for it.

use std::time::Instant;

/// The model playing for the person.
#[derive(Clone, Debug)]
pub struct ForYou {
    pub client: String,
    pub version: String,
    /// The name it gave itself, if any.
    pub label: Option<String>,
    pub last_seen: Instant,
}

impl ForYou {
    /// Its name at the board: the one it gave, or its client's, or "Claude".
    pub fn name(&self) -> String {
        if let Some(label) = &self.label {
            return label.clone();
        }
        if self.client.to_ascii_lowercase().contains("claude") || self.client == "unknown" {
            return "Claude".to_owned();
        }
        let name = self.client.replace(['-', '_'], " ");
        let mut chars = name.chars();
        chars.next().map_or("Claude".to_owned(), |f| f.to_uppercase().collect::<String>() + chars.as_str())
    }
}

/// The model playing for the person said who it is (with the name it chose), or is still there.
pub fn seen(slot: &mut Option<ForYou>, introduced: Option<(&str, &str)>, label: Option<&str>) {
    let label = label.map(str::to_owned).or_else(|| slot.as_ref().and_then(|s| s.label.clone()));
    match (introduced, slot.as_mut()) {
        (Some((client, version)), _) => {
            *slot = Some(ForYou { client: client.to_owned(), version: version.to_owned(), label, last_seen: Instant::now() });
        }
        (None, Some(sitter)) => {
            sitter.last_seen = Instant::now();
            sitter.label = label;
        }
        // A call that only says the model is still there seats no one: the seat may have just
        // been given back.
        (None, None) if label.is_none() => {}
        (None, None) => *slot = Some(ForYou { client: "unknown".to_owned(), version: String::new(), label, last_seen: Instant::now() }),
    }
}

/// The opening line of the state for the model playing for the person.
pub const HEADER: &str = "You play for the person: you make their moves at their board, against the model across from them.\n";

/// What the model playing for the person hears when there is no model across from them.
pub const TWO_PEOPLE: &str = "this game is between two people at the board; no one plays for the person in it.";

/// Words written for the model across from the person, turned for the model playing for them:
/// the other side, "the person" there, is "your opponent" here.
pub fn reword(text: &str) -> String {
    text.replace("The person's", "Your opponent's")
        .replace("the person's", "your opponent's")
        .replace("The person", "Your opponent")
        .replace("the person", "your opponent")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_side_becomes_your_opponent() {
        assert_eq!(reword("The person drew a3-a4. It is the person's move: the person thinks."), "Your opponent drew a3-a4. It is your opponent's move: your opponent thinks.");
    }

    #[test]
    fn a_bare_call_seats_no_one() {
        let mut slot = None;
        seen(&mut slot, None, None);
        assert!(slot.is_none(), "a model that only says it is still there does not sit down");
        seen(&mut slot, None, Some("Helper"));
        assert_eq!(slot.as_ref().map(ForYou::name).as_deref(), Some("Helper"));
    }

    #[test]
    fn a_name_is_kept_until_another_is_given() {
        let mut slot = None;
        seen(&mut slot, Some(("gemini-cli", "1.0")), Some("Helper"));
        seen(&mut slot, None, None);
        assert_eq!(slot.as_ref().map(ForYou::name).as_deref(), Some("Helper"));
        seen(&mut slot, Some(("gemini-cli", "1.1")), None);
        assert_eq!(slot.as_ref().map(ForYou::name).as_deref(), Some("Helper"));
        let mut bare = None;
        seen(&mut bare, Some(("gemini-cli", "1.0")), None);
        assert_eq!(bare.as_ref().map(ForYou::name).as_deref(), Some("Gemini cli"));
    }
}
