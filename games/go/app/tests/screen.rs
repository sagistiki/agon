//! The Go screen, drawn without a window by benthic-check: its report must be clean, and its
//! pictures (target/check/go-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_go::session::{Opponent, Session};
use agon_go::ui::GoUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use game_sound::Sounds;
use go_core::{Game, Move, Stone};

struct Screen {
    session: Session,
    mode: Mode,
    estimate: bool,
    ui: Rc<RefCell<Option<GoUi>>>,
}

impl Clone for Screen {
    fn clone(&self) -> Self {
        Screen { session: self.session.clone(), mode: self.mode, estimate: self.estimate, ui: Rc::new(RefCell::new(None)) }
    }
}

fn run_with(name: &str, size: [f32; 2], session: Session, mode: Mode, estimate: bool) -> Report {
    let screen = Screen { session, mode, estimate, ui: Rc::new(RefCell::new(None)) };
    let report = check(
        Options {
            size: egui::vec2(size[0], size[1]),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            ..Default::default()
        },
        move |ui| {
            let mut slot = screen.ui.borrow_mut();
            let go = slot.get_or_insert_with(|| {
                let mut g = GoUi::new(screen.session.clone(), Sounds::silent());
                g.set_mode(screen.mode);
                g.set_estimate(screen.estimate);
                g.has_home = true;
                g
            });
            go.show(ui);
            if screen.estimate && !go.estimate_shown() {
                // Wait for the estimate's thread, so the picture shows it.
                for _ in 0..200 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    go.show(ui);
                    if go.estimate_shown() {
                        break;
                    }
                }
            }
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("go-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

fn run(name: &str, size: [f32; 2], session: Session, mode: Mode) -> Report {
    run_with(name, size, session, mode, false)
}

/// The mid-game of the board Sagi picked from, on 19 by 19 against the model, K10 last.
fn mid_game() -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Stone::Black, 19, 0);
        let moves = [
            "D4", "Q16", "Q4", "D16", "C14", "D14", "C13", "F17", "R6", "O3", "P3", "O4", "P5", "M3", "K4", "Q10", "R14", "R15", "Q14", "P15", "D10", "F3",
            "C6", "G4", "F4", "G5", "K16", "H16", "L17", "K10",
        ];
        for m in moves {
            if state.game.turn() == Some(Stone::Black) {
                assert!(state.board_play(Move::parse(m, 19).unwrap()), "{m}");
            } else {
                state.model_move(m, Some("Taking the open side while keeping my corner settled.")).unwrap();
            }
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

/// A game `moves` moves in on `n`, spread over the board.
fn game(n: u8, moves: usize, two: bool) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(if two { Opponent::Person } else { Opponent::Model }, Stone::Black, n, 0);
        let mut i = 0usize;
        while state.game.moves().len() < moves && i < 4000 {
            let colour = state.game.turn().unwrap();
            let legal = state.game.legal_points(colour);
            let p = legal[(i * 37 + 11) % legal.len()];
            if !two && state.model_colour() == Some(colour) {
                state.model_move(&p.to_string(), Some("Reaching into the open space.")).unwrap();
            } else {
                assert!(state.board_play(Move::Play(p)));
            }
            i += 1;
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

/// A finished 9 by 9 game at its count: white B4 and black H5 dead.
fn counting(accepted_by_model: bool) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Stone::Black, 9, 0);
        state.game = Game::from_rows(
            &[
                ". . X O . O . . .",
                ". X X O O . O . .",
                "X . X X O O O . .",
                ". X . X X O . O O",
                "X X X . X O O X .",
                ". O X X X X O O .",
                "X X . X . X O . O",
                ". X X . X X O O .",
                ". . X X X O O O .",
            ],
            Stone::Black,
        )
        .unwrap();
        assert!(state.board_play(Move::Pass));
        state.model_move("pass", Some("Nothing is left to play.")).unwrap();
        if accepted_by_model {
            state.model_move("accept", None).unwrap();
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
fn the_mid_game_is_clean() {
    let report = run("mid-game", [1120.0, 760.0], mid_game(), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_mid_game_by_day_is_clean() {
    let report = run("mid-game-day", [1120.0, 760.0], mid_game(), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_pass_by_the_model_is_clean() {
    let session = mid_game();
    assert!(session.lock().board_play(Move::parse("D17", 19).unwrap()));
    session.lock().model_move("pass", Some("Nothing urgent.")).unwrap();
    let report = run("passed", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_estimate_is_clean() {
    let report = run_with("estimate", [1120.0, 760.0], mid_game(), Mode::Dark, true);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_count_is_clean() {
    let report = run("count", [1120.0, 760.0], counting(true), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_count_by_day_is_clean() {
    let report = run("count-day", [1120.0, 760.0], counting(false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_end_is_clean() {
    let session = counting(true);
    assert!(session.lock().board_accept());
    let report = run("end", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_nine_board_is_clean() {
    let report = run("nine", [1120.0, 760.0], game(9, 24, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_thirteen_board_in_a_small_window_is_clean() {
    let report = run("thirteen-small", [760.0, 560.0], game(13, 50, false), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_count_in_a_small_window_is_clean() {
    let report = run("count-small", [760.0, 560.0], counting(false), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn two_people_are_clean() {
    let report = run("two", [1120.0, 760.0], game(19, 60, true), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_buttons_work() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    for size in [[760.0, 560.0], [1120.0, 760.0]] {
        let session = Session::new();
        session.lock().new_game(Opponent::Person, Stone::Black, 9, 0);
        let mut go = GoUi::new(session.clone(), Sounds::silent());
        let mut harness = Harness::builder().with_size(egui::vec2(size[0], size[1])).build_ui(move |ui| {
            benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
            go.show(ui);
        });
        harness.run_steps(30);
        harness.get_by_label("Pass").click();
        harness.run_steps(4);
        harness.get_by_label("Pass").click();
        harness.run_steps(4);
        assert!(session.lock().game.counting().is_some(), "two passes at {size:?}");
        harness.get_by_label("Play on").click();
        harness.run_steps(4);
        assert!(session.lock().game.counting().is_none(), "played on at {size:?}");
        assert_eq!(session.lock().game.turn(), Some(Stone::Black));
        harness.get_by_label("Pass").click();
        harness.run_steps(4);
        harness.get_by_label("Pass").click();
        harness.run_steps(4);
        harness.get_by_label("Accept").click();
        harness.run_steps(4);
        assert!(session.lock().game.outcome().is_some(), "accepted at {size:?}");
    }
}

#[test]
fn the_new_game_popover_holds_every_choice() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let session = Session::new();
    let mut go = GoUi::new(session.clone(), Sounds::silent());
    go.set_mode(Mode::Dark);
    let mut harness = Harness::builder().with_size(egui::vec2(1120.0, 760.0)).build_ui(move |ui| {
        benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(Mode::Dark));
        go.show(ui);
    });
    harness.run_steps(20);
    harness.get_by_label("New game").click();
    harness.run_steps(20);
    for label in ["Black", "White", "13", "19", "0", "9", "Start"] {
        for node in harness.query_all_by_label(label) {
            let rect = node.rect();
            assert!(rect.width() >= 24.0 && rect.height() >= 24.0, "{label}: {rect:?}");
        }
    }
    harness.get_by_label("White").click();
    harness.get_by_label("13").click();
    harness.get_by_label("3").click();
    harness.run_steps(4);
    let picture = harness.render().unwrap();
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/go-new-game");
    std::fs::create_dir_all(&dir).unwrap();
    picture.save(dir.join("ltr.png")).unwrap();
    harness.get_by_label("Start").click();
    harness.run_steps(4);
    let state = session.lock();
    assert_eq!((state.person, state.game.n(), state.game.handicap()), (Stone::White, 13, 3));
    assert_eq!(state.game.turn(), Some(Stone::White), "after a handicap White moves first: the person");
}

#[test]
fn the_icons_exist() {
    for name in ["contrast", "chart-heatmap", "skip-next", "check", "play"] {
        assert!(benthic::icon::get(name).is_some(), "{name}");
    }
}
