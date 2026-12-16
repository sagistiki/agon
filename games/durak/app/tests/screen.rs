//! The durak screen, drawn without a window by benthic-check: its report must be clean, and
//! its pictures (target/check/durak-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_durak::session::{PERSON, Session};
use agon_durak::sound::Sounds;
use agon_durak::ui::DurakUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use durak_core::{Move, Variant};

struct Screen {
    session: Session,
    mode: Mode,
    ui: Rc<RefCell<Option<DurakUi>>>,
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
            let durak = slot.get_or_insert_with(|| {
                let mut durak = DurakUi::new(screen.session.clone(), Sounds::silent());
                durak.set_mode(screen.mode);
                durak.has_home = true;
                durak
            });
            durak.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("durak-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

/// A game played `moves` moves in, each side choosing by a little rule: attack with the
/// lowest card, beat when it can, take otherwise.
fn game_after(seed: u64, moves: usize, variant: Variant) -> Session {
    table_after(2, seed, moves, variant)
}

/// A table of `players` played `moves` moves in by the same rule, a model at every model seat.
fn table_after(players: usize, seed: u64, moves: usize, variant: Variant) -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(players, variant, seed);
        for _ in 0..moves {
            let Some(seat) = state.to_move() else { break };
            let legal = state.game.legal();
            let mv = legal.iter().find(|m| matches!(m, Move::Beat { .. } | Move::Attack(_))).copied().unwrap_or(legal[0]);
            if seat == PERSON {
                assert!(state.person_plays(mv));
            } else {
                state.model_plays_at(seat - 1, &mv.to_string(), Some("Keeping my trumps for later.")).unwrap();
            }
        }
    }
    // Two players as ever: Claude across; at three or four, a different model at each seat.
    let names = if players == 2 { [("claude-code", "Claude"); 3] } else { [("gemini-cli", "Gemini"), ("claude-code", "Claude"), ("llama", "Llama")] };
    for k in 0..players - 1 {
        session.seat_seen(k, Some((names[k].0, "2.1")));
        if players > 2 {
            session.lock().models[k].label = Some(names[k].1.to_owned());
        }
    }
    session
}

/// A table of `players` where the person defends with a pass on offer, the attack led by the
/// model on their right.
fn pass_on_offer(players: usize) -> Session {
    (1..2000u64)
        .find_map(|seed| {
            let session = table_after(players, seed, 0, Variant::Transfer);
            let found = {
                let mut state = session.lock();
                'look: {
                    for _ in 0..30 {
                        let Some(seat) = state.to_move() else { break 'look false };
                        if seat == PERSON && state.game.defender == PERSON && !state.game.transfers().is_empty() {
                            break 'look state.game.leader == players - 1 && state.game.table.len() == 1;
                        }
                        let legal = state.game.legal();
                        let mv = legal.iter().find(|m| matches!(m, Move::Beat { .. } | Move::Attack(_))).copied().unwrap_or(legal[0]);
                        if seat == PERSON {
                            state.person_plays(mv);
                        } else {
                            state.model_plays_at(seat - 1, &mv.to_string(), None).unwrap();
                        }
                    }
                    false
                }
            };
            found.then_some(session)
        })
        .expect("a deal with a pass on offer")
}

#[test]
fn the_first_screen_is_clean() {
    let report = run("start", [1120.0, 760.0], game_after(3, 0, Variant::ThrowIn), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_bout_under_way_is_clean() {
    let report = run("bout", [1120.0, 760.0], game_after(3, 3, Variant::Transfer), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn later_in_the_game_is_clean() {
    let report = run("later", [1120.0, 760.0], game_after(8, 40, Variant::ThrowIn), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_finished_game_is_clean() {
    let report = run("over", [1120.0, 760.0], game_after(8, 400, Variant::ThrowIn), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_is_clean() {
    let report = run("small", [760.0, 560.0], game_after(5, 2, Variant::ThrowIn), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

/// A bout of five pairs: two rows, nothing overlapping.
#[test]
fn a_crowded_bout_is_clean() {
    // Find a deal where beating and throwing in carries a bout to five cards.
    let session = (0..400u64)
        .find_map(|seed| {
            let session = Session::new();
            {
                let mut state = session.lock();
                state.new_game(2, Variant::ThrowIn, seed);
                for _ in 0..40 {
                    let Some(side) = state.to_move() else { break };
                    if state.game.table.len() >= 5 && state.game.table.iter().all(|(_, b)| b.is_some()) {
                        break;
                    }
                    let legal = state.game.legal();
                    let mv = legal
                        .iter()
                        .find(|m| matches!(m, Move::Beat { .. }))
                        .or_else(|| legal.iter().find(|m| matches!(m, Move::Attack(_))))
                        .copied()
                        .unwrap_or(legal[0]);
                    if side == PERSON {
                        state.person_plays(mv);
                    } else {
                        state.model_plays(&mv.to_string(), None).unwrap();
                    }
                }
                if state.game.table.len() < 5 {
                    return None;
                }
            }
            Some(session)
        })
        .expect("a deal with a bout of five");
    session.client_seen(Some(("claude-code", "2.1")));
    let report = run("crowded", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_small_window_with_a_model_playing_for_you_is_clean() {
    let session = game_after(5, 2, Variant::ThrowIn);
    session.you_seen(Some(("gemini-cli", "1.0")), Some("Helper"));
    let report = run("small-for-you", [760.0, 560.0], session, Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn three_players_by_night_are_clean() {
    let report = run("three", [1120.0, 760.0], table_after(3, 4, 5, Variant::ThrowIn), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn three_players_by_day_are_clean() {
    let report = run("three-day", [1120.0, 760.0], table_after(3, 7, 9, Variant::Transfer), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn four_players_by_night_are_clean() {
    let report = run("four", [1120.0, 760.0], table_after(4, 4, 7, Variant::Transfer), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn four_players_by_day_are_clean() {
    let report = run("four-day", [1120.0, 760.0], table_after(4, 12, 30, Variant::ThrowIn), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

/// Look A as Sagi picked it: four at the table, the person defending with a pass on offer.
#[test]
fn a_pass_on_offer_is_clean() {
    let report = run("pass", [1120.0, 760.0], pass_on_offer(4), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_pass_on_offer_by_day_is_clean() {
    let report = run("pass-day", [1120.0, 760.0], pass_on_offer(3), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn four_players_in_a_small_window_are_clean() {
    let report = run("four-small", [760.0, 560.0], table_after(4, 4, 7, Variant::Transfer), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

/// A table of three with its seats still empty: each tag offers Connect.
#[test]
fn empty_seats_offer_connect_and_are_clean() {
    let session = Session::new();
    session.lock().new_game(3, Variant::Transfer, 2);
    let report = run("empty-seats", [1120.0, 760.0], session, Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_finished_table_of_four_is_clean() {
    let report = run("four-over", [1120.0, 760.0], table_after(4, 8, 800, Variant::ThrowIn), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}
