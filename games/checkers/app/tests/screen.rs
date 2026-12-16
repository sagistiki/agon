//! The checkers screen, drawn without a window by benthic-check: its report must be clean,
//! and its pictures (target/check/checkers-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_checkers::session::{Opponent, Session};
use agon_checkers::sound::Sounds;
use agon_checkers::ui::CheckersUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use checkers_core::{Board, Game, Piece, Rules, Side, Square};

struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<CheckersUi>>>,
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
            let checkers = slot.get_or_insert_with(|| {
                let mut checkers = CheckersUi::new(screen.session.clone(), Sounds::silent());
                checkers.set_mode(screen.mode);
                checkers.has_home = true;
                checkers
            });
            checkers.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/check")
        .join(format!("checkers-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// A game some moves in, the person as White, each side playing the first move it may.
fn mid_game(moves: usize) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Side::White, Game::new(Rules::Flying));
        while state.game.history().len() < moves && !state.game.is_over() {
            let mv = state.game.legal_moves()[0].clone();
            if state.game.turn() == Side::White {
                assert!(state.board_move(&mv));
            } else {
                state
                    .model_move(&mv.to_string(), Some("Keeping the back row whole while the front trades."))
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
    let report = run("mid-game", [1120.0, 760.0], mid_game(18), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_finished_game_is_clean() {
    let session = Session::new();
    {
        let mut board = Board::empty();
        board.put(Square::new(2, 2), Some(Piece::man(Side::White)));
        board.put(Square::new(3, 3), Some(Piece::man(Side::Black)));
        board.put(Square::new(6, 6), Some(Piece::king(Side::Black)));
        let mut state = session.lock();
        state.new_game(Opponent::Model, Side::White, Game::from_board(board, Side::Black, Rules::Flying));
        state.model_move("d4xb2", Some("The last one.")).unwrap();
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
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = mid_game(9);
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}
