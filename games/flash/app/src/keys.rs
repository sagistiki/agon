//! The person's keys, clicks and pointer, put the way Ruffle takes them.

use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect};
use ruffle_core::PlayerEvent;
use ruffle_core::events::{
    KeyDescriptor, KeyLocation, LogicalKey, MouseButton, MouseWheelDelta, NamedKey, PhysicalKey, TextControlCode,
};

const LETTERS: [(Key, PhysicalKey); 26] = [
    (Key::A, PhysicalKey::KeyA),
    (Key::B, PhysicalKey::KeyB),
    (Key::C, PhysicalKey::KeyC),
    (Key::D, PhysicalKey::KeyD),
    (Key::E, PhysicalKey::KeyE),
    (Key::F, PhysicalKey::KeyF),
    (Key::G, PhysicalKey::KeyG),
    (Key::H, PhysicalKey::KeyH),
    (Key::I, PhysicalKey::KeyI),
    (Key::J, PhysicalKey::KeyJ),
    (Key::K, PhysicalKey::KeyK),
    (Key::L, PhysicalKey::KeyL),
    (Key::M, PhysicalKey::KeyM),
    (Key::N, PhysicalKey::KeyN),
    (Key::O, PhysicalKey::KeyO),
    (Key::P, PhysicalKey::KeyP),
    (Key::Q, PhysicalKey::KeyQ),
    (Key::R, PhysicalKey::KeyR),
    (Key::S, PhysicalKey::KeyS),
    (Key::T, PhysicalKey::KeyT),
    (Key::U, PhysicalKey::KeyU),
    (Key::V, PhysicalKey::KeyV),
    (Key::W, PhysicalKey::KeyW),
    (Key::X, PhysicalKey::KeyX),
    (Key::Y, PhysicalKey::KeyY),
    (Key::Z, PhysicalKey::KeyZ),
];

const DIGITS: [(Key, PhysicalKey); 10] = [
    (Key::Num0, PhysicalKey::Digit0),
    (Key::Num1, PhysicalKey::Digit1),
    (Key::Num2, PhysicalKey::Digit2),
    (Key::Num3, PhysicalKey::Digit3),
    (Key::Num4, PhysicalKey::Digit4),
    (Key::Num5, PhysicalKey::Digit5),
    (Key::Num6, PhysicalKey::Digit6),
    (Key::Num7, PhysicalKey::Digit7),
    (Key::Num8, PhysicalKey::Digit8),
    (Key::Num9, PhysicalKey::Digit9),
];

const FUNCTIONS: [(Key, PhysicalKey, NamedKey); 12] = [
    (Key::F1, PhysicalKey::F1, NamedKey::F1),
    (Key::F2, PhysicalKey::F2, NamedKey::F2),
    (Key::F3, PhysicalKey::F3, NamedKey::F3),
    (Key::F4, PhysicalKey::F4, NamedKey::F4),
    (Key::F5, PhysicalKey::F5, NamedKey::F5),
    (Key::F6, PhysicalKey::F6, NamedKey::F6),
    (Key::F7, PhysicalKey::F7, NamedKey::F7),
    (Key::F8, PhysicalKey::F8, NamedKey::F8),
    (Key::F9, PhysicalKey::F9, NamedKey::F9),
    (Key::F10, PhysicalKey::F10, NamedKey::F10),
    (Key::F11, PhysicalKey::F11, NamedKey::F11),
    (Key::F12, PhysicalKey::F12, NamedKey::F12),
];

