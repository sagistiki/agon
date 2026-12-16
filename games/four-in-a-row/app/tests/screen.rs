//! The four in a row screen, drawn without a window by benthic-check: its report must be
//! clean, and its pictures (target/check/four-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_four_in_a_row::session::{Opponent, Session};
use agon_four_in_a_row::sound::Sounds;
use agon_four_in_a_row::ui::FourUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use four_in_a_row_core::Side;

struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<FourUi>>>,
}

impl Clone for Screen {
    fn clone(&self) -> Self {
        Screen {
            session: self.session.clone(),
            mode: self.mode,
            ui: Rc::new(RefCell::new(None)),
        }
    }
}

fn run(name: &str, size: [f32; 2], session: Session, mode: Mode) -> Report {
    let screen = Screen {
        session,
        mode,
        ui: Rc::new(RefCell::new(None)),
    };
    let report = check(
        Options {
            size: egui::vec2(size[0], size[1]),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            ..Default::default()
        },
        move |ui| {
            let mut slot = screen.ui.borrow_mut();
            let four = slot.get_or_insert_with(|| {
                let mut four = FourUi::new(screen.session.clone(), Sounds::silent());
                four.set_mode(screen.mode);
                four.has_home = true;
                four
            });
            four.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("four-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// The person red and first, the model yellow, the moves given as columns.
fn game(cols: &str) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Side::First);
        for c in cols.chars() {
            let col = c.to_digit(10).unwrap() as u8 - 1;
            if state.game.turn() == Side::First {
                assert!(state.board_drop(col));
            } else {
                state.model_move(&c.to_string(), Some("Blocking the open three on the bottom row.")).unwrap();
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
    let report = run("mid-game", [1120.0, 760.0], game("44533621527"), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_won_game_is_clean() {
    let report = run("won", [1120.0, 760.0], game("1122334"), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], game("4453362"), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = game("4453362");
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}
