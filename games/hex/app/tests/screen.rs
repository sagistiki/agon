//! The Hex screen, drawn without a window by benthic-check: its report must be clean,
//! and its pictures (target/check/hex-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_hex::session::{Opponent, Session};
use agon_hex::ui::HexUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use hex_core::Colour;
use game_sound::Sounds;

struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<HexUi>>>,
}

impl Clone for Screen {
    fn clone(&self) -> Self {
        Screen { session: self.session.clone(), mode: self.mode, ui: Rc::new(RefCell::new(None)) }
    }
}

fn run(name: &str, size: [f32; 2], session: Session, mode: Mode) -> Report {
    let screen = Screen { session, mode, ui: Rc::new(RefCell::new(None)) };
    let report = check(
        Options {
            size: egui::vec2(size[0], size[1]),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            ..Default::default()
        },
        move |ui| {
            let mut slot = screen.ui.borrow_mut();
            let dots = slot.get_or_insert_with(|| {
                let mut d = HexUi::new(screen.session.clone(), Sounds::silent());
                d.set_mode(screen.mode);
                d.has_home = true;
                d
            });
            dots.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("hex-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// A game `moves` moves in, spread over the board; against the model unless `two` people play.
fn game(n: u8, moves: usize, two: bool) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(if two { Opponent::Person } else { Opponent::Model }, Colour::Red, n, true);
        let mut i = 0usize;
        while state.game.moves().len() < moves && !state.finished() {
            let cells: Vec<hex_core::Cell> = (0..n).flat_map(|r| (0..n).map(move |c| hex_core::Cell { col: c, row: r })).filter(|c| state.game.stone(*c).is_none()).collect();
            let cell = cells[(i * 37 + 11) % cells.len()];
            if !two && state.game.turn() == state.model_colour() {
                state.model_move(&cell.to_string(), Some("Blocking the shortest way down while reaching across.")).unwrap();
            } else {
                assert!(state.board_play(hex_core::Move::Place(cell)));
            }
            i += 1;
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

/// A game red wins straight down column f.
fn won() -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Colour::Red, 11, false);
        for r in 1..=11 {
            assert!(state.board_play(hex_core::Move::parse(&format!("f{r}"), 11).unwrap()));
            if !state.finished() {
                state.model_move(&format!("a{r}"), Some("Down the left side.")).unwrap();
            }
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn the_start_is_clean() {
    let report = run("start", [1120.0, 760.0], Session::new(), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_game_in_progress_is_clean() {
    let report = run("mid-game", [1120.0, 760.0], game(11, 30, false), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_game_in_progress_by_day_is_clean() {
    let report = run("mid-game-day", [1120.0, 760.0], game(11, 30, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_end_is_clean() {
    let report = run("end", [1120.0, 760.0], won(), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_nine_board_is_clean() {
    let report = run("nine", [1120.0, 760.0], game(9, 12, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_thirteen_board_in_a_small_window_is_clean() {
    let report = run("thirteen-small", [760.0, 560.0], game(13, 50, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn two_people_are_clean() {
    let report = run("two", [1120.0, 760.0], game(11, 24, true), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

fn swap_pending() -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Colour::Blue, 11, true);
        state.model_move("c2", Some("Near the corner.")).unwrap();
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn the_swap_shows_in_a_small_window_and_works() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    for size in [[760.0, 560.0], [1120.0, 760.0]] {
        let session = swap_pending();
        let mut hex = HexUi::new(session.clone(), Sounds::silent());
        let mut harness = Harness::builder().with_size(egui::vec2(size[0], size[1])).build_ui(move |ui| {
            benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
            hex.show(ui);
        });
        harness.run_steps(30);
        harness.get_by_label_contains("Swap").click();
        harness.run_steps(4);
        assert_eq!(session.lock().game.moves().len(), 2, "swapped at {size:?}");
    }
}