/// One key as Ruffle names it. `shift` picks a letter's case.
pub fn descriptor(key: Key, shift: bool) -> Option<KeyDescriptor> {
    use KeyLocation::{Left, Right, Standard};
    use NamedKey as N;
    use PhysicalKey as P;
    let named = |physical: PhysicalKey, name: NamedKey| (physical, LogicalKey::Named(name), Standard);
    let ch = |physical: PhysicalKey, c: char| (physical, LogicalKey::Character(c), Standard);
    if let Some(i) = LETTERS.iter().position(|(k, _)| *k == key) {
        let c = (b'a' + i as u8) as char;
        let c = if shift { c.to_ascii_uppercase() } else { c };
        return Some(KeyDescriptor { physical_key: LETTERS[i].1, logical_key: LogicalKey::Character(c), key_location: Standard });
    }
    if let Some(i) = DIGITS.iter().position(|(k, _)| *k == key) {
        let c = (b'0' + i as u8) as char;
        return Some(KeyDescriptor { physical_key: DIGITS[i].1, logical_key: LogicalKey::Character(c), key_location: Standard });
    }
    if let Some((_, physical, name)) = FUNCTIONS.iter().find(|(k, _, _)| *k == key) {
        return Some(KeyDescriptor { physical_key: *physical, logical_key: LogicalKey::Named(*name), key_location: Standard });
    }
    let (physical_key, logical_key, key_location) = match key {
        Key::ArrowDown => named(P::ArrowDown, N::ArrowDown),
        Key::ArrowLeft => named(P::ArrowLeft, N::ArrowLeft),
        Key::ArrowRight => named(P::ArrowRight, N::ArrowRight),
        Key::ArrowUp => named(P::ArrowUp, N::ArrowUp),
        Key::Escape => named(P::Escape, N::Escape),
        Key::Tab => named(P::Tab, N::Tab),
        Key::Backspace => named(P::Backspace, N::Backspace),
        Key::Enter => named(P::Enter, N::Enter),
        Key::Insert => named(P::Insert, N::Insert),
        Key::Delete => named(P::Delete, N::Delete),
        Key::Home => named(P::Home, N::Home),
        Key::End => named(P::End, N::End),
        Key::PageUp => named(P::PageUp, N::PageUp),
        Key::PageDown => named(P::PageDown, N::PageDown),
        Key::CapsLock => named(P::CapsLock, N::CapsLock),
        Key::Pause => named(P::Pause, N::Pause),
        Key::Space => ch(P::Space, ' '),
        Key::Comma => ch(P::Comma, ','),
        Key::Period => ch(P::Period, '.'),
        Key::Slash => ch(P::Slash, '/'),
        Key::Questionmark => ch(P::Slash, '?'),
        Key::Backslash => ch(P::Backslash, '\\'),
        Key::Pipe => ch(P::Backslash, '|'),
        Key::Semicolon => ch(P::Semicolon, ';'),
        Key::Colon => ch(P::Semicolon, ':'),
        Key::Quote => ch(P::Quote, '\''),
        Key::OpenBracket => ch(P::BracketLeft, '['),
        Key::OpenCurlyBracket => ch(P::BracketLeft, '{'),
        Key::CloseBracket => ch(P::BracketRight, ']'),
        Key::CloseCurlyBracket => ch(P::BracketRight, '}'),
        Key::Backtick => ch(P::Backquote, '`'),
        Key::Minus => ch(P::Minus, '-'),
        Key::Equals => ch(P::Equal, '='),
        Key::Plus => ch(P::Equal, '+'),
        Key::Exclamationmark => ch(P::Digit1, '!'),
        Key::ShiftLeft => (P::ShiftLeft, LogicalKey::Named(N::Shift), Left),
        Key::ShiftRight => (P::ShiftRight, LogicalKey::Named(N::Shift), Right),
        Key::ControlLeft => (P::ControlLeft, LogicalKey::Named(N::Control), Left),
        Key::ControlRight => (P::ControlRight, LogicalKey::Named(N::Control), Right),
        Key::AltLeft => (P::AltLeft, LogicalKey::Named(N::Alt), Left),
        Key::AltRight => (P::AltRight, LogicalKey::Named(N::Alt), Right),
        Key::SuperLeft => (P::SuperLeft, LogicalKey::Named(N::Super), Left),
        Key::SuperRight => (P::SuperRight, LogicalKey::Named(N::Super), Right),
        _ => return None,
    };
    Some(KeyDescriptor { physical_key, logical_key, key_location })
}

/// What a press does inside a text field of the movie, as Ruffle's own player sends it.
fn text_control(key: Key, modifiers: Modifiers) -> Option<TextControlCode> {
    let word = modifiers.alt;
    let line = modifiers.command;
    Some(match (key, modifiers.shift) {
        (Key::Backspace, _) if word => TextControlCode::BackspaceWord,
        (Key::Backspace, _) => TextControlCode::Backspace,
        (Key::Delete, _) if word => TextControlCode::DeleteWord,
        (Key::Delete, _) => TextControlCode::Delete,
        (Key::Enter, _) => TextControlCode::Enter,
        (Key::ArrowLeft, false) if line => TextControlCode::MoveLeftLine,
        (Key::ArrowLeft, false) if word => TextControlCode::MoveLeftWord,
        (Key::ArrowLeft, false) => TextControlCode::MoveLeft,
        (Key::ArrowLeft, true) if line => TextControlCode::SelectLeftLine,
        (Key::ArrowLeft, true) if word => TextControlCode::SelectLeftWord,
        (Key::ArrowLeft, true) => TextControlCode::SelectLeft,
        (Key::ArrowRight, false) if line => TextControlCode::MoveRightLine,
        (Key::ArrowRight, false) if word => TextControlCode::MoveRightWord,
        (Key::ArrowRight, false) => TextControlCode::MoveRight,
        (Key::ArrowRight, true) if line => TextControlCode::SelectRightLine,
        (Key::ArrowRight, true) if word => TextControlCode::SelectRightWord,
        (Key::ArrowRight, true) => TextControlCode::SelectRight,
        (Key::Home, false) => TextControlCode::MoveLeftDocument,
        (Key::Home, true) => TextControlCode::SelectLeftDocument,
        (Key::End, false) => TextControlCode::MoveRightDocument,
        (Key::End, true) => TextControlCode::SelectRightDocument,
        (Key::A, _) if line => TextControlCode::SelectAll,
        _ => return None,
    })
}

