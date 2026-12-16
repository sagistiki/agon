//! A model plays a Flash movie through the game the hub serves, while a window (a thread here,
//! drawing offscreen) runs Ruffle: it sits, the game waits for it, it looks, it moves, and when
//! it leaves the game runs on. Silent.

use std::time::{Duration, Instant};

use agon_flash::live::FlashGame;
use agon_flash::movie::Viewport;
use agon_flash::runner::{Command, Runner};
use agon_flash::session::Session;
use game_mcp::hub::LiveGame;
use serde_json::json;

mod common;
use common::{device, ruffle_test};

/// Waits until `ready` holds, at most two seconds.
fn until(session: &Session, ready: impl Fn(&agon_flash::session::State) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if ready(&session.lock()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn a_model_sits_looks_moves_and_leaves() {
    let Some(dir) = ruffle_test("from_shumway/acid/acid-gradient") else { return };
    if device().is_none() {
        return;
    }
    let session = Session::new();
    let notes = std::env::temp_dir().join(format!("agon-flash-notes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&notes);
    session.lock().notes_dir = Some(notes.clone());
    // Flash's own thread, with no window at all: it answers the model by itself.
    let gpu = device().unwrap();
    let runner = Runner::start(move || gpu.clone(), session.clone(), || {});
    runner.send(Command::Open {
        path: dir.join("test.swf"),
        viewport: Viewport { width: 550, height: 400, scale: 1.0 },
        sound: None,
        saves: None,
    });
    assert!(until(&session, |s| s.movie.is_some()), "the window tells which game is open");
    let game = FlashGame::new(session.clone());
    assert!(game.state().contains("runs on its own"));
    assert!(until(&session, |s| s.movie.as_ref().is_some_and(|m| m.playing)), "the person's game plays");

    // The model sits: the game waits for it.
    let said = game.start(&json!({"name": "Tester"})).unwrap();
    assert!(said.contains("You sit at the Flash game") && said.contains("test"), "{said}");
    game.seen(Some(("claude-code", "2.1")));
    assert_eq!(game.model_name(), "Tester");
    assert!(until(&session, |s| s.movie.as_ref().is_some_and(|m| !m.playing)), "paused while the model thinks");
    let state = game.state();
    assert!(state.contains("stage") && state.contains("paused while you think") && state.contains("`Right 300` holds"), "{state}");
    assert!(runner.display().texture.is_some(), "the window has a texture to show");

    // It looks: the stage at its own size, as PNG.
    let (words, png) = game.picture(512);
    let image = image::load_from_memory(&png).expect("a PNG");
    let stage = session.lock().movie.as_ref().unwrap().stage;
    assert_eq!((image.width(), image.height()), stage, "{words}");
    assert!(words.contains("own size"), "{words}");

    // It moves: the move plays in time, then the game waits again.
    let said = game.play("Space; 100,100; 200", None).unwrap();
    assert!(said.starts_with("press Space; click 100,100; wait 200 ms ("), "{said}");
    // The move's own time and a tenth after it: 60 + 80 (the pointer rests) + 50 + 200 + 100 ms,
    // in frames of real time.
    let seconds: f64 = said.split(" s)").next().unwrap().rsplit('(').next().unwrap().parse().unwrap();
    assert!((0.48..0.6).contains(&seconds), "{said}");
    assert!(!session.lock().movie.as_ref().unwrap().playing);
    let state = game.state();
    assert!(state.contains("waiting for your next move. Last: press Space; click 100,100; wait 200 ms."), "{state}");
    assert!(state.len() < 120, "after a move the state is one short line: {state}");
    assert!(game.picture_after_move(), "the frame goes back with every move");
    assert!(game.play("jump", None).unwrap_err().contains("not a step"));

    // It hovers: the pointer rests there, and is drawn where it is in the picture it gets.
    let said = game.play("hover 101 101", None).unwrap();
    assert!(said.starts_with("hover 101,101 ("), "{said}");
    let (_, png) = game.picture(512);
    let image = image::load_from_memory(&png).unwrap().to_rgba8();
    let inside = image.get_pixel(102, 109).0;
    let edge = image.get_pixel(100, 104).0;
    assert_eq!(inside, [255, 255, 255, 255], "the pointer is white inside");
    assert_eq!(edge, [0, 0, 0, 255], "and edged in black");

    // It settles: on a still screen that takes a moment, not the 3 s at most.
    let said = game.play("settle", None).unwrap();
    let seconds: f64 = said.split(" s)").next().unwrap().rsplit('(').next().unwrap().parse().unwrap();
    assert!(seconds < 0.6, "{said}");
    assert!(!said.contains("still moving"), "{said}");

    // It keeps a note; the next time it sits down the note is there.
    let said = game.play("note QUICK wins the first fights", None).unwrap();
    assert!(said.contains("kept in this game's notes"), "{said}");
    let again = game.start(&json!({})).unwrap();
    assert!(again.contains("Your notes from earlier plays") && again.contains("- QUICK wins the first fights"), "{again}");

    // It leaves (the ✕, confirmed): the game runs on its own.
    game.forget();
    assert!(until(&session, |s| s.movie.as_ref().is_some_and(|m| m.playing)), "the game runs again");

    // The person closes it: the window has nothing to show, the model is told.
    runner.send(Command::Close);
    assert!(until(&session, |s| s.movie.is_none()));
    assert!(runner.display().name.is_none());
    let _ = std::fs::remove_dir_all(&notes);
}

#[test]
fn with_no_game_open_the_model_is_told_and_shown_the_files() {
    let session = Session::new();
    session.lock().files = vec!["2048".into(), "doom".into()];
    let game = FlashGame::new(session.clone());
    let said = game.start(&json!({})).unwrap();
    assert!(said.contains("No game is open yet"), "{said}");
    assert!(game.state().contains("Their Flash games: 2048, doom."));
    assert!(game.play("press Space", None).unwrap_err().contains("No Flash game is open"));
    assert!(game.wait(Duration::from_secs(5)), "no turns to wait for");
}
