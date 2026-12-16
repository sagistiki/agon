//! The screen, drawn without a window by benthic-check: its report must be clean, and its
//! pictures (target/check/<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use chess_core::{Color, Game};
use mcp_chess::session::{Opponent, Session};
use mcp_chess::sound::Sounds;
use mcp_chess::ui::ChessUi;

impl Screen {
    /// The same screen, not a fresh one.
    fn clone_shared(&self) -> Screen {
        Screen {
            session: self.session.clone(),
            mode: self.mode,
            ui: self.ui.clone(),
        }
    }
}

fn out_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/check")
        .join(name)
}

/// A screen that starts afresh when it is cloned: the check draws each direction in a
/// context of its own, and a screen's pictures belong to the context that made them.
struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<ChessUi>>>,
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
            // The check installs this first, so the screen is in its mode from the first frame.
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            ..Default::default()
        },
        move |ui| {
            let screen = screen.clone_shared();
            let mut slot = screen.ui.borrow_mut();
            let chess = slot.get_or_insert_with(|| {
                let mut chess = ChessUi::new(screen.session.clone(), Sounds::silent());
                chess.set_mode(screen.mode);
                chess
            });
            chess.show(ui);
        },
    )
    .expect("the screen draws");
    report.write(&out_dir(name)).expect("the pictures are written");
    report
}

fn mid_game() -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Color::White, Game::new());
        for (i, mv) in "e4 e5 Nf3 Nc6 Bb5 a6 Bxc6 dxc6 O-O Bg4 h3 Bxf3 Qxf3 Qd7 d3 O-O-O"
            .split_whitespace()
            .enumerate()
        {
            if i % 2 == 0 {
                let m = chess_core::parse_move(state.game.position(), mv).unwrap();
                state.board_move(m.from, m.to, m.promotion).unwrap();
            } else {
                state
                    .model_move(mv, Some("Developing with tempo and keeping the bishop pair's pressure on the pinned knight."))
                    .unwrap();
            }
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn a_game_in_progress_is_clean() {
    let report = run("mid-game", [1120.0, 760.0], mid_game(), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_first_screen_is_clean() {
    let report = run("start", [1120.0, 760.0], Session::new(), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_finished_game_is_clean() {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Color::Black, Game::new());
        for (i, mv) in "e4 e5 Bc4 Nc6 Qh5 Nf6 Qxf7#".split_whitespace().enumerate() {
            if i % 2 == 0 {
                state.model_move(mv, Some("Aiming at f7.")).unwrap();
            } else {
                let m = chess_core::parse_move(state.game.position(), mv).unwrap();
                state.board_move(m.from, m.to, m.promotion).unwrap();
            }
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    let report = run("finished", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], mid_game(), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = mid_game();
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}
