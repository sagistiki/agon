//! The person's input reaches the movie as Ruffle's own player would send it.

use agon_flash::keys::{Input, descriptor};
use egui::{Event, Key, Modifiers, PointerButton, Rect, pos2};
use ruffle_core::PlayerEvent;
use ruffle_core::events::{LogicalKey, MouseButton, NamedKey, PhysicalKey};

fn key(k: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key { key: k, physical_key: Some(k), pressed, repeat: false, modifiers }
}

#[test]
fn letters_arrows_and_space_are_named_as_ruffle_names_them() {
    let a = descriptor(Key::A, false).unwrap();
    assert_eq!((a.physical_key, a.logical_key), (PhysicalKey::KeyA, LogicalKey::Character('a')));
    assert_eq!(descriptor(Key::A, true).unwrap().logical_key, LogicalKey::Character('A'));
    let left = descriptor(Key::ArrowLeft, false).unwrap();
    assert_eq!((left.physical_key, left.logical_key), (PhysicalKey::ArrowLeft, LogicalKey::Named(NamedKey::ArrowLeft)));
    assert_eq!(descriptor(Key::Space, false).unwrap().logical_key, LogicalKey::Character(' '));
    assert_eq!(descriptor(Key::Num7, false).unwrap().physical_key, PhysicalKey::Digit7);
    assert_eq!(descriptor(Key::F5, false).unwrap().logical_key, LogicalKey::Named(NamedKey::F5));
}

#[test]
fn a_click_lands_in_the_movies_own_pixels() {
    let mut input = Input::default();
    let area = Rect::from_min_size(pos2(100.0, 50.0), egui::vec2(275.0, 200.0));
    let events = [
        Event::PointerMoved(pos2(110.0, 60.0)),
        Event::PointerButton { pos: pos2(110.0, 60.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: pos2(500.0, 60.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ];
    let out = input.events(&events, Modifiers::NONE, area, 2.0, true);
    assert!(matches!(out[0], PlayerEvent::MouseMove { x, y } if x == 20.0 && y == 20.0), "{out:?}");
    assert!(matches!(out[1], PlayerEvent::MouseDown { x, y, button: MouseButton::Left, .. } if x == 20.0 && y == 20.0));
    // Let go outside the movie: the movie still hears it, so nothing stays pressed.
    assert!(matches!(out[2], PlayerEvent::MouseUp { button: MouseButton::Left, .. }));
}

#[test]
fn a_click_outside_the_movie_is_not_the_movies() {
    let mut input = Input::default();
    let area = Rect::from_min_size(pos2(100.0, 50.0), egui::vec2(275.0, 200.0));
    let events = [Event::PointerButton { pos: pos2(10.0, 10.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }];
    assert!(input.events(&events, Modifiers::NONE, area, 1.0, true).is_empty());
}

#[test]
fn keys_go_down_and_up_and_none_stay_held_when_the_movie_loses_the_keyboard() {
    let mut input = Input::default();
    let area = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
    let out = input.events(&[key(Key::ArrowRight, true, Modifiers::NONE), key(Key::Space, true, Modifiers::NONE)], Modifiers::NONE, area, 1.0, true);
    let downs = out.iter().filter(|e| matches!(e, PlayerEvent::KeyDown { .. })).count();
    assert_eq!(downs, 2, "{out:?}");
    assert!(out.iter().any(|e| matches!(e, PlayerEvent::TextControl { .. })), "the arrow also moves a text cursor");
    let out = input.events(&[], Modifiers::NONE, area, 1.0, false);
    let ups = out.iter().filter(|e| matches!(e, PlayerEvent::KeyUp { .. })).count();
    assert_eq!(ups, 2, "both let go: {out:?}");
}

#[test]
fn shift_held_as_a_modifier_reaches_the_movie_as_a_key() {
    let mut input = Input::default();
    let area = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
    let out = input.events(&[], Modifiers::SHIFT, area, 1.0, true);
    assert!(matches!(&out[..], [PlayerEvent::KeyDown { key }] if key.physical_key == PhysicalKey::ShiftLeft), "{out:?}");
    assert!(input.events(&[], Modifiers::SHIFT, area, 1.0, true).is_empty(), "not again while held");
    let out = input.events(&[], Modifiers::NONE, area, 1.0, true);
    assert!(matches!(&out[..], [PlayerEvent::KeyUp { .. }]), "{out:?}");
}

#[test]
fn typed_text_reaches_a_text_field() {
    let mut input = Input::default();
    let area = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
    let out = input.events(&[Event::Text("Hi".into())], Modifiers::NONE, area, 1.0, true);
    assert!(matches!(out[..], [PlayerEvent::TextInput { codepoint: 'H' }, PlayerEvent::TextInput { codepoint: 'i' }]));
}
