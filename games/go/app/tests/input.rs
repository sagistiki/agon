//! Playing Go by hand, through egui's own input.

use agon_go::layout::board;
use agon_go::session::{Opponent, Session};
use agon_go::ui::GoUi;
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use game_sound::Sounds;
use go_core::{Game, Point, Stone};

const SIZE: [f32; 2] = [1120.0, 760.0];

struct Window {
    ctx: Context,
    go: GoUi,
    session: Session,
    time: f64,
}

impl Window {
    fn new(opponent: Opponent, person: Stone, n: u8) -> Window {
        let session = Session::new();
        session.lock().new_game(opponent, person, n, 0);
        let mut w = Window { ctx: Context::default(), go: GoUi::new(session.clone(), Sounds::silent()), session, time: 0.0 };
        w.settle();
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))), time: Some(self.time), events, ..Default::default() };
        let go = &mut self.go;
        let mut out = self.ctx.run_ui(raw, |ui| {
            benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
            go.show(ui);
        });
        out.textures_delta.clear();
    }

    fn settle(&mut self) {
        for _ in 0..40 {
            self.frame(Vec::new());
        }
    }

    fn hover(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(Vec::new());
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.settle();
    }

    /// Where a point lies on the screen.
    fn at(&self, name: &str) -> Pos2 {
        let n = self.session.lock().game.n();
        let b = board(work(), n);
        b.centre(Point::parse(name, n).unwrap())
    }

    fn cell(&self) -> f32 {
        board(work(), self.session.lock().game.n()).cell()
    }

    fn stone(&self, name: &str) -> Option<Stone> {
        let state = self.session.lock();
        state.game.stone(Point::parse(name, state.game.n()).unwrap())
    }
}

/// The window's work area: below the bar, left of the players' panel.
fn work() -> Rect {
    Rect::from_min_max(pos2(0.0, 52.0), pos2(SIZE[0] - 328.0, SIZE[1]))
}

#[test]
fn a_click_near_a_point_plays_there() {
    let mut w = Window::new(Opponent::Person, Stone::Black, 19);
    let d4 = w.at("D4");
    let cell = w.cell();
    w.click(d4 + vec2(cell * 0.3, -cell * 0.3));
    assert_eq!(w.stone("D4"), Some(Stone::Black));
    // Just past the middle toward E4: E4.
    w.click(d4 + vec2(cell * 0.6, 0.0));
    assert_eq!(w.stone("E4"), Some(Stone::White));
    // On a taken point nothing is offered or played.
    w.click(d4);
    assert_eq!(w.session.lock().game.moves().len(), 2);
}

#[test]
fn the_margin_is_no_point() {
    let mut w = Window::new(Opponent::Person, Stone::Black, 9);
    let a1 = w.at("A1");
    let cell = w.cell();
    w.click(a1 - vec2(cell * 0.8, 0.0));
    w.click(a1 + vec2(0.0, cell * 0.8));
    assert!(w.session.lock().game.moves().is_empty(), "nothing in the margin");
}

#[test]
fn the_faint_stone_shows_only_where_a_move_is_legal() {
    let mut w = Window::new(Opponent::Person, Stone::Black, 9);
    w.session.lock().game = Game::from_rows(
        &[". . . . . . . . ."; 7].iter().copied().chain([". O . . . . . . .", "O . O . . . . . ."]).collect::<Vec<_>>(),
        Stone::Black,
    )
    .unwrap();
    w.settle();
    let e5 = w.at("E5");
    w.hover(e5);
    assert_eq!(w.go.hover().map(|p| p.to_string()).as_deref(), Some("E5"));
    // B1 has no liberty for black and takes nothing: suicide, so no faint stone.
    let b1 = w.at("B1");
    w.hover(b1);
    assert_eq!(w.go.hover(), None);
    assert_eq!(w.go.label().map(|p| p.to_string()).as_deref(), Some("B1"), "the point is still named");
    // A stone already there: nothing either.
    let a1 = w.at("A1");
    w.hover(a1);
    assert_eq!(w.go.hover(), None);
    w.click(b1);
    assert!(w.session.lock().game.moves().is_empty(), "a suicide is not played");
}

#[test]
fn the_board_is_still_while_the_model_moves() {
    let mut w = Window::new(Opponent::Model, Stone::White, 9);
    let e5 = w.at("E5");
    w.hover(e5);
    assert_eq!(w.go.hover(), None);
    w.click(e5);
    assert!(w.session.lock().game.moves().is_empty());
}

#[test]
fn a_click_during_the_count_marks_a_chain() {
    let mut w = Window::new(Opponent::Person, Stone::Black, 9);
    let mut rows = vec![". . . X O . . . ."; 9];
    rows[4] = ". O . X O . . . .";
    w.session.lock().game = Game::from_rows(&rows, Stone::Black).unwrap();
    {
        let mut state = w.session.lock();
        assert!(state.board_play(go_core::Move::Pass));
        assert!(state.board_play(go_core::Move::Pass));
        assert!(state.game.counting().unwrap().dead.contains(&Point::parse("B5", 9).unwrap()));
    }
    w.settle();
    let b5 = w.at("B5");
    w.click(b5);
    assert!(!w.session.lock().game.counting().unwrap().dead.contains(&Point::parse("B5", 9).unwrap()), "marked alive");
    w.click(b5);
    assert!(w.session.lock().game.counting().unwrap().dead.contains(&Point::parse("B5", 9).unwrap()), "dead again");
    // An empty point does nothing.
    let g5 = w.at("G5");
    w.click(g5);
    assert!(w.session.lock().game.counting().is_some());
}

#[test]
fn a_capture_is_shown_stone_by_stone() {
    let mut w = Window::new(Opponent::Person, Stone::Black, 9);
    for m in ["E5", "E6", "D6", "J9", "F6", "J8"] {
        let at = w.at(m);
        w.click(at);
    }
    // E7 takes white E6: first the black stone comes down, then E6 fades off.
    let e7 = w.at("E7");
    w.frame(vec![Event::PointerMoved(e7)]);
    for pressed in [true, false] {
        w.frame(vec![Event::PointerButton { pos: e7, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    assert_eq!(w.stone("E6"), None, "the game has taken it at once");
    let e6 = Point::parse("E6", 9).unwrap();
    let mut seen_fading = false;
    for _ in 0..60 {
        w.frame(Vec::new());
        if let Some((Stone::White, a)) = w.go.shown_at(e6, w.time)
            && a < 1.0
        {
            seen_fading = true;
        }
    }
    assert!(seen_fading, "the taken stone fades off on the screen");
    assert_eq!(w.go.shown_at(e6, w.time), None, "and is gone");
    assert_eq!(w.go.shown_at(Point::parse("E7", 9).unwrap(), w.time), Some((Stone::Black, 1.0)));
}

#[test]
fn the_estimate_comes_when_turned_on() {
    let mut w = Window::new(Opponent::Person, Stone::Black, 9);
    w.click(w.at("E5"));
    assert!(!w.go.estimate_shown(), "off by default");
    w.go.set_estimate(true);
    for _ in 0..200 {
        w.frame(Vec::new());
        if w.go.estimate_shown() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(w.go.estimate_shown(), "the estimate arrived");
}
