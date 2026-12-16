//! The poker screen, drawn without a window by benthic-check: its report must be clean, and
//! its pictures (target/check/poker-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_poker::session::Session;
use agon_poker::sound::Sounds;
use agon_poker::ui::PokerUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use poker_core::{Action, Ring, Settings};

struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<PokerUi>>>,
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
            let poker = slot.get_or_insert_with(|| {
                let mut poker = PokerUi::new(screen.session.clone(), Sounds::silent());
                poker.set_mode(screen.mode);
                poker.has_home = true;
                poker
            });
            poker.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("poker-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// A match with the person dealing first, played up to a point: the model's actions as text,
/// the person's as actions, in turn.
fn match_after(seed: u64, steps: &[&str]) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_match(0, 2, Settings::default(), seed);
        for step in steps {
            if state.person_may_act() {
                let action = state.game.read(step).unwrap();
                assert!(state.person_acts(action), "the person may {step}");
            } else {
                state.model_acts(step, Some("Keeping the pot small with a medium pair.")).unwrap();
            }
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn the_first_screen_is_clean() {
    let report = run("start", [1120.0, 760.0], match_after(5, &[]), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_hand_on_the_flop_is_clean() {
    // The person calls, the model checks: the flop; the person bets, the model raises.
    let report = run("flop", [1120.0, 760.0], match_after(5, &["call", "check", "bet 40", "raise to 120"]), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_won_match_is_clean() {
    // All in at once and called: the board runs out and the match ends.
    let session = match_after(5, &["all-in", "call"]);
    if !session.lock().finished() {
        let mut state = session.lock();
        while !state.finished() {
            if state.person_may_act() {
                let a = if state.game.legal().call.is_some() { Action::Call } else { Action::Check };
                state.person_acts(a);
            } else {
                state.model_acts("all-in", None).or_else(|_| state.model_acts("call", None)).unwrap();
            }
        }
    }
    let report = run("won", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], match_after(9, &["call", "check"]), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = match_after(9, &["call", "check"]);
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

/// A table of several, models named by seat (an empty name leaves that seat empty), played up
/// to a point: each step is the action of whoever is to act.
fn table_after(table: Ring, names: &[&str], steps: &[&str]) -> Session {
    let session = Session::new();
    session.lock().new_table(0, table);
    for (k, name) in names.iter().enumerate() {
        if !name.is_empty() {
            session.client_seen_at(k, Some((name, "1.0")));
        }
    }
    for step in steps {
        let mut state = session.lock();
        let seat = state.to_act().expect("someone is to act");
        match state.model_of_seat(seat) {
            Some(k) => {
                state.model_acts_at(k, step, Some("A reason.")).unwrap();
            }
            None => {
                let action = state.game.read(step).unwrap();
                assert!(state.person_acts(action), "the person may {step}");
            }
        }
    }
    session
}

const SIX: [&str; 5] = ["gemini", "claude-code", "mistral", "llama", "qwen"];

#[test]
fn three_players_by_night_and_by_day_are_clean() {
    for (name, mode) in [("three-night", Mode::Dark), ("three-day", Mode::Light)] {
        let session = table_after(Ring::new(Settings::default(), 3, 8), &["gemini", "claude-code"], &["call", "raise to 60"]);
        let report = run(name, [1120.0, 760.0], session, mode);
        assert!(report.is_clean(), "{name}: {}", report.json());
    }
}

#[test]
fn six_players_by_night_and_by_day_are_clean() {
    // The last seat has no model yet: its tag offers Connect and, on its turn, the table waits.
    let names = ["gemini", "claude-code", "mistral", "llama", ""];
    for (name, mode) in [("six-night", Mode::Dark), ("six-day", Mode::Light)] {
        let session = table_after(Ring::new(Settings::default(), 6, 3), &names, &["call", "fold"]);
        assert_eq!(session.lock().to_act(), Some(5), "the empty seat is to act");
        let report = run(name, [1120.0, 760.0], session, mode);
        assert!(report.is_clean(), "{name}: {}", report.json());
    }
}

#[test]
fn a_fold_and_an_all_in_with_a_side_pot_are_clean() {
    // Mistral folds, Llama goes all-in for 400; the others bet on, so a side pot grows.
    let settings = Settings { stack: 2000, small: 20, double_every: 0 };
    let table = Ring::with_stacks(settings, vec![2000, 2000, 2000, 2000, 400, 2000], 12);
    let steps = ["fold", "all-in", "call", "call", "call", "call", "bet 120", "call", "call", "call", "bet 120", "call"];
    let session = table_after(table, &SIX, &steps);
    {
        let state = session.lock();
        assert_eq!(state.game.hand().board.len(), 4, "the turn");
        assert_eq!(state.to_act(), Some(5), "Qwen is to act");
    }
    for (name, mode) in [("side-pot-night", Mode::Dark), ("side-pot-day", Mode::Light)] {
        let report = run(name, [1120.0, 760.0], session.clone(), mode);
        assert!(report.is_clean(), "{name}: {}", report.json());
    }
}

#[test]
fn six_players_in_a_small_window_are_clean() {
    let session = table_after(Ring::new(Settings::default(), 6, 3), &SIX, &["call", "fold", "call"]);
    let report = run("six-small", [760.0, 560.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}
