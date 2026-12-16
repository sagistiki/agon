//! The Bulls and Cows screen, drawn without a window by benthic-check: its report must be clean,
//! and its pictures (target/check/bulls-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_bulls::session::Session;
use agon_bulls::ui::BullsUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use bulls_core::Side;
use game_sound::Sounds;

struct Screen {
    session: Session,
    mode: Mode,
    /// Digits the person has typed, not sent yet.
    keys: Vec<u8>,
    ui: Rc<RefCell<Option<BullsUi>>>,
}

impl Clone for Screen {
    fn clone(&self) -> Self {
        Screen { session: self.session.clone(), mode: self.mode, keys: self.keys.clone(), ui: Rc::new(RefCell::new(None)) }
    }
}

fn run(name: &str, size: [f32; 2], session: Session, mode: Mode) -> Report {
    run_typed(name, size, session, mode, &[])
}

fn run_typed(name: &str, size: [f32; 2], session: Session, mode: Mode, keys: &[u8]) -> Report {
    let screen = Screen { session, mode, keys: keys.to_vec(), ui: Rc::new(RefCell::new(None)) };
    let report = check(
        Options {
            size: egui::vec2(size[0], size[1]),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            ..Default::default()
        },
        move |ui| {
            let mut slot = screen.ui.borrow_mut();
            let bulls = slot.get_or_insert_with(|| {
                let mut b = BullsUi::new(screen.session.clone(), Sounds::silent());
                b.set_mode(screen.mode);
                b.has_home = true;
                let mut state = screen.session.lock();
                for d in &screen.keys {
                    b.press(&mut state, agon_bulls::ui::Press::Digit(*d));
                }
                drop(state);
                b
            });
            bulls.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("bulls-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

const REASONS: [&str; 6] = [
    "Start wide: one of each of the low digits. The answer tells me how many of 0 to 3 are in.",
    "The 4 to 7 hold two of them; one is in its place. Keep 4 and move the rest.",
    "No 0 or 1 at all. The bull must be the 4 at the front.",
    "Two cows from 8 and 9: they are in the code, elsewhere. So the 9 moves left and the 8 to the end.",
    "Trying 9 in the second place and 6 in the third. If both are bulls, only two codes are left.",
    "Left after every answer so far: 9638, 9683, 8639, 9368, 3698, 6938, 9836, 3968, 8936, 6398, 9863 and 3869. \
     Of those, 9638 splits the rest best, so it goes first; then the answer picks between the three that stay, \
     and the last two guesses settle it whichever way the cows fall.",
];

/// The person first, their code 9638, the model's 4721, `pairs` guesses each.
fn game(pairs: usize) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(4, Side::Person);
        state.person_code("9638").unwrap();
        state.model_move("code 4721", None).unwrap();
        let mine = ["1234", "5678", "4705", "4721", "0123", "8915"];
        let theirs = ["0123", "4567", "9560", "9836", "9634", "8015"];
        for i in 0..pairs {
            if state.finished() {
                break;
            }
            let m = if pairs > 3 && mine[i % 6] == "4721" { "4720" } else { mine[i % 6] };
            state.person_guess(m).unwrap();
            if state.finished() {
                break;
            }
            let t = if theirs[i % 6] == "9638" { "9637" } else { theirs[i % 6] };
            state.model_move(&format!("guess {t}"), Some(REASONS[i % 6])).unwrap();
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn writing_the_code_is_clean() {
    let session = Session::new();
    session.lock().new_game(4, Side::Person);
    let report = run("code", [1120.0, 760.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_game_in_progress_is_clean() {
    let report = run("mid-game", [1120.0, 760.0], game(3), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_game_in_progress_by_day_is_clean() {
    let report = run("mid-game-day", [1120.0, 760.0], game(3), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_long_game_is_clean() {
    let report = run("long", [1120.0, 760.0], game(19), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_end_is_clean() {
    let session = game(2);
    {
        let mut state = session.lock();
        state.person_guess("4721").unwrap();
        state.model_move("guess 1234", Some("One last try.")).unwrap();
    }
    let report = run("end", [1120.0, 760.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], game(4), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_home_tile_draws() {
    let tile = agon_bulls::picture::tile();
    assert_eq!((tile.width(), tile.height()), (1200, 500));
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/bulls-tile");
    std::fs::create_dir_all(&dir).unwrap();
    tile.save_png(dir.join("tile.png")).unwrap();
}

#[test]
fn a_long_reason_in_a_small_window_is_clean() {
    let report = run("small-long", [760.0, 560.0], game(6), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_full_guess_ready_to_send_is_clean() {
    let report = run_typed("typed", [1120.0, 760.0], game(2), Mode::Light, &[5, 6, 0, 2]);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_last_guess_is_clean() {
    let session = game(2);
    session.lock().person_guess("4721").unwrap();
    let report = run("last-guess", [1120.0, 760.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = game(4);
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}
