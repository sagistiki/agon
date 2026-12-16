//! The question before letting a model go stays above its dimmed page, and answers clicks,
//! after the page itself was clicked once (which once brought the page above the question).

use egui::{Context, Event, LayerId, Order, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

fn frame(ctx: &Context, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 760.0))),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        benthic::install(ui.ctx(), benthic::theme::Theme::default());
        game_ui::seat(ui, "flash", "Flash", Some("Claude"), false);
    });
    out.textures_delta.clear();
}

fn click(ctx: &Context, at: Pos2) {
    frame(ctx, vec![Event::PointerMoved(at)]);
    frame(ctx, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
    frame(ctx, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
    for _ in 0..30 {
        frame(ctx, vec![]);
    }
}

#[test]
fn the_question_is_on_top_after_its_page_was_clicked() {
    let ctx = Context::default();
    let question = LayerId::new(Order::Foreground, egui::Id::unique("agon-disconnect"));
    let middle = pos2(560.0, 380.0);
    for _ in 0..3 {
        frame(&ctx, vec![]);
    }
    // Asked, then put away by a click on the dimmed page.
    game_ui::ask_disconnect(&ctx);
    for _ in 0..30 {
        frame(&ctx, vec![]);
    }
    assert_eq!(ctx.layer_id_at(middle), Some(question), "the question is on top when it first opens");
    click(&ctx, pos2(30.0, 720.0));
    // Asked again: the question must be on top, not its page.
    game_ui::ask_disconnect(&ctx);
    for _ in 0..30 {
        frame(&ctx, vec![]);
    }
    assert_eq!(ctx.layer_id_at(middle), Some(question), "the question is above its dimmed page the second time");
}
