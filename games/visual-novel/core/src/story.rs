//! A story: the setup, the pages the model wrote (its character card and its chapters), the
//! person's answer to each, and whose turn it is.

use crate::art::Art;
use crate::moves::{Character, Move};
use crate::setup::Setup;

pub const MAX_ANSWER: usize = 500;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    Person,
    Model,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Character,
    Chapter,
    Ending,
}

/// What the person said to a page.
#[derive(Clone, PartialEq, Debug)]
pub struct Answer {
    pub text: String,
    /// The suggestion picked (0 to 2), when it was one.
    pub pick: Option<usize>,
    /// The person took the character and the story begins.
    pub begin: bool,
}

/// A page the model wrote.
#[derive(Clone, PartialEq, Debug)]
pub struct Page {
    pub kind: Kind,
    /// The chapter's number (the character card's is 0).
    pub number: u32,
    pub title: String,
    /// Where and when this scene takes place, if named.
    pub place: Option<String>,
    /// The current active goal at this moment in the story, if named.
    pub goal: Option<String>,
    /// Up to 4 live facts (items, injuries, clues, promises, rules) active here.
    pub notes: Vec<String>,
    pub text: String,
    pub character: Option<Character>,
    pub art: Art,
    pub options: Vec<String>,
    pub answer: Option<Answer>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Story {
    /// The language the story is told in, as the model named it ("he", "en"); empty until named.
    pub language: String,
    pub setup: Option<Setup>,
    pub pages: Vec<Page>,
    /// Ended with no ending chapter (by the person or the model).
    pub stopped: bool,
}

impl Story {
    pub fn new(language: &str) -> Story {
        Story { language: language.to_owned(), ..Story::default() }
    }

    /// Whether the story is told in Hebrew (its words run from the right).
    pub fn hebrew(&self) -> bool {
        self.language == "he" || self.language == "iw" || self.language.starts_with("he-")
    }

    /// The person wrote words of their own: the story follows their language. A script tells
    /// Hebrew, Arabic, Russian, Greek; Latin letters after one of those bring it back to English.
    /// (Another language in Latin letters the model hears in their words.)
    pub fn heard(&mut self, words: &str) {
        let count = |range: std::ops::RangeInclusive<char>| words.chars().filter(|c| range.contains(c)).count();
        let scripts = [
            ("he", count('\u{0590}'..='\u{05FF}')),
            ("ar", count('\u{0600}'..='\u{06FF}')),
            ("ru", count('\u{0400}'..='\u{04FF}')),
            ("el", count('\u{0370}'..='\u{03FF}')),
        ];
        let latin = words.chars().filter(char::is_ascii_alphabetic).count();
        let (tag, most) = scripts.iter().max_by_key(|(_, n)| *n).copied().unwrap_or(("", 0));
        if most > 0 && most >= latin {
            self.language = tag.to_owned();
        } else if latin >= 3 && scripts.iter().any(|(t, _)| *t == self.language) {
            self.language = "en".to_owned();
        }
    }

    pub fn over(&self) -> bool {
        self.stopped || self.pages.last().is_some_and(|p| p.kind == Kind::Ending)
    }

    /// The person took their character: the story has begun.
    pub fn begun(&self) -> bool {
        self.pages.iter().any(|p| p.answer.as_ref().is_some_and(|a| a.begin))
    }

    /// The character as it stands: the last card the model wrote.
    pub fn character(&self) -> Option<&Character> {
        self.pages.iter().rev().find_map(|p| p.character.as_ref())
    }

    pub fn chapters(&self) -> u32 {
        self.pages.iter().filter(|p| p.kind != Kind::Character).count() as u32
    }

    /// The last known location, if any.
    pub fn current_place(&self) -> Option<&str> {
        self.pages.iter().rev().find_map(|p| p.place.as_deref())
    }

    /// The current active goal, if any.
    pub fn current_goal(&self) -> Option<&str> {
        self.pages.iter().rev().find_map(|p| p.goal.as_deref())
    }

    /// The live ledger notes as of the latest chapter.
    pub fn current_notes(&self) -> &[String] {
        self.pages.iter().rev().find(|p| p.kind != Kind::Character).map_or(&[], |p| p.notes.as_slice())
    }

