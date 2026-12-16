//! What every Agon game screen shares: the offer to connect a model, behind the plug, and once
//! one is connected, a way to let it go.
//!
//! A model sits at a game by opening it. When the person enters a game from the menu its seat
//! is empty, so the screen offers this: a message to send the model, and, the first time on
//! this computer, the command that connects Agon to it. Both sit in the top bar: "Connect", and
//! once a model is seated its pill with an ✕; the ✕ asks first, then the window empties the seat.

use benthic::layout::{Align, Column, Egui, Space};
use benthic::people::Avatar;
use benthic::overlay::{self, Answer, Dialog, Popover};
use benthic::surface::{Role, surface};
use benthic::text::{Text, TextStyle};
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton, Segmented};
use egui::{Response, Sense, Ui, WidgetInfo, vec2};

/// The message that asks a model to sit down at a game: one prompt, with the command that
/// connects Agon in it for a model that has not got its tools yet.
pub fn invitation(id: &str, title: &str) -> String {
    format!(
        "Let's play {} in Agon. If you don't have Agon's tools yet, run this once: {}. Then open it with game_open (game \"{id}\") and play against me.",
        title.to_lowercase(),
        command()
    )
}

/// The command that connects Agon to Claude Code, once per computer.
pub fn command() -> String {
    format!("claude mcp add --transport http agon http://127.0.0.1:{}/mcp", game_mcp::hub::port())
}

/// The message that asks a model to play in the person's place: the same address, and
/// `seat: "for_you"` in its game_open.
pub fn invitation_for_you(id: &str, title: &str) -> String {
    format!(
        "Play {} for me in Agon. If you don't have Agon's tools yet, run this once: {}. Then open it with game_open (game \"{id}\", seat \"for_you\") and make my moves.",
        title.to_lowercase(),
        command()
    )
}

/// The games played at a table of several, whose Connect offers a tab for each seat kind.
const TABLES: [&str; 2] = ["durak", "poker"];

/// Text in a well, wrapped, read out as itself.
fn well(ui: &mut Ui, text: &str, mono: bool) {
    let look = benthic::look(ui);
    let font = if mono { egui::FontId::monospace(11.5) } else { TextStyle::Body.font_id() };
    let width = ui.available_width();
    let galley = ui.painter().layout(text.to_owned(), font, look.tokens.text, width - 20.0);
    let (area, response) = ui.allocate_exact_size(vec2(width, galley.size().y + 18.0), Sense::hover());
    surface(ui, &look, area, 10.0, Role::Well, 0.0);
    ui.painter().galley(area.min + vec2(10.0, 9.0), galley, look.tokens.text);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, text));
}

/// A button that copies `text`, and shows that it did.
fn copy(ui: &mut Ui, label: &str, text: &str, role: ButtonRole) {
    let width = ui.available_width();
    let response = ui.add(Button::new(label).icon("copy").role(role).size(ControlSize::Medium).min_width(width));
    if response.clicked() {
        ui.ctx().copy_text(text.to_owned());
        benthic::feedback::mark(ui.ctx(), response.id, benthic::feedback::Outcome::Good);
    }
}

/// The popover under the one "Connect" button: one message to send a model, with the command
/// in it. At a table of several (durak, poker) a tab picks whether the model sits against the
/// person or plays for them; at a game for two, a second model sits for the person by itself.
pub fn connect_popover(response: &Response, id: &str, title: &str) {
    let tabbed = TABLES.contains(&id);
    let key = egui::Id::unique("agon-connect-tab").with(id);
    Popover::new().width(380.0).label("Connect a model").show(response, |ui| {
        let mut for_you: bool = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(false);
        let message = if tabbed && for_you { invitation_for_you(id, title) } else { invitation(id, title) };
        let mut column = Column::new()
            .gap(Space::S8)
            .padding(Space::S16)
            .align(Align::Stretch)
            .add(Text::new("Connect a model").style(TextStyle::Label));
        if tabbed {
            column = column.add(Egui::new(|ui| {
                ui.add(Segmented::new(&mut for_you).item(false, "Against you").item(true, "For you"));
            }));
        }
        column
            .add(Text::new("Send your model this message:").style(TextStyle::Caption))
            .add(Egui::new(|ui| well(ui, &message, false)))
            .add(Egui::new(|ui| copy(ui, "Copy the message", &message, ButtonRole::Primary)))
            .show(ui);
        ui.ctx().data_mut(|d| d.insert_temp(key, for_you));
    });
}