/// Turns the window's input into the movie's, frame by frame, and remembers what is held down
/// so nothing stays pressed when the movie loses the keyboard.
#[derive(Default)]
pub struct Input {
    held: Vec<KeyDescriptor>,
    buttons: Vec<MouseButton>,
    inside: bool,
}

impl Input {
    /// The movie's events for one frame. `area` is where the movie shows, `scale` the physical
    /// pixels per point (the movie's viewport is the area in physical pixels). `keyboard`: the
    /// movie has the keys.
    pub fn events(&mut self, events: &[Event], modifiers: Modifiers, area: Rect, scale: f32, keyboard: bool) -> Vec<PlayerEvent> {
        let mut out = Vec::new();
        let at = |pos: Pos2| (((pos.x - area.min.x) * scale) as f64, ((pos.y - area.min.y) * scale) as f64);
        for event in events {
            match event {
                Event::PointerMoved(pos) => {
                    let inside = area.contains(*pos);
                    if inside || !self.buttons.is_empty() {
                        let (x, y) = at(*pos);
                        out.push(PlayerEvent::MouseMove { x, y });
                    }
                    if self.inside && !inside && self.buttons.is_empty() {
                        out.push(PlayerEvent::MouseLeave);
                    }
                    self.inside = inside;
                }
                Event::PointerGone => {
                    if self.inside {
                        out.push(PlayerEvent::MouseLeave);
                    }
                    self.inside = false;
                }
                Event::PointerButton { pos, button, pressed, .. } => {
                    let button = match button {
                        PointerButton::Primary => MouseButton::Left,
                        PointerButton::Secondary => MouseButton::Right,
                        PointerButton::Middle => MouseButton::Middle,
                        _ => continue,
                    };
                    let (x, y) = at(*pos);
                    if *pressed && area.contains(*pos) {
                        self.buttons.push(button);
                        out.push(PlayerEvent::MouseDown { x, y, button, index: None });
                    } else if !*pressed && let Some(i) = self.buttons.iter().position(|b| *b == button) {
                        self.buttons.remove(i);
                        out.push(PlayerEvent::MouseUp { x, y, button });
                    }
                }
                Event::MouseWheel { unit, delta, .. } if self.inside => {
                    let delta = match unit {
                        MouseWheelUnit::Line | MouseWheelUnit::Page => MouseWheelDelta::Lines(delta.y as f64),
                        MouseWheelUnit::Point => MouseWheelDelta::Pixels((delta.y * scale) as f64),
                    };
                    out.push(PlayerEvent::MouseWheel { delta });
                }
                Event::Key { key, physical_key, pressed, modifiers, .. } if keyboard => {
                    let key = physical_key.unwrap_or(*key);
                    let Some(descriptor) = descriptor(key, modifiers.shift) else { continue };
                    if *pressed {
                        if !self.held.iter().any(|h| h.physical_key == descriptor.physical_key) {
                            self.held.push(descriptor);
                        }
                        out.push(PlayerEvent::KeyDown { key: descriptor });
                        if let Some(code) = text_control(key, *modifiers) {
                            out.push(PlayerEvent::TextControl { code });
                        }
                    } else {
                        self.held.retain(|h| h.physical_key != descriptor.physical_key);
                        out.push(PlayerEvent::KeyUp { key: descriptor });
                    }
                }
                Event::Text(text) if keyboard => {
                    for codepoint in text.chars().filter(|c| !c.is_control()) {
                        out.push(PlayerEvent::TextInput { codepoint });
                    }
                }
                _ => {}
            }
        }
        if keyboard {
            // Shift, Control and Alt, when the window gives them only as modifiers.
            for (down, key) in [(modifiers.shift, Key::ShiftLeft), (modifiers.ctrl, Key::ControlLeft), (modifiers.alt, Key::AltLeft)] {
                let Some(left) = descriptor(key, false) else { continue };
                let name = left.logical_key;
                let any = self.held.iter().any(|h| h.logical_key == name);
                if down && !any {
                    self.held.push(left);
                    out.push(PlayerEvent::KeyDown { key: left });
                } else if !down && any {
                    for h in self.held.iter().filter(|h| h.logical_key == name) {
                        out.push(PlayerEvent::KeyUp { key: *h });
                    }
                    self.held.retain(|h| h.logical_key != name);
                }
            }
        } else {
            out.extend(self.release());
        }
        out
    }

    /// Lets go of every key held.
    pub fn release(&mut self) -> Vec<PlayerEvent> {
        self.held.drain(..).map(|key| PlayerEvent::KeyUp { key }).collect()
    }
}
