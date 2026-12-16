//! Both seats in a game's top bar (look C, Sagi's pick 15.12): a small word before each seat,
//! "Against" and "For you"; an empty seat keeps its own Connect. In Mancala's real top bar, by
//! night and by day, and in a narrow window, where the words go. Pictures in
//! target/check/seats-board-*/ltr.png.

use std::path::PathBuf;

use benthic::icon::Icon;
use benthic::layout::{Egui, Space, Spacer};
use benthic::navigation::{ToolButton, ToolSeparator, Toolbar};
use benthic::text::{Text, TextStyle};
use benthic::theme::Mode;
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton};
use benthic_check::{Options, check};
use egui::{Rect, pos2, vec2};

type Row = (&'static str, Option<&'static str>, Option<&'static str>, f32);

const ROWS: [Row; 4] = [
    ("both seats empty", None, None, 1120.0),
    ("a model against you", Some("Claude"), None, 1120.0),
    ("a model on each side", Some("Claude"), Some("Gemini"), 1120.0),
    ("a narrow window", Some("Claude"), Some("Gemini"), 760.0),
];

fn bar(ui: &mut egui::Ui, rect: Rect, against: Option<&str>, for_you: Option<&str>) {
    let (mut a, mut b, mut c) = (false, false, false);
    Toolbar::new()
        .height(52.0)
        .add(Egui::new(|ui| {
            ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small));
        }))
        .add(Icon::new("coins").size(18.0))
        .add(Spacer::fixed(Space::S8))
        .add(Text::new("Mancala").style(TextStyle::Label))
        .add(Spacer::fixed(Space::S16))
        .add(Egui::new(|ui| game_ui::seats(ui, "mancala", "Mancala", against, Some(for_you), rect.width() < game_ui::NARROW)))
        .add(Spacer::grow())
        .add(ToolButton::new("undo", "Take back a move").clicked(&mut a))
        .add(ToolButton::new("cube", "3D view").clicked(&mut b))
        .add(ToolButton::new("flag", "End the game").clicked(&mut c))
        .add(ToolSeparator)
        .add(Egui::new(|ui| {
            ui.add(Button::new("New game").icon("plus").role(ButtonRole::Secondary).size(ControlSize::Small));
        }))
        .add(Spacer::fixed(Space::S4))
        .show(ui, rect);
}

fn board(name: &str, mode: Mode) {
    let report = check(
        Options {
            size: vec2(1120.0, ROWS.len() as f32 * 92.0 + 16.0),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            both_directions: false,
        },
        |ui| {
            let look = benthic::look(ui);
            let full = ui.max_rect();
            ui.painter().rect_filled(full, 0.0, look.tokens.bg);
            for (i, (caption, against, for_you, width)) in ROWS.iter().enumerate() {
                let top = full.top() + 16.0 + i as f32 * 92.0;
                let mut label = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(full.left() + 24.0, top), vec2(400.0, 22.0))));
                label.add(Text::new(caption).style(TextStyle::Caption).colour(look.tokens.muted));
                let rect = Rect::from_min_size(pos2(full.left() + 16.0, top + 26.0), vec2(width - 32.0, 52.0));
                benthic::surface::surface(ui, &look, rect, 12.0, benthic::surface::Role::Surface, 0.2);
                bar(ui, rect, *against, *for_you);
            }
        },
    )
    .expect("the board draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/check").join(format!("seats-board-{name}"));
    report.write(&dir).expect("written");
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn both_seats_by_night() {
    board("night", Mode::Dark);
}

#[test]
fn both_seats_by_day() {
    board("day", Mode::Light);
}

#[test]
fn one_message_carries_the_address() {
    let against = game_ui::invitation("mancala", "Mancala");
    assert!(against.contains("claude mcp add --transport http agon http://127.0.0.1:") && against.contains("/mcp.") && against.contains("game_open (game \"mancala\")"), "{against}");
    let for_you = game_ui::invitation_for_you("poker", "Poker");
    assert!(for_you.contains("/mcp.") && for_you.contains("seat \"for_you\""), "the same address, and the seat asked for: {for_you}");
    assert!(!for_you.contains("/mcp/you"), "{for_you}");
}

#[test]
fn taking_the_seat_back_asks_first() {
    let ctx = egui::Context::default();
    assert!(!game_ui::take_disconnect_you(&ctx), "nothing asked yet");
    game_ui::ask_disconnect_you(&ctx);
    assert!(benthic::overlay::is_open(&ctx, game_ui::disconnect_you_id()), "the question is open");
    assert!(!game_ui::take_disconnect_you(&ctx), "not taken back before the person confirms");
}

#[test]
fn the_line_over_the_board() {
    for (name, mode) in [("night", Mode::Dark), ("day", Mode::Light)] {
        let report = check(
            Options { size: vec2(720.0, 140.0), theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode), both_directions: false },
            |ui| {
                let look = benthic::look(ui);
                let full = ui.max_rect();
                ui.painter().rect_filled(full, 0.0, look.tokens.bg);
                game_ui::playing_for_you(ui, full, "Gemini");
            },
        )
        .expect("the line draws");
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/check").join(format!("seats-line-{name}"));
        report.write(&dir).expect("written");
        assert!(report.is_clean(), "{}", report.json());
    }
}
