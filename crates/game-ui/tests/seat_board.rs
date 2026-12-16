//! The seat in a game's top bar (look B, Sagi's pick): empty and with a model in it, in Mancala's
//! real top bar, by night and by day; and the question before letting the model go. Pictures in
//! target/check/seat-board-*/ltr.png.

use std::path::PathBuf;

use benthic::icon::Icon;
use benthic::layout::{Egui, Space, Spacer};
use benthic::navigation::{ToolButton, ToolSeparator, Toolbar};
use benthic::text::{Text, TextStyle};
use benthic::theme::Mode;
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton};
use benthic_check::{Options, check};
use egui::{Rect, pos2, vec2};

const ROWS: [(&str, Option<&str>); 3] = [
    ("seat empty", None),
    ("a model connected", Some("Claude")),
    ("a long name", Some("Claude Opus 5.5 at work")),
];

fn bar(ui: &mut egui::Ui, rect: Rect, model: Option<&str>) {
    let (mut a, mut b, mut c, mut d) = (false, false, false, false);
    Toolbar::new()
        .height(52.0)
        .add(Egui::new(|ui| {
            ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small));
        }))
        .add(Icon::new("coins").size(18.0))
        .add(Spacer::fixed(Space::S8))
        .add(Text::new("Mancala").style(TextStyle::Label))
        .add(Spacer::fixed(Space::S16))
        .add(Egui::new(|ui| game_ui::seat(ui, "mancala", "Mancala", model, rect.width() < game_ui::NARROW)))
        .add(Spacer::grow())
        .add(ToolButton::new("undo", "Take back a move").clicked(&mut a))
        .add(ToolButton::new("cube", "3D view").clicked(&mut b))
        .add(ToolButton::new("download", "Save the game").clicked(&mut c))
        .add(ToolButton::new("flag", "End the game").clicked(&mut d))
        .add(ToolSeparator)
        .add(Egui::new(|ui| {
            ui.add(IconButton::new("moon", "Switch to day").role(ButtonRole::Quiet).size(ControlSize::Small));
        }))
        .add(Egui::new(|ui| {
            ui.add(Button::new("New game").icon("plus").role(ButtonRole::Secondary).size(ControlSize::Small));
        }))
        .add(Spacer::fixed(Space::S4))
        .show(ui, rect);
}

fn board(name: &str, mode: Mode) {
    let report = check(
        Options {
            size: vec2(1120.0, 3.0 * 92.0 + 16.0),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            both_directions: false,
        },
        |ui| {
            let look = benthic::look(ui);
            let full = ui.max_rect();
            ui.painter().rect_filled(full, 0.0, look.tokens.bg);
            for (i, (caption, model)) in ROWS.iter().enumerate() {
                let top = full.top() + 16.0 + i as f32 * 92.0;
                let mut label = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(full.left() + 24.0, top), vec2(400.0, 22.0))));
                label.add(Text::new(caption).style(TextStyle::Caption).colour(look.tokens.muted));
                let rect = Rect::from_min_size(pos2(full.left() + 16.0, top + 26.0), vec2(full.width() - 32.0, 52.0));
                benthic::surface::surface(ui, &look, rect, 12.0, benthic::surface::Role::Surface, 0.2);
                bar(ui, rect, *model);
            }
        },
    )
    .expect("the board draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/check").join(format!("seat-board-{name}"));
    report.write(&dir).expect("written");
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_seat_by_night() {
    board("night", Mode::Dark);
}

#[test]
fn the_seat_by_day() {
    board("day", Mode::Light);
}

#[test]
fn the_question_before_letting_the_model_go() {
    let report = check(
        Options {
            size: vec2(1120.0, 520.0),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(Mode::Dark),
            both_directions: false,
        },
        |ui| {
            let look = benthic::look(ui);
            let full = ui.max_rect();
            ui.painter().rect_filled(full, 0.0, look.tokens.bg);
            game_ui::ask_disconnect(ui.ctx());
            bar(ui, Rect::from_min_size(full.min, vec2(full.width(), 52.0)), Some("Claude"));
        },
    )
    .expect("the question draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/check/seat-board-question");
    report.write(&dir).expect("written");
    assert!(report.is_clean(), "{}", report.json());
}
