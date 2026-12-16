//! How a model writes a Flash move, read into presses in time.

use std::time::Duration;

use agon_flash::script::{At, Part, SETTLE, Touch, key_named, parse};
use egui::Key;

#[test]
fn a_jump_to_the_right_is_presses_in_time() {
    let s = parse("hold Right 300; press Up; hold Right 500").unwrap();
    assert_eq!(s.length, Duration::from_millis(300 + 60 + 500));
    let t = s.timeline();
    assert_eq!(t[0], (Duration::ZERO, Touch::KeyDown(Key::ArrowRight)));
    assert_eq!(t[1], (Duration::from_millis(300), Touch::KeyUp(Key::ArrowRight)));
    assert_eq!(t[2], (Duration::from_millis(300), Touch::KeyDown(Key::ArrowUp)));
    assert_eq!(s.words, ["hold → 300 ms", "press ↑", "hold → 500 ms"]);
}

#[test]
fn keys_together_clicks_drags_text_and_waits() {
    let s = parse("press Left+Up\nclick 120 340; drag 10 20 110 20 200; type hi; wait 250").unwrap();
    let t = s.timeline();
    assert!(t.contains(&(Duration::ZERO, Touch::KeyDown(Key::ArrowLeft))));
    assert!(t.contains(&(Duration::ZERO, Touch::KeyDown(Key::ArrowUp))));
    assert!(t.iter().any(|(_, t)| matches!(t, Touch::MouseDown(a, false) if a.x == 120.0 && a.y == 340.0)));
    assert!(t.iter().any(|(_, t)| matches!(t, Touch::MouseUp(a, false) if a.x == 110.0)));
    assert!(t.iter().any(|(_, t)| *t == Touch::Text("hi".into())));
    // A click rests the pointer 80 ms before it presses.
    assert_eq!(s.length, Duration::from_millis(60 + 80 + 50 + 200 + 60 + 250));
}

#[test]
fn key_names_a_model_may_write() {
    for (name, key) in [("space", Key::Space), ("Enter", Key::Enter), ("esc", Key::Escape), ("a", Key::A), ("Z", Key::Z), ("7", Key::Num7), ("f5", Key::F5), ("Shift", Key::ShiftLeft), ("ctrl", Key::ControlLeft)] {
        assert_eq!(key_named(name), Some(key), "{name}");
    }
    assert_eq!(key_named("f13"), None);
    assert_eq!(key_named("jumpkey"), None);
}

#[test]
fn mistakes_are_said_in_a_line() {
    assert!(parse("").unwrap_err().contains("empty"));
    assert!(parse("jump").unwrap_err().contains("not a step"));
    assert!(parse("press Banana").unwrap_err().contains("'Banana' is not a key"));
    assert!(parse("hold Right").unwrap_err().contains("ms"));
    assert!(parse("click 10").unwrap_err().contains("y is missing"));
    assert!(parse("wait 20000").unwrap_err().contains("0 to 10000"));
    assert!(parse("hold Right 6000; hold Left 6000").unwrap_err().contains("10 seconds at most"));
}

#[test]
fn the_short_way_reads_as_the_long_one() {
    let short = parse("Right 300; Up; Right 500").unwrap();
    let long = parse("hold Right 300; press Up; hold Right 500").unwrap();
    assert_eq!(short, long);
    assert_eq!(parse("Left x3").unwrap(), parse("press Left; press Left; press Left").unwrap());
    assert_eq!(parse("Down 600").unwrap(), parse("hold Down 600").unwrap());
    assert_eq!(parse("Down").unwrap(), parse("press Down").unwrap());
    assert_eq!(parse("196,210; 500").unwrap(), parse("click 196 210; wait 500").unwrap());
    assert_eq!(parse("Left+Up").unwrap(), parse("press Left+Up").unwrap());
    // The verbs still work, `up Shift` lets go of Shift.
    assert_eq!(parse("down Shift; Right 200; up Shift").unwrap().timeline().last(), Some(&(Duration::from_millis(200), Touch::KeyUp(Key::ShiftLeft))));
    assert!(parse("Left x30").unwrap_err().contains("1 to 20"));
    assert!(parse("fly").unwrap_err().contains("not a step or a key"));
}

#[test]
fn hover_rests_the_pointer_and_a_click_rests_before_it_presses() {
    let s = parse("hover 10 20; click 30 40").unwrap();
    let t = s.timeline();
    assert_eq!(t[0], (Duration::ZERO, Touch::MouseMove(At { x: 10.0, y: 20.0 })));
    let at = At { x: 30.0, y: 40.0 };
    assert!(t.contains(&(Duration::from_millis(300), Touch::MouseMove(at))), "{t:?}");
    assert!(t.contains(&(Duration::from_millis(380), Touch::MouseDown(at, false))), "{t:?}");
    assert_eq!(s.words, ["hover 10,20", "click 30,40"]);
}

#[test]
fn settle_and_notes() {
    let s = parse("30,40; settle; Space; note the sword opens a menu on hover").unwrap();
    assert!(matches!(&s.parts[..], [Part::Timed { .. }, Part::Settle(d), Part::Timed { .. }] if *d == SETTLE), "{:?}", s.parts);
    assert_eq!(s.notes, ["the sword opens a menu on hover"]);
    assert_eq!(s.words, ["click 30,40", "settle", "press Space"]);
    assert_eq!(parse("settle 2000").unwrap().parts, vec![Part::Settle(Duration::from_millis(2000))]);
    assert_eq!(parse("settle 9000").unwrap().parts, vec![Part::Settle(Duration::from_secs(5))], "5 s at most");
    let only = parse("note QUICK attacks win early fights").unwrap();
    assert!(only.parts.is_empty() && only.notes.len() == 1, "a note alone plays nothing");
}