fn disconnect_id() -> egui::Id {
    egui::Id::unique("agon-disconnect")
}

fn asked_id() -> egui::Id {
    egui::Id::unique("agon-disconnect-asked")
}

/// The seat across from the person, in a game's top bar: "Connect" while it is empty; once a
/// model sits there, a pill with its face, its name and an ✕ (look B, Sagi's pick, 15.12). The ✕
/// asks before letting the model go. `narrow`: a small window, where the pill keeps the face and
/// the ✕ (the name shows on hover) and "Connect" is its plug alone.
pub fn seat(ui: &mut Ui, id: &str, title: &str, model: Option<&str>, narrow: bool) {
    let Some(name) = model else {
        let response = if narrow {
            ui.add(IconButton::new("plug", "Connect a model").role(ButtonRole::Secondary).size(ControlSize::Small))
        } else {
            ui.add(Button::new("Connect").icon("plug").role(ButtonRole::Secondary).size(ControlSize::Small))
        };
        connect_popover(&response, id, title);
        return;
    };
    if pill(ui, name, "Disconnect the model", narrow) {
        overlay::open(ui.ctx(), disconnect_id());
    }
    let text = format!("Letting {name} go empties the seat. A model that connects again starts a new game.");
    let answer = Dialog::new(disconnect_id())
        .icon("plug")
        .title("Disconnect the model?")
        .text(&text)
        .danger(true)
        .confirm("Disconnect")
        .cancel("Keep it")
        .show(ui.ctx());
    on_top(ui.ctx(), disconnect_id());
    if answer == Some(Answer::Confirm) {
        ui.ctx().data_mut(|d| d.insert_temp(asked_id(), true));
    }
}

/// A taken seat: the model's face, its name (on hover only when `narrow`) and an ✕. True when
/// the ✕ was clicked.
fn pill(ui: &mut Ui, name: &str, close: &str, narrow: bool) -> bool {
    let tokens = benthic::look(ui).tokens;
    egui::Frame::new()
        .fill(tokens.raised)
        .stroke(egui::Stroke::new(1.0, tokens.line))
        .corner_radius(16.0)
        .inner_margin(egui::Margin { left: 3, right: 1, top: 1, bottom: 1 })
        .show(ui, |ui| {
            row(ui, 30.0, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add(Avatar::blob_of(name).name(name).here(true).size(24.0).on(tokens.raised)).on_hover_text(name);
                if !narrow {
                    ui.add(Text::new(name).style(TextStyle::Label));
                }
                ui.add(IconButton::new("close", close).role(ButtonRole::Quiet).size(ControlSize::Small)).clicked()
            })
            .inner
        })
        .inner
}

/// The small word before a seat ("Against", "For you").
fn seat_word(ui: &mut Ui, word: &str) {
    let muted = benthic::look(ui).tokens.muted;
    ui.add(Text::new(word).style(TextStyle::Caption).colour(muted));
}

