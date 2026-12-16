//! Drawing lines by hand, through egui's own input.

use agon_dots::layout::board;
use agon_dots::session::{Opponent, Session};
use agon_dots::ui::DotsUi;
use dots_core::{BoxAt, Line, Side};
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use game_sound::Sounds;

const SIZE: [f32; 2] = [1120.0, 760.0];

struct Window {
    ctx: Context,
    dots: DotsUi,
    session: Session,
    time: f64,
}

impl Window {
    fn new(opponent: Opponent, person: Side) -> Window {
        let session = Session::new();
        session.lock().new_game(opponent, person, 5);
        let mut w = Window { ctx: Context::default(), dots: DotsUi::new(session.clone(), Sounds::silent()), session, time: 0.0 };
        w.settle();
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))), time: Some(self.time), events, ..Default::default() };
        let dots = &mut self.dots;
        let mut out = self.ctx.run_ui(raw, |ui| {
            benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
            dots.show(ui);
        });
        out.textures_delta.clear();
    }

    /// Long enough for whatever moves to come to rest.
    fn settle(&mut self) {
        for _ in 0..40 {
            self.frame(Vec::new());
        }
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.settle();
    }

    /// A point on the screen `(du, dv)` steps from dot `name`.
    fn at(&self, name: &str, du: f32, dv: f32) -> Pos2 {
        let line = Line::parse(&format!("{name}-{}", right_of(name)), 5).unwrap();
        let b = board(work(), 5);
        b.dot(line.from) + vec2(du * b.step, dv * b.step)
    }

    fn drawn(&self, text: &str) -> bool {
        self.session.lock().game.is_drawn(Line::parse(text, 5).unwrap())
    }
}

fn right_of(name: &str) -> String {
    let mut c = name.chars();
    let col = c.next().unwrap();
    format!("{}{}", (col as u8 + 1) as char, c.as_str())
}

/// The window's work area: below the bar, left of the players' panel.
fn work() -> Rect {
    Rect::from_min_max(pos2(0.0, 52.0), pos2(SIZE[0] - 328.0, SIZE[1]))
}

#[test]
fn the_line_nearest_the_pointer_is_drawn() {
    let mut w = Window::new(Opponent::Person, Side::First);
    // A third of the way along each of b2's sides, a little inside the box.
    w.click(w.at("b2", 0.33, 0.08));
    assert!(w.drawn("b2-c2"), "the top");
    w.click(w.at("b2", 0.08, 0.66));
    assert!(w.drawn("b2-b3"), "the left");
    w.click(w.at("b2", 0.66, 0.92));
    assert!(w.drawn("b3-c3"), "the bottom");
    w.click(w.at("b2", 0.92, 0.33));
    assert!(w.drawn("c2-c3"), "the right");
    assert!(w.session.lock().game.owner(BoxAt { col: 1, row: 1 }).is_some(), "b2 closed");
}

#[test]
fn nothing_is_drawn_near_a_peg_or_on_a_drawn_line() {
    let mut w = Window::new(Opponent::Person, Side::First);
    w.click(w.at("c3", 0.03, 0.04));
    assert!(w.session.lock().game.moves().is_empty(), "at a peg");
    w.click(w.at("b2", 0.5, 0.06));
    assert!(w.drawn("b2-c2"));
    // Nearest to the same, drawn side: nothing, not the next side over.
    w.click(w.at("b2", 0.5, 0.2));
    assert_eq!(w.session.lock().game.moves().len(), 1);
}

#[test]
fn the_board_is_still_while_the_model_draws() {
    // The model draws first: the person's click does nothing.
    let mut w = Window::new(Opponent::Model, Side::Second);
    w.click(w.at("b2", 0.5, 0.06));
    assert!(w.session.lock().game.moves().is_empty());
}

#[test]
fn a_drawn_line_is_named_on_hover_on_any_turn() {
    let mut w = Window::new(Opponent::Model, Side::First);
    w.click(w.at("b2", 0.5, 0.06));
    assert!(w.drawn("b2-c2"));
    // The model's turn now: hovering the drawn line still names it.
    let at = w.at("b2", 0.5, 0.04);
    w.frame(vec![Event::PointerMoved(at)]);
    w.frame(Vec::new());
    assert_eq!(w.dots.label().map(|l| l.to_string()).as_deref(), Some("b2-c2"));
}

#[test]
fn nothing_is_drawn_while_a_line_is_still_moving() {
    let mut w = Window::new(Opponent::Person, Side::First);
    let first = w.at("b2", 0.5, 0.06);
    let second = w.at("d4", 0.5, 0.06);
    w.frame(vec![Event::PointerMoved(first)]);
    for pressed in [true, false] {
        w.frame(vec![Event::PointerButton { pos: first, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    // At once, before the first stick has come down: the second click draws nothing.
    w.frame(vec![Event::PointerMoved(second)]);
    for pressed in [true, false] {
        w.frame(vec![Event::PointerButton { pos: second, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    assert_eq!(w.session.lock().game.moves().len(), 1);
}
