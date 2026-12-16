//! The one live story, shared by the window and the server.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use game_mcp::records::{self, Store};
use novel_core::{Kind, Setup, Story, Turn, parse};
use serde_json::{Value, json};

/// Something that happened, for the window to show and sound.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// A model opened a new story.
    Started,
    /// The person chose the world.
    Chosen,
    /// The model wrote the page at this index of `story.pages`.
    Wrote { index: usize },
    /// The person answered the last page.
    Answered,
    Ended,
    Refused,
    Saved(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub last_seen: Instant,
}

pub struct State {
    pub story: Story,
    /// A model opened this story (until then the screen asks for one).
    pub opened: bool,
    /// For each page: the model's reason, the seconds it took, the seconds the person took.
    pub reasons: Vec<Option<String>>,
    pub seconds: Vec<f32>,
    pub answer_seconds: Vec<Option<f32>>,
    since: Instant,
    pub events: VecDeque<Event>,
    pub version: u64,
    pub client: Option<Client>,
    pub model_label: Option<String>,
    pub model_id: Option<String>,
    started: SystemTime,
    pub store: Option<Store>,
}

impl State {
    fn new() -> State {
        State {
            story: Story::default(),
            opened: false,
            reasons: Vec::new(),
            seconds: Vec::new(),
            answer_seconds: Vec::new(),
            since: Instant::now(),
            events: VecDeque::new(),
            version: 0,
            client: None,
            model_label: None,
            model_id: None,
            started: SystemTime::now(),
            store: None,
        }
    }

    fn push(&mut self, event: Event) {
        self.events.push_back(event);
        while self.events.len() > 256 {
            self.events.pop_front();
        }
        self.version += 1;
    }

    /// A new story in `language`; with a setup, it skips the choosing.
    pub fn new_story(&mut self, language: &str, setup: Option<Setup>) {
        if !self.story.pages.is_empty() && !self.story.over() {
            self.autosave();
        }
        self.story = Story::new(language);
        self.story.setup = setup;
        self.opened = true;
        self.reasons.clear();
        self.seconds.clear();
        self.answer_seconds.clear();
        self.started = SystemTime::now();
        self.since = Instant::now();
        self.push(Event::Started);
    }

    /// The same language and the person chooses again: the screen's "New story".
    pub fn again(&mut self) {
        let language = self.story.language.clone();
        self.new_story(&language, None);
    }

    pub fn finished(&self) -> bool {
        self.story.over()
    }

    pub fn model_present(&self) -> bool {
        self.client.as_ref().is_some_and(|c| c.last_seen.elapsed() < Duration::from_secs(600))
    }

    pub fn model_name(&self) -> String {
        if let Some(label) = &self.model_label {
            return label.clone();
        }
        match &self.client {
            Some(client) if !client.name.to_ascii_lowercase().contains("claude") && client.name != "unknown" => {
                let name = client.name.replace(['-', '_'], " ");
                let mut chars = name.chars();
                chars.next().map_or("Claude".to_owned(), |f| f.to_uppercase().collect::<String>() + chars.as_str())
            }
            _ => "Claude".to_owned(),
        }
    }

    pub fn models_turn(&self) -> bool {
        self.opened && self.story.turn() == Some(Turn::Model)
    }

    /// Sets the story's language before the setup is locked in.
    pub fn set_language(&mut self, language: &str) {
        if self.story.setup.is_none() && self.story.language != language {
            self.story.language = language.to_owned();
            self.version += 1;
        }
    }

    /// The person chose the world and the rest.
    pub fn choose(&mut self, setup: Setup) -> Result<(), String> {
        if !self.opened {
            return Err("Connect a model first: it tells the story.".into());
        }
        self.story.choose(setup)?;
        self.since = Instant::now();
        self.push(Event::Chosen);
        Ok(())
    }

