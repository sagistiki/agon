//! Laying out the fleet by hand, through egui's own input: pick, turn, drag, ready.

use agon_sea_battle::picture::{FRAME, OUTER};
use agon_sea_battle::session::Session;
use agon_sea_battle::ui::SeaBattleUi;
use agon_sea_battle::ui::placing::placing_layout;
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use game_sound::Sounds;
use sea_battle_core::{Fleet, Side, Square, Waters};

const SIZE: [f32; 2] = [1120.0, 760.0];

struct Window {
    ctx: Context,
    sea: SeaBattleUi,
    session: Session,
    time: f64,
}

impl Window {
    /// The person laying out a known fleet: carrier a1-a5, battleship c1-c4, cruiser e1-e3,
    /// submarine g1-g3, destroyer i1-i2.
    fn new() -> Window {
        let session = Session::new();
        {
            let mut state = session.lock();
            state.new_game(Side::One, Fleet::Classic, Side::One, 7);
            let own = Waters::read(Fleet::Classic, "a1-a5, c1-c4, e1-e3, g1-g3, i1-i2").unwrap();
            assert!(state.game.place(Side::One, own));
        }
        let mut window = Window { ctx: Context::default(), sea: SeaBattleUi::new(session.clone(), Sounds::silent()), session, time: 0.0 };
        for _ in 0..4 {
            window.frame(Vec::new());
        }
        window
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let sea = &mut self.sea;
        let mut out = self.ctx.run_ui(raw, |ui| {
            benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
            sea.show(ui);
        });
        out.textures_delta.clear();
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(at),
            Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE },
        ]);
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        self.button(at, false);
        self.frame(Vec::new());
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, true);
        for i in 1..=12 {
            self.frame(vec![Event::PointerMoved(from.lerp(to, i as f32 / 12.0))]);
        }
        self.button(to, false);
        self.frame(Vec::new());
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]);
        }
    }

    /// The middle of a square of the person's board, on the screen.
    fn square(&self, name: &str) -> Pos2 {
        let sq = Square::parse(name).unwrap();
        let board = layout().board;
        let unit = board.width() / OUTER;
        board.min + vec2((FRAME + f32::from(sq.col) + 0.5) * unit, (FRAME + f32::from(sq.row) + 0.5) * unit)
    }

    fn ship(&self, index: usize) -> (String, bool) {
        let state = self.session.lock();
        let ship = state.game.waters(Side::One).ships[index];
        (ship.at.to_string(), ship.down)
    }
}

/// The window's work area: below the bar, left of the players' panel.
fn layout() -> agon_sea_battle::ui::placing::PlacingLayout {
    placing_layout(Rect::from_min_max(pos2(0.0, 52.0), pos2(SIZE[0] - 328.0, SIZE[1])), 5)
}

#[test]
fn a_ship_dragged_to_open_water_moves_there() {
    let mut w = Window::new();
    // Held by its third square (a3), let go over d8: it lies d6-d10.
    w.drag(w.square("a3"), w.square("d8"));
    assert_eq!(w.ship(0), ("d6".to_owned(), true));
}

#[test]
fn a_ship_dropped_where_it_may_not_lie_stays_put() {
    let mut w = Window::new();
    // Over the battleship's squares.
    w.drag(w.square("a3"), w.square("c3"));
    assert_eq!(w.ship(0), ("a1".to_owned(), true));
}

#[test]
fn a_click_picks_a_ship_and_r_turns_it() {
    let mut w = Window::new();
    w.key(Key::R);
    assert_eq!(w.ship(2), ("e1".to_owned(), true), "nothing picked: R does nothing");
    w.click(w.square("e2"));
    w.key(Key::R);
    let (at, down) = w.ship(2);
    assert!(!down, "the cruiser lies across now, from {at}");
    w.key(Key::Escape);
    w.key(Key::R);
    assert!(!w.ship(2).1, "let go with Esc: R does nothing");
}

#[test]
fn ready_ends_the_laying_out() {
    let mut w = Window::new();
    let controls = layout().controls;
    w.click(pos2(controls.center().x, controls.top() + 106.0 + 23.0));
    assert!(!w.session.lock().placing());
}
