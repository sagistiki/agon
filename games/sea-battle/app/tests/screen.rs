//! The sea battle screen, drawn without a window by benthic-check: its report must be clean,
//! and its pictures (target/check/sea-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_sea_battle::session::Session;
use agon_sea_battle::sound::Sounds;
use agon_sea_battle::ui::SeaBattleUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use sea_battle_core::{Fleet, Side};

struct Screen {
    session: Session,
    mode: Mode,
    /// A ship of the person's picked while laying out.
    picked: Option<usize>,
    ui: Rc<RefCell<Option<SeaBattleUi>>>,
}

impl Clone for Screen {
    fn clone(&self) -> Self {
        Screen {
            session: self.session.clone(),
            mode: self.mode,
            picked: self.picked,
            ui: Rc::new(RefCell::new(None)),
        }
    }
}

fn run(name: &str, size: [f32; 2], session: Session, mode: Mode) -> Report {
    run_picked(name, size, session, mode, None)
}

fn run_picked(name: &str, size: [f32; 2], session: Session, mode: Mode, picked: Option<usize>) -> Report {
    let screen = Screen {
        session,
        mode,
        picked,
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
            let sea = slot.get_or_insert_with(|| {
                let mut sea = SeaBattleUi::new(screen.session.clone(), Sounds::silent());
                sea.set_mode(screen.mode);
                sea.has_home = true;
                sea.pick(screen.picked);
                sea
            });
            sea.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("sea-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// A game some shots in: each side shoots the open squares in a spread-out order.
fn mid_game(shots: usize, fleet: Fleet) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Side::One, fleet, Side::One, 31);
        state.ready();
        state.model_shoots("fleet random", Some("Spread out.")).unwrap();
        let mut i = 0;
        while state.game.shots().len() < shots && !state.game.is_over() {
            let side = state.game.turn();
            let open = state.game.open_squares(side);
            let at = open[(i * 37) % open.len()];
            if side == state.person {
                assert!(state.person_shoots(at));
            } else {
                state.model_shoots(&at.to_string(), Some("Working along the diagonals first.")).unwrap();
            }
            i += 1;
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn laying_out_the_fleet_is_clean() {
    let report = run("placing", [1120.0, 760.0], Session::new(), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_game_in_progress_is_clean() {
    let report = run("mid-game", [1120.0, 760.0], mid_game(60, Fleet::Classic), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_finished_game_is_clean() {
    let report = run("finished", [1120.0, 760.0], mid_game(400, Fleet::Ten), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], mid_game(30, Fleet::Classic), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn waiting_for_the_models_fleet_is_clean() {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Side::One, Fleet::Classic, Side::One, 41);
        state.ready();
    }
    session.client_seen(Some(("claude-code", "2.1")));
    let report = run("model-laying-out", [1120.0, 760.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_models_fleet_ready_while_you_lay_out_is_clean() {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Side::One, Fleet::Classic, Side::One, 42);
        state.model_shoots("fleet random", None).unwrap();
    }
    session.client_seen(Some(("claude-code", "2.1")));
    let report = run("model-ready", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn laying_out_ten_ships_with_one_picked_is_clean() {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Side::One, Fleet::Ten, Side::One, 43);
    }
    session.client_seen(Some(("claude-code", "2.1")));
    let report = run_picked("placing-ten", [1120.0, 760.0], session, Mode::Light, Some(2));
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn laying_out_in_a_small_window_is_clean() {
    let session = Session::new();
    session.lock().new_game(Side::One, Fleet::Classic, Side::One, 44);
    let report = run_picked("placing-small", [760.0, 560.0], session, Mode::Dark, Some(0));
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = mid_game(30, Fleet::Classic);
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}
