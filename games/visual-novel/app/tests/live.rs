//! The model's side of the visual novel: opening in the person's language, the order of play,
//! what it reads, refusals that change nothing, a whole story into the record.

use agon_novel::live::NovelGame;
use agon_novel::session::Session;
use game_mcp::hub::LiveGame;
use game_mcp::records::Store;
use novel_core::{Energy, Length, Setup, World};
use serde_json::json;

pub const CHARACTER: &str = "character
name: נועה
look: נמוכה, מעיל גשם צהוב, מפתח נחושת על חוט.
personality: סקרנית, עקשנית, טובה לזרים.
backstory: גדלה אצל סבתה במגדלור.
art:
   .--.
  ( o o )
   \\_-_/
colors:
.-\\/_ Y ; o s
options:
1. שתהיה מבוגרת יותר
2. תן לה כלב
3. שתבוא מהעיר";

pub fn chapter(title: &str) -> String {
    format!(
        "chapter
title: {title}
text: הסירה של נועה נגעה בחול רגע לפני שהגאות התהפכה. למעלה, באור המגדלור, משהו זז: צל שלא היה שם אתמול.
art:
     _/\\_
    /____\\ ===----
    |[**]|=====------
~~~~|    |~~~~~~~~~~~~~
colors:
_/\\| w ; []* Y ; = Y ; - y ; ~ b
options:
1. לעלות במדרגות בשקט
2. לקרוא לצל מלמטה
3. לבדוק למה המפתח מתחמם"
    )
}

fn game() -> (Session, NovelGame) {
    let session = Session::new();
    let game = NovelGame::new(session.clone());
    game.start(&json!({"setup": "language he", "name": "Tester"})).unwrap();
    game.seen(Some(("claude-code", "2.1")));
    (session, game)
}

#[test]
fn the_story_waits_for_the_person_to_choose() {
    let (session, game) = game();
    let state = game.state();
    assert!(state.contains("Hebrew") && state.contains("choosing the world"), "{state}");
    assert!(!game.wait(std::time::Duration::from_millis(30)), "nothing for the model yet");
    assert!(game.play(CHARACTER, None).unwrap_err().contains("choosing"));
    session
        .lock()
        .choose(Setup { world: World::Haunted, energy: Energy::Mystery, direction: Some(0), length: Length::Short, ..Setup::default() })
        .unwrap();
    assert!(game.wait(std::time::Duration::from_millis(30)));
    let state = game.state();
    assert!(state.contains("Haunted Town") && state.contains("A letter from the dead") && state.contains("about 6 chapters"), "{state}");
    assert!(state.contains("create the person's own character") && state.contains("personality:"), "{state}");
}

#[test]
fn a_setup_from_the_model_skips_the_choosing() {
    let session = Session::new();
    let game = NovelGame::new(session.clone());
    let said = game.start(&json!({"setup": "language he; world fog; energy light"})).unwrap();
    assert!(said.contains("create the person's character"), "{said}");
    assert!(game.play(CHARACTER, None).is_ok());
    assert!(game.start(&json!({"setup": "world moon"})).unwrap_err().contains("no world"));
}

#[test]
fn a_whole_story_through_the_tools() {
    let (session, game) = game();
    let dir = std::env::temp_dir().join(format!("agon-novel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    session.lock().store = Some(Store::new(&dir));
    session.lock().choose(Setup::default()).unwrap();
    // A broken move changes nothing and says why.
    let broken = game.play("chapter\ntitle: x", None).unwrap_err();
    assert!(broken.contains("needs 'text:'"), "{broken}");
    let wide = CHARACTER.replace("   .--.", &format!("   {}", "-".repeat(70)));
    assert!(game.play(&wide, None).unwrap_err().contains("columns wide"));
    assert!(session.lock().story.pages.is_empty());

    game.play(CHARACTER, Some("A keeper's granddaughter fits the lighthouse.")).unwrap();
    assert!(game.play(&chapter("Too soon"), None).unwrap_err().contains("person's turn"));
    session.lock().person_answer("", Some(1), false).unwrap();
    assert!(game.state().contains("The person answered: \"תן לה כלב\""), "{}", game.state());
    game.play(CHARACTER, None).unwrap();
    session.lock().person_answer("", None, true).unwrap();
    assert!(game.state().contains("took this character"));
    for n in 1..=4 {
        let said = game.play(&chapter(&format!("פרק {n}")), None).unwrap();
        assert!(said.contains(&format!("Chapter {n}")), "{said}");
        session.lock().person_answer("אני עולה במדרגות", None, false).unwrap();
    }
    let state = game.state();
    assert!(state.contains("1. פרק 1.") && state.contains("4. פרק 4: הסירה"), "the early chapters by title, the last in full: {state}");
    let (words, png) = game.picture(400);
    assert!(words.contains("chapter 4") && png.starts_with(b"\x89PNG"), "{words}");
    game.play("ending\ntitle: הביתה\ntext: והאור נשאר דולק.\nart:\n  *\ncolors:\n* Y", None).unwrap();
    assert!(session.lock().finished());
    assert!(game.actions().is_empty());
    let record = game.record();
    assert_eq!(record["game"], "visual_novel");
    assert_eq!(record["language"], "he");
    assert_eq!(record["chapters"].as_array().unwrap().len(), 7);
    assert_eq!(record["chapters"][0]["answer"]["pick"], 2);
    assert_eq!(record["moves"].as_array().unwrap().len(), 13);
    assert!(record["chapters"][2]["art"].as_str().unwrap().contains("[**]"));
    assert!(dir.read_dir().is_ok_and(|mut d| d.next().is_some()), "the ending saves the story");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_help_page_shows_a_move_that_reads() {
    let (_, game) = game();
    let help = game.help();
    let block = help.split("```").nth(1).expect("an example");
    novel_core::parse(block).unwrap_or_else(|e| panic!("the example reads: {e}"));
    for word in ["strategy", "you should play", "good move is"] {
        assert!(!help.to_lowercase().contains(word));
    }
}