/// Both seats, in a game's top bar (look C, Sagi's pick 15.12): the word "Against" before the
/// model across from the person, "For you" before the model playing in their place. An empty
/// seat keeps its own Connect, whose popover holds only its own message and address. Each ✕
/// asks first. `for_you`: `None` when the game has no seat for the person yet, and then only
/// the seat across shows, as before. A narrow window drops the words.
pub fn seats(ui: &mut Ui, id: &str, title: &str, against: Option<&str>, for_you: Option<Option<&str>>, narrow: bool) {
    let Some(for_you) = for_you else {
        seat(ui, id, title, against, narrow);
        return;
    };
    row(ui, 32.0, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let connect = against.is_none() || for_you.is_none();
        if let Some(name) = against {
            if !narrow {
                seat_word(ui, "Against");
            }
            seat(ui, id, title, Some(name), narrow);
            // 16 to the next: a pill's ✕ sits 2 in from its own edge.
            if for_you.is_some() || connect {
                ui.add_space(6.0);
            }
        }
        if let Some(name) = for_you {
            if !narrow {
                seat_word(ui, "For you");
            }
            if pill(ui, name, "Take my seat back", narrow) {
                overlay::open(ui.ctx(), disconnect_you_id());
            }
            if connect {
                ui.add_space(6.0);
            }
        }
        // One Connect for whatever seat is empty: the message decides where the model sits.
        if connect {
            let response = if narrow {
                ui.add(IconButton::new("plug", "Connect a model").role(ButtonRole::Secondary).size(ControlSize::Small))
            } else {
                ui.add(Button::new("Connect").icon("plug").role(ButtonRole::Secondary).size(ControlSize::Small))
            };
            connect_popover(&response, id, title);
        }
    });
    let name = for_you.unwrap_or("The model");
    let text = format!("{name} stops playing for you, and the board is yours again. The game goes on.");
    let answer = Dialog::new(disconnect_you_id())
        .icon("user")
        .title("Take your seat back?")
        .text(&text)
        .confirm("Take it back")
        .cancel("Keep it")
        .show(ui.ctx());
    on_top(ui.ctx(), disconnect_you_id());
    if answer == Some(Answer::Confirm) {
        ui.ctx().data_mut(|d| d.insert_temp(asked_you_id(), true));
    }
}

/// The quiet line over the board while a model plays for the person: its face, "<name> is
/// playing for you", and "Take my seat back" (the same question as the seat's ✕).
pub fn playing_for_you(ui: &mut Ui, work: egui::Rect, name: &str) {
    let look = benthic::look(ui);
    let words = format!("{name} is playing for you");
    let font = TextStyle::Label.font_id();
    let text_w = ui.painter().layout_no_wrap(words.clone(), font, look.tokens.text).size().x;
    let width = 16.0 + 24.0 + 8.0 + text_w + 16.0 + 168.0 + 8.0;
    let rect = egui::Rect::from_center_size(egui::pos2(work.center().x, work.top() + 32.0), vec2(width.min(work.width() - 16.0), 44.0));
    surface(ui, &look, rect, 22.0, Role::Raised, 0.35);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 6.0))));
    let clicked = row(&mut child, 32.0, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(Avatar::blob_of(name).name(name).here(true).size(24.0).on(look.tokens.raised));
        ui.add(Text::new(&words).style(TextStyle::Label));
        ui.add_space(8.0);
        ui.add(Button::new("Take my seat back").icon("user").role(ButtonRole::Secondary).size(ControlSize::Small)).clicked()
    })
    .inner;
    if clicked {
        overlay::open(ui.ctx(), disconnect_you_id());
    }
}

/// The question before taking the person's seat back from the model playing for them.
pub fn disconnect_you_id() -> egui::Id {
    egui::Id::unique("agon-disconnect-you")
}

fn asked_you_id() -> egui::Id {
    egui::Id::unique("agon-disconnect-you-asked")
}

/// Opens the question before taking the seat back (for a test).
pub fn ask_disconnect_you(ctx: &egui::Context) {
    overlay::open(ctx, disconnect_you_id());
}

/// True once after the person confirmed taking their seat back: the window then empties it.
pub fn take_disconnect_you(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(asked_you_id())).unwrap_or(false)
}

/// Keeps an open question (a Benthic dialog) above its dimmed page. Both float at the same
/// level, and egui brings forward what is clicked: a click on the page, which puts the question
/// away, leaves the page above the question, so the next time it opens it sits under its own page,
/// dimmed and deaf to clicks. While it is open, it is put back on top.
pub fn on_top(ctx: &egui::Context, id: egui::Id) {
    if overlay::is_open(ctx, id) {
        ctx.move_to_top(egui::LayerId::new(egui::Order::Foreground, id));
    }
}

/// Below this width (points) a game's top bar is narrow: the seat takes less room.
pub const NARROW: f32 = 900.0;

/// A row whose items are centred on one line `height` tall (a plain horizontal row centres on
/// a shorter line, and taller items then sit off it).
fn row<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = height;
        ui.horizontal(add).inner
    })
}

/// Opens the question before letting the model go (for a test of how it looks).
pub fn ask_disconnect(ctx: &egui::Context) {
    overlay::open(ctx, disconnect_id());
}

/// True once after the person confirmed letting the model go: the window then empties the seat.
pub fn take_disconnect(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(asked_id())).unwrap_or(false)
}
