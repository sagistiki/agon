//! The visual novel as a game the hub serves: one model, the storyteller.

use std::path::PathBuf;
use std::time::Duration;

use game_mcp::arg_str;
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use novel_core::{Colour, Kind, MAX_COLUMNS, MAX_ROWS, Setup, Turn, World};
use serde_json::Value;

use crate::session::{Session, State};

pub const INFO: GameInfo = GameInfo {
    id: "visual_novel",
    title: "Visual Novel",
    about: "A story you tell together, a chapter and an ASCII picture at a time.",
    ready: true,
};

pub struct NovelGame {
    pub session: Session,
}

impl NovelGame {
    pub fn new(session: Session) -> NovelGame {
        NovelGame { session }
    }
}

/// How each move is written, for the model to copy.
fn template(kind: Kind) -> &'static str {
    match kind {
        Kind::Character => {
            "character
name: <their name>
look: <1-2 sharp visual sentences>
personality: <1-2 grounded sentences — strengths, flaws, habits>
backstory: <1-2 sentences — why they are here today>
art:
<their portrait in ASCII>
colors:
<letters and a colour letter, as: ~ b ; * Y>
mask:
<optional: the art's shape, one colour letter per place, '.' for none>
options:
1. <a change the person might want>
2. <another>
3. <another>"
        }
        Kind::Chapter => {
            "chapter
title: <a short title>
place: <where and when this happens, e.g. Basement corridor · 02:15>
goal: <one clear current objective the person is trying to achieve>
notes:
- <up to 4 short live facts: items carried, injuries, clues, weird rules, allies>
text: <3-6 crisp lines (at most 1200 letters); use line breaks between beats and write spoken lines as Name: \"...\">
art:
<one focused, atmospheric ASCII image>
colors:
<letters and a colour letter, as: ~ b ; * Y>
mask:
<optional: the art's shape, one colour letter per place, '.' for none>
options:
1. <one distinct, concrete move>
2. <a different approach>
3. <a bold or unexpected move>"
        }
        Kind::Ending => {
            "ending
title: <a short title>
place: <where the story closes>
text: <the final scene, resolving the goal and the choices made>
art:
<the last picture>
colors:
<letters and a colour letter>"
        }
    }
}

fn pacing_cue(next_chapter: u32, total: Option<u32>) -> &'static str {
    if next_chapter == 1 {
        return "Opening (chapter 1): ground the scene immediately — where you are, who or what is right in front of you, one clear goal for this story, and one concrete, unforgettable hook. Keep it crystal clear; do not pile on multiple plots at once.";
    }
    match total {
        Some(t) if next_chapter >= t => {
            "Finale: write an 'ending' now (or one sharp final turn straight into it). Resolve the main goal with honest, earned consequences of what the person actually did."
        }
        Some(t) if next_chapter * 100 >= t * 75 => {
            "Late act — convergence: pull existing threads, clues and items in 'notes:' together toward the climax. Pay off what you planted; do not open unrelated subplots."
        }
        Some(t) if next_chapter * 100 >= t * 35 => {
            "Middle act — escalation: raise the stakes naturally from what just happened. Deepen the world with a surprising encounter, strange rule or hard trade-off, and keep the main goal sharp."
        }
        _ => {
            "Early act — momentum: play out the person's exact choice with real physical consequences. Let characters speak like real people and build tension through concrete details."
        }
    }
}

fn language_name(tag: &str) -> String {
    match tag.split('-').next().unwrap_or("") {
        "he" | "iw" => "Hebrew".into(),
        "en" => "English".into(),
        "ar" => "Arabic".into(),
        "ru" => "Russian".into(),
        "fr" => "French".into(),
        "es" => "Spanish".into(),
        "de" => "German".into(),
        "" => "the person's language".into(),
        other => format!("the language '{other}'"),
    }
}