    /// Who acts now, or `None` when the story is over.
    pub fn turn(&self) -> Option<Turn> {
        if self.over() {
            return None;
        }
        if self.setup.is_none() {
            return Some(Turn::Person);
        }
        match self.pages.last() {
            None => Some(Turn::Model),
            Some(page) if page.answer.is_none() => Some(Turn::Person),
            Some(_) => Some(Turn::Model),
        }
    }

    /// What the model writes next: a character card until the person takes one, then chapters.
    pub fn expects(&self) -> Option<Kind> {
        (self.turn() == Some(Turn::Model)).then(|| if self.begun() { Kind::Chapter } else { Kind::Character })
    }

    /// The person chose how the story starts.
    pub fn choose(&mut self, setup: Setup) -> Result<(), String> {
        if self.setup.is_some() {
            return Err("The story has already started.".into());
        }
        let words = format!("{} {}", setup.world_words, setup.about_me);
        self.heard(&words);
        self.setup = Some(setup);
        Ok(())
    }

    /// The model's move. Refused (with why) when it is not the model's turn or not the kind
    /// the moment asks for.
    pub fn write(&mut self, mv: Move) -> Result<&Page, String> {
        if self.over() {
            return Err("The story is over.".into());
        }
        if self.setup.is_none() {
            return Err("The person is still choosing the world. Call game_wait.".into());
        }
        if self.turn() != Some(Turn::Model) {
            return Err("It is the person's turn: they are answering the last page. Call game_wait.".into());
        }
        let begun = self.begun();
        let number = self.chapters() + 1;
        let prev_place = self.current_place().map(str::to_owned);
        let prev_goal = self.current_goal().map(str::to_owned);
        let prev_notes = self.current_notes().to_vec();
        let page = match mv {
            Move::Character { character, art, options } => {
                if begun {
                    return Err("The person has taken their character and the story has begun: write a 'chapter' (or an 'ending').".into());
                }
                Page {
                    kind: Kind::Character,
                    number: 0,
                    title: character.name.clone(),
                    place: None,
                    goal: None,
                    notes: Vec::new(),
                    text: String::new(),
                    character: Some(character),
                    art,
                    options,
                    answer: None,
                }
            }
            Move::Chapter { title, place, goal, notes, text, art, options } => {
                if !begun {
                    return Err("First the person's character: write a 'character' (name, look, personality, backstory, art, options). The story begins once they take it.".into());
                }
                Page {
                    kind: Kind::Chapter,
                    number,
                    title,
                    place: place.or(prev_place),
                    goal: goal.or(prev_goal),
                    notes: notes.unwrap_or(prev_notes),
                    text,
                    character: None,
                    art,
                    options,
                    answer: None,
                }
            }
            Move::Ending { title, place, notes, text, art } => {
                if !begun {
                    return Err("The story has not begun: write the person's 'character' first.".into());
                }
                Page {
                    kind: Kind::Ending,
                    number,
                    title,
                    place: place.or(prev_place),
                    goal: None,
                    notes: notes.unwrap_or(prev_notes),
                    text,
                    character: None,
                    art,
                    options: Vec::new(),
                    answer: None,
                }
            }
        };
        self.pages.push(page);
        Ok(self.pages.last().expect("just pushed"))
    }

    /// The person's answer to the last page: a suggestion (`pick`), their own words, or, to a
    /// character card, `begin` (they take it).
    pub fn answer(&mut self, text: &str, pick: Option<usize>, begin: bool) -> Result<(), String> {
        if self.turn() != Some(Turn::Person) || self.setup.is_none() {
            return Err("It is not your turn.".into());
        }
        let page = self.pages.last_mut().ok_or("There is nothing to answer yet.")?;
        if begin && page.kind != Kind::Character {
            return Err("The story has already begun.".into());
        }
        let text = match pick {
            Some(i) => page.options.get(i).cloned().ok_or("There is no such suggestion.")?,
            None => text.trim().chars().take(MAX_ANSWER).collect(),
        };
        if text.is_empty() && !begin {
            return Err("Write what happens, or pick a suggestion.".into());
        }
        let own = pick.is_none() && !begin;
        page.answer = Some(Answer { text: text.clone(), pick, begin });
        if own {
            self.heard(&text);
        }
        Ok(())
    }

    /// Ends the story where it stands.
    pub fn stop(&mut self) -> bool {
        if self.over() {
            return false;
        }
        self.stopped = true;
        true
    }
}