    /// The model's page.
    pub fn model_move(&mut self, text: &str, reason: Option<&str>) -> Result<String, String> {
        let refused = |state: &mut State, why: String| {
            state.push(Event::Refused);
            Err(why)
        };
        let mv = match parse(text) {
            Ok(mv) => mv,
            Err(why) => return refused(self, why),
        };
        let (kind, number, title) = match self.story.write(mv) {
            Ok(page) => (page.kind, page.number, page.title.clone()),
            Err(why) => return refused(self, why),
        };
        let one_line = |r: &str| r.split_whitespace().collect::<Vec<_>>().join(" ");
        self.reasons.push(reason.map(one_line).filter(|r| !r.is_empty()).map(|r| r.chars().take(600).collect()));
        self.seconds.push(self.since.elapsed().as_secs_f32());
        self.answer_seconds.push(None);
        self.since = Instant::now();
        let index = self.story.pages.len() - 1;
        self.push(Event::Wrote { index });
        // The hub writes "Played {this}.": it ends bare.
        Ok(match kind {
            Kind::Character => format!("The character card for {title} is on the screen. The person reads it now"),
            Kind::Chapter => format!("Chapter {number}, \"{title}\", is on the screen. The person reads it now; call game_wait for their answer"),
            Kind::Ending => {
                self.push(Event::Ended);
                self.autosave();
                format!("The ending, \"{title}\", is on the screen. The story is over")
            }
        })
    }

    /// The person's answer: a suggestion, their own words, or (to a character card) taking it.
    pub fn person_answer(&mut self, text: &str, pick: Option<usize>, begin: bool) -> Result<(), String> {
        self.story.answer(text, pick, begin)?;
        if let Some(last) = self.answer_seconds.last_mut() {
            *last = Some(self.since.elapsed().as_secs_f32());
        }
        self.since = Instant::now();
        self.push(Event::Answered);
        Ok(())
    }

    /// Ends the story where it stands.
    pub fn stop(&mut self) -> bool {
        if !self.story.stop() {
            return false;
        }
        self.push(Event::Ended);
        self.autosave();
        true
    }

    pub fn status_word(&self) -> &'static str {
        if self.story.stopped {
            "stopped"
        } else if self.story.over() {
            "finished"
        } else {
            "in progress"
        }
    }

    pub fn record(&self) -> Value {
        let mut moves = Vec::new();
        let mut chapters = Vec::new();
        for (i, page) in self.story.pages.iter().enumerate() {
            let what = match page.kind {
                Kind::Character => format!("character: {}", page.title),
                Kind::Chapter => format!("chapter {}: {}", page.number, page.title),
                Kind::Ending => format!("ending: {}", page.title),
            };
            moves.push(json!({
                "ply": moves.len() + 1,
                "by": "model",
                "move": what,
                "seconds": self.seconds.get(i).map(|s| (f64::from(*s) * 10.0).round() / 10.0),
                "reason": self.reasons.get(i).cloned().flatten(),
            }));
            if let Some(answer) = &page.answer {
                moves.push(json!({
                    "ply": moves.len() + 1,
                    "by": "person",
                    "move": if answer.begin { "begin".to_owned() } else { answer.text.clone() },
                    "seconds": self.answer_seconds.get(i).copied().flatten().map(|s| (f64::from(s) * 10.0).round() / 10.0),
                    "reason": null,
                }));
            }
            chapters.push(json!({
                "kind": match page.kind { Kind::Character => "character", Kind::Chapter => "chapter", Kind::Ending => "ending" },
                "number": page.number,
                "title": page.title,
                "place": page.place,
                "goal": page.goal,
                "notes": (!page.notes.is_empty()).then_some(&page.notes),
                "text": page.text,
                "character": page.character.as_ref().map(|c| json!({
                    "name": c.name, "look": c.look, "personality": c.personality, "backstory": c.backstory,
                })),
                "art": page.art.source,
                "options": page.options,
                "answer": page.answer.as_ref().map(|a| json!({"text": a.text, "pick": a.pick.map(|p| p + 1), "begin": a.begin})),
            }));
        }
        let setup = self.story.setup.as_ref().map(|s| {
            json!({
                "world": s.world.id(),
                "world_words": (!s.world_words.is_empty()).then(|| s.world_words.clone()),
                "energy": s.energy.id(),
                "direction": s.direction.map(|d| d + 1),
                "length": s.length.id(),
                "about_me": (!s.about_me.is_empty()).then(|| s.about_me.clone()),
            })
        });
        json!({
            "format": records::FORMAT,
            "game": "visual_novel",
            "id": records::utc(self.started).replace(':', "-"),
            "started": records::utc(self.started),
            "saved": records::utc(SystemTime::now()),
            "players": {
                "person": {"kind": "person", "name": "Person"},
                "model": {
                    "kind": "model",
                    "name": self.model_name(),
                    "model": self.model_id,
                    "client": self.client.as_ref().map(|c| format!("{} {}", c.name, c.version).trim().to_owned()),
                },
            },
            "language": self.story.language,
            "setup": setup,
            "status": self.status_word(),
            "result": "*",
            "chapters": chapters,
            "moves": moves,
            "analysis": null,
        })
    }

    fn autosave(&mut self) {
        if let Some(store) = &self.store
            && !self.story.pages.is_empty()
        {
            let _ = store.save(&self.record());
        }
    }

    pub fn save_record(&mut self) -> Result<PathBuf, String> {
        let Some(store) = self.store.clone() else {
            return Err("this session keeps no records".to_owned());
        };
        let path = store.save(&self.record()).map_err(|e| e.to_string())?;
        self.push(Event::Saved(path.clone()));
        Ok(path)
    }
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    repaint: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

