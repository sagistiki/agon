//! The mancala screen, drawn without a window by benthic-check: its report must be clean, and
//! its pictures (target/check/mancala-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_mancala::session::{Opponent, Session};
use agon_mancala::sound::Sounds;
use agon_mancala::ui::MancalaUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use mancala_core::Side;

struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<MancalaUi>>>,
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
            let mancala = slot.get_or_insert_with(|| {
                let mut m = MancalaUi::new(screen.session.clone(), Sounds::silent());
                m.set_mode(screen.mode);
                m.has_home = true;
                m
            });
            mancala.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("mancala-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// The person first against a model; the pits sown in turn, each side's text a pit 1 to 6.
fn game(pits: &str) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Side::First, 4);
        for c in pits.chars() {
            if state.finished() {
                break;
            }
            let mut pit = c.to_digit(10).unwrap() as u8 - 1;
            if !state.game.legal().contains(&pit) {
                pit = state.game.legal()[0];
            }
            let c = char::from(b'1' + pit);
            if state.game.turn() == state.person {
                assert!(state.board_sow(pit), "the person sows pit {}", pit + 1);
            } else {
                state.model_move(&c.to_string(), Some("Keeping my right side full.")).unwrap();
            }
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn the_first_screen_is_clean() {
    let report = run("start", [1120.0, 760.0], Session::new(), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_game_in_progress_is_clean() {
    let report = run("mid-game", [1120.0, 760.0], game("3612431"), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_finished_game_is_clean() {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Side::First, 3);
        while !state.finished() {
            let pit = *state.game.legal().last().unwrap();
            if state.game.turn() == state.person {
                state.board_sow(pit);
            } else {
                state.model_move(&(pit + 1).to_string(), None).unwrap();
            }
        }
    }
    let report = run("over", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], game("36"), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}
