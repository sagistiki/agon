//! Flash as a game the hub serves: the model looks at the frame and plays short timed moves of
//! presses and clicks, which the window plays for it (see `pilot`).

use std::io::Cursor;
use std::path::PathBuf;
use std::time::Duration;

use game_mcp::arg_str;
use game_mcp::hub::{Action, GameInfo, LiveGame};
use game_mcp::records::Store;
use serde_json::{Value, json};

use crate::session::{Session, State};

pub const INFO: GameInfo = GameInfo {
    id: "flash",
    title: "Flash",
    about: "Your own Flash games, played here.",
    ready: true,
};

pub struct FlashGame {
    pub session: Session,
}

impl FlashGame {
    pub fn new(session: Session) -> FlashGame {
        FlashGame { session }
    }
}

const HOW: &str = "A move is steps separated by ';', short: `Right` taps a key, `Right 300` holds it 300 ms, `Left+Up` keys together, `Left x3` three taps, `196,210` clicks there (the pointer rests a moment first, so menus that open on hover open; the stage's own pixels, 0,0 top left), `hover 196 210` only rests there, `500` waits, `settle` runs until the screen stops changing, `type hi` types, `note …` keeps a line in this game's notes for next time (up to 10 s of steps a move; game_help flash has the rest). Every move comes back with the new frame, the pointer drawn on it, so you need no game_picture between moves. Leave out `reason` here: it only slows you down.";

/// The state as the model reads it.
pub fn describe(state: &State) -> String {
    let Some(movie) = &state.movie else {
        let files = if state.files.is_empty() {
            "Their Flash folder is empty for now.".to_owned()
        } else {
            format!("Their Flash games: {}.", state.files.join(", "))
        };
        return format!("No Flash game is open at the window. The person picks one there. {files}");
    };
    // After a move: one short line, the frame comes with it.
    if let Some((words, _)) = &state.done {
        return format!(
            "{}, {}×{}, {}. Last: {}.",
            movie.name,
            movie.stage.0,
            movie.stage.1,
            if state.seated() { "waiting for your next move" } else { "running" },
            words.join("; ")
        );
    }
    let mut out = format!(
        "Flash game: {} (ActionScript {}), stage {}×{} pixels.\n",
        movie.name,
        if movie.as3 { "3" } else { "1 or 2" },
        movie.stage.0,
        movie.stage.1
    );
    out.push_str(if state.seated() {
        "The game is paused while you think; it runs only while your move plays.\n"
    } else {
        "The game runs on its own.\n"
    });
    out.push_str("Look with game_picture once, then play.\n");
    out.push_str(HOW);
    if let Some(notes) = state.notes() {
        out.push_str(&format!("\n\nYour notes from earlier plays of {}:\n{notes}", movie.name));
    }
    out
}

fn blank_png() -> Vec<u8> {
    let mut png = Vec::new();
    let image = image::RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255]));
    let _ = image::DynamicImage::ImageRgba8(image).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png);
    png
}

impl LiveGame for FlashGame {
    fn info(&self) -> GameInfo {
        INFO
    }

    fn help(&self) -> &'static str {
        include_str!("../../../../skills/agon/tree/games/flash.md")
    }

    fn state(&self) -> String {
        describe(&self.session.lock())
    }

    fn picture(&self, _size: u32) -> (String, Vec<u8>) {
        let stage = self.session.lock().movie.as_ref().map(|m| (m.name.clone(), m.stage));
        let Some((name, (w, h))) = stage else {
            return (describe(&self.session.lock()), blank_png());
        };
        match self.session.look(Duration::from_secs(6)) {
            Ok(png) => {
                let k = (1024.0 / w.max(h).max(1) as f64).min(1.0);
                let words = if k < 1.0 {
                    format!(
                        "{name} now. The picture is the stage scaled by {k:.3}: divide its pixels by that for the stage's own ({w}×{h}), which moves use."
                    )
                } else {
                    format!("{name} now, at the stage's own size, {w}×{h}: moves use these pixels, 0,0 at the top left.")
                };
                (words, png)
            }
            Err(e) => (e, blank_png()),
        }
    }

    fn start(&self, options: &Value) -> Result<String, String> {
        let mut state = self.session.lock();
        let given = |key: &str| arg_str(options, key).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect::<String>());
        state.model_id = given("model");
        state.model_label = given("name").or_else(|| state.model_id.clone());
        state.done = None;
        state.version += 1;
        Ok(match &state.movie {
            Some(movie) => {
                let mut said = format!(
                    "You sit at the Flash game at the window: {}. It waits while you think. Look with game_picture once; after that every game_move brings the new frame back.",
                    movie.name
                );
                if let Some(notes) = state.notes() {
                    said.push_str(&format!("\n\nYour notes from earlier plays of it:\n{notes}"));
                }
                said
            }
            None => "You sit at Flash. No game is open yet: the person picks one at the window.".to_owned(),
        })
    }

    fn play(&self, text: &str, _reason: Option<&str>) -> Result<String, String> {
        let mut script = crate::script::parse(text)?;
        if self.session.lock().movie.is_none() {
            return Err(describe(&self.session.lock()));
        }
        let notes = std::mem::take(&mut script.notes);
        if !notes.is_empty() {
            self.session.lock().add_notes(&notes)?;
        }
        if script.parts.is_empty() {
            let n = notes.len();
            return Ok(format!("{n} line{} kept in this game's notes; no game time passed", if n == 1 { "" } else { "s" }));
        }
        let played = self.session.act(script)?;
        Ok(if notes.is_empty() { played } else { format!("{played}; noted") })
    }

    /// No turns: there is never anything to wait for.
    fn wait(&self, _timeout: Duration) -> bool {
        true
    }

    fn actions(&self) -> Vec<Action> {
        Vec::new()
    }

    fn act(&self, _action: &str) -> Result<String, String> {
        Err("Flash has no actions: every press and click is a game_move.".into())
    }

    fn picture_after_move(&self) -> bool {
        true
    }

    fn record(&self) -> Value {
        let state = self.session.lock();
        json!({
            "game": "flash",
            "movie": state.movie.as_ref().map(|m| m.name.clone()),
            "moves": state.moves,
        })
    }

    fn save(&self) -> Result<PathBuf, String> {
        Err("Flash games are not kept as records; the game keeps its own saves.".into())
    }

    fn store(&self) -> Option<Store> {
        None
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
        state.done = None;
        state.version += 1;
        drop(state);
        self.session.changed();
    }
}