/// A handle on the live story. Clone it freely.
#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

/// The locked state; dropping it after a change wakes waiters and asks for a repaint.
pub struct Guard<'a> {
    guard: Option<MutexGuard<'a, State>>,
    shared: &'a Shared,
    version: u64,
}

impl std::ops::Deref for Guard<'_> {
    type Target = State;
    fn deref(&self) -> &State {
        self.guard.as_ref().expect("held until drop")
    }
}

impl std::ops::DerefMut for Guard<'_> {
    fn deref_mut(&mut self) -> &mut State {
        self.guard.as_mut().expect("held until drop")
    }
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let changed = self.guard.as_ref().is_some_and(|g| g.version != self.version);
        self.guard = None;
        if changed {
            self.shared.changed.notify_all();
            if let Some(repaint) = self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                repaint();
            }
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Session::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session { shared: Arc::new(Shared { state: Mutex::new(State::new()), changed: Condvar::new(), repaint: Mutex::new(None) }) }
    }

    pub fn lock(&self) -> Guard<'_> {
        let guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        Guard { version: guard.version, guard: Some(guard), shared: &self.shared }
    }

    pub fn on_change(&self, repaint: impl Fn() + Send + Sync + 'static) {
        *self.shared.repaint.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(repaint));
    }

    pub fn wait_until(&self, timeout: Duration, ready: impl Fn(&State) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if ready(&guard) {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            guard = self.shared.changed.wait_timeout(guard, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    pub fn client_seen(&self, introduced: Option<(&str, &str)>) {
        let mut state = self.lock();
        let was_present = state.model_present();
        match (introduced, state.client.as_mut()) {
            (Some((name, version)), _) => {
                state.client = Some(Client { name: name.to_owned(), version: version.to_owned(), last_seen: Instant::now() });
            }
            (None, Some(client)) => client.last_seen = Instant::now(),
            (None, None) => {
                state.client = Some(Client { name: "unknown".to_owned(), version: String::new(), last_seen: Instant::now() });
            }
        }
        if !was_present || introduced.is_some() {
            state.version += 1;
        }
    }
}
