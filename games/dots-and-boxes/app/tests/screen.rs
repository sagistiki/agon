//! The Dots and Boxes screen, drawn without a window by benthic-check: its report must be clean,
//! and its pictures (target/check/dots-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_dots::session::{Opponent, Session};
use agon_dots::ui::DotsUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use dots_core::Side;
use game_sound::Sounds;

struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<DotsUi>>>,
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
                let mut d = DotsUi::new(screen.session.clone(), Sounds::silent());
                d.set_mode(screen.mode);
                d.has_home = true;
                d
            });
            dots.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("dots-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// A game `lines` lines in, the open lines taken in a spread-out order; against the model
/// unless `two` people play.
fn game(n: u8, lines: usize, two: bool) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(if two { Opponent::Person } else { Opponent::Model }, Side::First, n);
        let mut i = 0;
        while state.game.moves().len() < lines && !state.finished() {
            let open = state.game.open_lines();
            let line = open[(i * 7) % open.len()];
            if !two && state.game.turn() == state.model_side() {
                state.model_move(&line.to_string(), Some("Keeping away from the third side of any box.")).unwrap();
            } else {
                assert!(state.board_draw(line));
            }
            i += 1;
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
    let report = run("mid-game", [1120.0, 760.0], game(5, 34, false), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_game_in_progress_by_day_is_clean() {
    let report = run("mid-game-day", [1120.0, 760.0], game(5, 34, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_end_is_clean() {
    let report = run("end", [1120.0, 760.0], game(3, 24, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_three_board_is_clean() {
    let report = run("three", [1120.0, 760.0], game(3, 9, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_seven_board_in_a_small_window_is_clean() {
    let report = run("seven-small", [760.0, 560.0], game(7, 60, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn two_people_are_clean() {
    let report = run("two", [1120.0, 760.0], game(5, 30, true), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_still_shows_the_score() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{By, Queryable};
    let session = game(5, 20, false);
    let mut dots = DotsUi::new(session, Sounds::silent());
    let mut harness = Harness::builder().with_size(egui::vec2(760.0, 560.0)).build_ui(move |ui| {
        benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
        dots.show(ui);
    });
    harness.run_steps(4);
    assert!(harness.query_all(By::new().label_contains(" box")).count() >= 2, "both sides' boxes show without the panel");
}