/// The story as the model reads it.
pub fn describe(state: &State) -> String {
    let story = &state.story;
    let mut out = String::from("Visual Novel: a story you tell with the person, a chapter at a time. You write; the person chooses.\n");
    let language = if story.language.is_empty() { "en" } else { story.language.as_str() };
    if language == "en" {
        out.push_str(
            "Language: English. Write every word the person reads (titles, place, goal, notes, text, the character, suggestions) in it, until the person writes \
             words of their own in another language: from then on, write in theirs.\n",
        );
    } else {
        out.push_str(&format!(
            "Language: {} (the person wrote in it). Write every word the person reads (titles, place, goal, notes, text, the character, suggestions) in it, \
             in natural, idiomatic prose (never stiff translationese); if they write in another language, follow them.\n",
            language_name(language)
        ));
    }
    if story.stopped {
        out.push_str("The story was ended.\n");
    } else if story.over() {
        out.push_str("The story is over: its ending is on the screen.\n");
    }
    let Some(setup) = &story.setup else {
        out.push_str("Now: the person is choosing the world, the energy and the direction on the screen. Call game_wait.\n");
        return out;
    };
    let world = setup.world;
    out.push_str(&format!("\nWorld: {}\n", world.brief()));
    if world == World::Free && !setup.world_words.is_empty() {
        out.push_str(&format!("The person's world, in their words: \"{}\"\n", setup.world_words));
    }
    out.push_str(&format!("Energy: {}.\n", setup.energy.brief()));
    match setup.direction_words(false) {
        Some(d) => out.push_str(&format!("Direction the person picked: {d}.\n")),
        None => out.push_str("Direction: yours to choose.\n"),
    }
    let n = story.chapters();
    match setup.length.chapters() {
        Some(total) => out.push_str(&format!("Length: about {total} chapters; {n} written. The last one is an 'ending'.\n")),
        None => out.push_str(&format!("Length: open, until you or the person end it; {n} chapters written.\n")),
    }
    if !setup.about_me.is_empty() {
        out.push_str(&format!("What the person wrote about their character: \"{}\"\n", setup.about_me));
    }
    out.push_str(&format!(
        "Pictures: untagged letters show in this world's ink, {}. Colours that suit it: {}.\n",
        world.ink().name(),
        world.colours()
    ));
    if let Some(c) = story.character() {
        out.push_str(&format!(
            "\nThe person's character{}: {}\n  Look: {}\n  Personality: {}\n  Backstory: {}\n",
            if story.begun() { "" } else { " (proposed, not yet taken)" },
            c.name,
            c.look,
            c.personality,
            c.backstory
        ));
    }
    if story.current_place().is_some() || story.current_goal().is_some() || !story.current_notes().is_empty() {
        out.push_str("\nCurrent situation:\n");
        if let Some(place) = story.current_place() {
            out.push_str(&format!("  Place: {place}\n"));
        }
        if let Some(goal) = story.current_goal() {
            out.push_str(&format!("  Goal: {goal}\n"));
        }
        if !story.current_notes().is_empty() {
            out.push_str(&format!("  Notes: {}\n", story.current_notes().join(" | ")));
        }
    }
    let chapters: Vec<_> = story.pages.iter().filter(|p| p.kind != Kind::Character).collect();
    if !chapters.is_empty() {
        out.push_str("\nThe story so far:\n");
        let full_from = chapters.len().saturating_sub(3);
        for (i, page) in chapters.iter().enumerate() {
            let said = page.answer.as_ref().map(|a| format!(" The person: \"{}\"", a.text)).unwrap_or_default();
            if i >= full_from {
                out.push_str(&format!("  {}. {}: {}{said}\n", page.number, page.title, page.text.replace('\n', " / ")));
            } else {
                out.push_str(&format!("  {}. {}.{said}\n", page.number, page.title));
            }
        }
    }
    match story.turn() {
        None => {}
        Some(Turn::Person) => {
            let page = story.pages.last();
            let what = page.map_or("the last page".to_owned(), |p| match p.kind {
                Kind::Character => "the character card".to_owned(),
                _ => format!("chapter {}", p.number),
            });
            out.push_str(&format!("\nNow: the person is reading {what} and choosing what happens. Call game_wait.\n"));
        }
        Some(Turn::Model) => {
            let last = story.pages.last().and_then(|p| p.answer.as_ref());
            if let Some(answer) = last {
                if answer.begin {
                    out.push_str("\nThe person took this character. The story begins.\n");
                } else {
                    out.push_str(&format!("\nThe person answered: \"{}\"\n", answer.text));
                }
            }
            let kind = story.expects().unwrap_or(Kind::Chapter);
            let now = match kind {
                Kind::Character if story.character().is_some() => {
                    "Now: write the character again as the person asked, as game_move with a block like this:".to_owned()
                }
                Kind::Character => {
                    "Now: create the person's own character for this world (a name, a look, a personality, a backstory, a portrait — crisp and grounded, not a wall of lore), as game_move with a block like this:".to_owned()
                }
                _ => format!(
                    "Pacing: {}\nCraft: write vivid, grounded, punchy beats (about 250-500 letters) with line breaks and live dialogue as Name: \"...\". Honour the person's exact choice with surprising, believable consequences, keep 'place:', 'goal:' and 'notes:' sharp, and offer three genuinely distinct options.\n\nNow: write chapter {}, following what the person chose, as game_move with a block like this (or an 'ending' when the story ends):",
                    pacing_cue(n + 1, setup.length.chapters()),
                    n + 1
                ),
            };
            out.push_str(&format!("{now}\n\n{}\n\n", template(kind)));
            out.push_str(&format!(
                "The art: at most {MAX_COLUMNS} columns and {MAX_ROWS} rows; every letter one column (ASCII, box drawing, block elements, simple shapes; no emoji, no words of the story's language). \
                 One clean focal subject with breathing room reads far better on the CRT than dense clutter. \
                 Write it plain, exactly as it shows; colour goes in 'colors:' (letters and a colour, '~ b' paints every ~ blue; several split by ' ; ') and, for single places, in 'mask:'. \
                 Colours: {}; upper case glows brighter. Exactly three options, one a line.\n",
                Colour::legend()
            ));
        }
    }
    out
}

