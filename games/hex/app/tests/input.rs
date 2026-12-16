//! Playing Hex by hand, through egui's own input.

use agon_hex::layout::board;
use agon_hex::session::{Opponent, Session};
use agon_hex::ui::{HexUi, swap_offered};
use agon_hex::picture::TileKind;
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use game_sound::Sounds;
use hex_core::{Cell, Colour};

const SIZE: [f32; 2] = [1120.0, 760.0];

struct Window {
    ctx: Context,
    hex: HexUi,
    session: Session,
    time: f64,
}

impl Window {
    fn new(opponent: Opponent, first: Colour) -> Window {
        let session = Session::new();
        session.lock().new_game(opponent, first, 11, true);
        let mut w = Window { ctx: Context::default(), hex: HexUi::new(session.clone(), Sounds::silent()), session, time: 0.0 };
        w.settle();
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))), time: Some(self.time), events, ..Default::default() };
        let hex = &mut self.hex;
        let mut out = self.ctx.run_ui(raw, |ui| {
            benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
            hex.show(ui);
        });
        out.textures_delta.clear();
    }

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

    /// The centre of a tile on the screen, the ring's at −1 and 11 included.
    fn centre(&self, row: i16, col: i16) -> Pos2 {
        let b = board(work(), 11);
        let (x, y) = b.g.centre(row, col);
        pos2(x, y)
    }

    fn stone(&self, name: &str) -> Option<Colour> {
        self.session.lock().game.stone(Cell::parse(name, 11).unwrap())
    }
}

/// The window's work area: below the bar, left of the players' panel.
fn work() -> Rect {
    Rect::from_min_max(pos2(0.0, 52.0), pos2(SIZE[0] - 328.0, SIZE[1]))
}

#[test]
fn the_tile_under_the_pointer_is_glazed() {
    let mut w = Window::new(Opponent::Person, Colour::Red);
    let f6 = w.centre(5, 5);
    w.click(f6);
    assert_eq!(w.stone("f6"), Some(Colour::Red));
    // Near the seam with f7 (below right), on f6's own side: still f6, taken, so nothing new.
    let f7 = w.centre(6, 5);
    w.click(f6 + (f7 - f6) * 0.42);
    assert_eq!(w.session.lock().game.moves().len(), 1, "taken: nothing offered");
    // Just over that seam, on the other tile's side: that tile.
    w.click(f6 + (f7 - f6) * 0.58);
    assert_eq!(w.session.lock().game.moves().len(), 2);
    assert_eq!(w.stone("f7"), Some(Colour::Blue));
    // Near the seam with g6 (beside it), on g6's side.
    let g6 = w.centre(5, 6);
    w.click(f6 + (g6 - f6) * 0.6);
    assert_eq!(w.stone("g6"), Some(Colour::Red));
}

#[test]
fn the_ring_and_taken_tiles_are_not_offered() {
    let mut w = Window::new(Opponent::Person, Colour::Red);
    w.click(w.centre(-1, 4));
    w.click(w.centre(4, -1));
    assert!(w.session.lock().game.moves().is_empty(), "the ring is not the board");
}

#[test]
fn the_board_is_still_while_the_model_moves() {
    let mut w = Window::new(Opponent::Model, Colour::Blue);
    w.click(w.centre(5, 5));
    assert!(w.session.lock().game.moves().is_empty());
}

#[test]
fn the_swap_is_offered_only_when_allowed() {
    let session = Session::new();
    let mut state = session.lock();
    state.new_game(Opponent::Model, Colour::Blue, 11, true);
    assert!(!swap_offered(&state), "nothing to swap yet");
    state.model_move("c2", None).unwrap();
    assert!(swap_offered(&state), "the model's first tile");
    state.new_game(Opponent::Model, Colour::Red, 11, true);
    assert!(state.board_play(hex_core::Move::Place(Cell::parse("c2", 11).unwrap())));
    assert!(!swap_offered(&state), "not after the person's own first tile");
}

#[test]
fn a_taken_tile_is_named_on_hover_on_any_turn() {
    let mut w = Window::new(Opponent::Model, Colour::Red);
    w.click(w.centre(5, 5));
    assert_eq!(w.stone("f6"), Some(Colour::Red));
    // The model's turn now: hovering the taken tile still names it.
    let at = w.centre(5, 5);
    w.frame(vec![Event::PointerMoved(at)]);
    w.frame(Vec::new());
    assert_eq!(w.hex.label().map(|c| c.to_string()).as_deref(), Some("f6"));
}

#[test]
fn a_swap_on_the_long_diagonal_clears_red_and_glazes_blue() {
    let mut w = Window::new(Opponent::Person, Colour::Red);
    w.click(w.centre(5, 5));
    {
        let mut state = w.session.lock();
        assert!(state.board_play(hex_core::Move::Swap));
    }
    // A frame in, mid-swap: the red going and the blue coming, on the same tile.
    w.frame(Vec::new());
    w.frame(Vec::new());
    let layers = w.hex.layers_at(Cell::parse("f6", 11).unwrap(), w.time);
    assert!(layers.iter().any(|(k, _)| *k == TileKind::Red), "{layers:?}");
    assert!(layers.iter().any(|(k, _)| *k == TileKind::Blue), "{layers:?}");
}

#[test]
fn no_swap_once_the_game_is_stopped() {
    let session = Session::new();
    let mut state = session.lock();
    state.new_game(Opponent::Model, Colour::Blue, 11, true);
    state.model_move("c2", None).unwrap();
    assert!(swap_offered(&state));
    state.stop();
    assert!(!swap_offered(&state));
}
