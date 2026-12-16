//! The backgammon screen, drawn without a window by benthic-check: its report must be
//! clean, and its pictures (target/check/backgammon-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_backgammon::session::{Opponent, Session};
use agon_backgammon::sound::Sounds;
use agon_backgammon::ui::BackgammonUi;
use backgammon_core::{Board, Game, Side};
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};

/// A screen that starts afresh when it is cloned: the check draws each direction in a
/// context of its own, and a screen's pictures belong to the context that made them.
struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<BackgammonUi>>>,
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
            let backgammon = slot.get_or_insert_with(|| {
                let mut backgammon = BackgammonUi::new(screen.session.clone(), Sounds::silent());
                backgammon.set_mode(screen.mode);
                backgammon.has_home = true;
                backgammon
            });
            backgammon.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/check")
        .join(format!("backgammon-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// A game some turns in, the person as White, each side playing the first step it may.
fn mid_game(turns: usize) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Side::White, Game::new(11));
        while state.game.turns().len() < turns && !state.game.is_over() {
            let step = state.game.legal_steps()[0];
            if state.game.turn() == Side::White {
                assert!(state.board_step(step.from, step.to));
            } else {
                state
                    .model_move(&step.to_string(), Some("Bringing a back checker round while the roll allows it."))
                    .unwrap();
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
    let report = run("mid-game", [1120.0, 760.0], mid_game(14), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_finished_game_is_clean() {
    let session = Session::new();
    {
        // White bears its last checker off while Black has borne off none: a gammon.
        let mut board = Board::empty();
        board.set(Side::White, 2, 1);
        board.set_off(Side::White, 14);
        board.set(Side::Black, 6, 5);
        board.set(Side::Black, 5, 5);
        board.set(Side::Black, 4, 5);
        let mut state = session.lock();
        state.new_game(
            Opponent::Model,
            Side::Black,
            Game::from_board(board, Side::White, &[(5, 3)]),
        );
        state.model_move("2/off", Some("The last one.")).unwrap();
        assert!(state.game.is_over());
    }
    session.client_seen(Some(("claude-code", "2.1")));
    let report = run("finished", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], mid_game(9), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_model_playing_for_you_is_clean() {
    let session = mid_game(14);
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("for-you", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = mid_game(9);
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}