impl LiveGame for NovelGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/visual_novel.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, size: u32) -> (String, Vec<u8>) {
        let state = self.session.lock();
        let ink = state.story.setup.as_ref().map_or(Colour::White, |s| s.world.ink());
        match state.story.pages.last() {
            Some(page) => (
                format!("The picture on the screen now: {}", if page.kind == Kind::Character { format!("the portrait of {}", page.title) } else { format!("chapter {}, \"{}\"", page.number, page.title) }),
                crate::picture::png(&page.art, ink, size),
            ),
            None => {
                let art = novel_core::Art::coloured(crate::picture::LIGHTHOUSE, "", crate::picture::LIGHTHOUSE_MASK).unwrap_or_default();
                ("No page yet: the screen shows the title picture.".to_owned(), crate::picture::png(&art, Colour::Blue, size))
            }
        }
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let (language, setup) = match arg_str(options, "setup") {
            Some(text) => Setup::parse(text)?,
            None => (None, None),
        };
        let mut state = self.session.lock();
        // English until the person writes in another language (a setup may still name one).
        let language = language.unwrap_or_else(|| "en".to_owned());
        let chosen = setup.is_some();
        state.new_story(&language, setup);
        let given = |key: &str| arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect::<String>());
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        Ok(format!(
            "A new story, in {} until the person writes in another language. {}",
            language_name(&language),
            if chosen { "The setup is chosen: create the person's character first (game_state shows how)." } else { "The person is choosing the world on the screen: call game_wait." }
        ))
    }

    fn play(&self, text: &str, reason: Option<&str>) -> Result<String, String> {
        self.session.lock().model_move(text, reason)
    }

    fn wait(&self, timeout: Duration) -> bool {
        self.session.wait_until(timeout, |state| state.finished() || state.models_turn())
    }

    fn actions(&self) -> Vec<Action> {
        if self.session.lock().finished() {
            return Vec::new();
        }
        vec![Action { name: "end", about: "end the story here, with no ending chapter" }]
    }

    fn act(&self, action: &str) -> Result<String, String> {
        let mut state = self.session.lock();
        match action {
            "end" if state.stop() => Ok("The story was ended.".to_owned()),
            "end" => Err("The story is already over.".to_owned()),
            other => Err(format!("The visual novel has no action called '{other}'.")),
        }
    }

    fn record(&self) -> Value {
        self.session.lock().record()
    }

    fn save(&self) -> Result<PathBuf, String> {
        self.session.lock().save_record()
    }

    fn store(&self) -> Option<Store> {
        self.session.lock().store.clone()
    }

    fn model_name(&self) -> String {
        self.session.lock().model_name()
    }

    fn seen(&self, introduced: Option<(&str, &str)>) {
        self.session.client_seen(introduced);
    }

    fn forget(&self) {
        let mut state = self.session.lock();
        state.client = None;
        state.model_label = None;
        state.model_id = None;
        state.opened = false;
        state.version += 1;
    }
}
