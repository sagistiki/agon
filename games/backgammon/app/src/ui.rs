//! The backgammon screen: the bar across the top, the board (flat or in 3D), and beside it
//! the two players with the turns between them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use game_motion::slow;

use backgammon_core::{Ending, Game, Place, Side, Step};
use benthic::feedback::{Loader, Toast, Toasts};
use benthic::icon::Icon;
use benthic::layout::{Align, Column, Egui, Row, Space, Spacer};
use benthic::navigation::{ToolButton, ToolSeparator, Toolbar};
use benthic::overlay::{self, Answer, Dialog, Menu, MenuItem, Popover, dropdown};
use benthic::palette::mix;
use benthic::people::Avatar;
use benthic::surface::{Role, floating, surface};
use benthic::text::{Text, TextStyle};
use benthic::theme::{Look, Mode};
use benthic::widgets::{Badge, Button, ButtonRole, ControlSize, IconButton, Segmented, Tone};
use egui::{Color32, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_3d::camera::{ISOMETRIC, TOP};
use game_3d::{Camera, Renderer};
use game_sound::{Sound, Sounds};

use crate::layout::{
    BAR as BAR_WIDTH, FRAME, HALF, HEIGHT, OUTER_HEIGHT, OUTER_WIDTH, TRAY, WIDTH, point_place,
};
use crate::motion::{Act, Cue, DieShow, Flying, Shown, pace};
use crate::picture::{self, INK, INK_EDGE, IVORY, IVORY_EDGE};
use crate::session::{Event, Opponent, Session, State};
use crate::set3d::{self, BackgammonSet, Marks, Moving, REACH_X, REACH_Z, TALLEST};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
/// What the board gives up at the top while a model plays for the person: the banner's
/// 54 points and a little more, so no checker hides behind it.
const FOR_YOU_ROOM: f32 = 44.0;

/// The side the person takes in the next game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SideChoice {
    White,
    Black,
    Either,
}

/// The checker and die pictures, at one size.
struct Sprites {
    /// White's, then Black's.
    checkers: [egui::TextureHandle; 2],
    /// The six faces, then the six faded.
    dice: [egui::TextureHandle; 12],
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: BackgammonSet,
    texture: Option<egui::TextureId>,
}

pub struct BackgammonUi {
    pub session: Session,
    pub sounds: Sounds,
    mode: Mode,
    /// The place a checker was picked up from, as the mover counts.
    selected: Option<Place>,
    /// The game as it is shown: a moment behind, so every step and roll is seen happening.
    shown: Shown,
    /// Whether the screen has caught up with the game it opened on (what happened before it
    /// opened is not replayed).
    caught_up: bool,
    /// The game ended: its last chord waits until the last checker is down.
    end_waits: bool,
    /// The checkers and dice as pictures, for the size they were drawn at.
    sprites: Option<(u32, Sprites)>,
    /// The flat board's picture, and what it was drawn for.
    flat: Option<((u64, u32), egui::TextureHandle)>,
    view3d: Option<View3d>,
    three_d: bool,
    spin: f32,
    tilt: f32,
    next_opponent: Opponent,
    next_side: SideChoice,
    reveal: bool,
    result_closed: bool,
    saved: HashMap<u64, PathBuf>,
    pub has_home: bool,
    pub go_home: bool,
}

fn clock(time: Duration) -> String {
    let secs = time.as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::White => "White",
        Side::Black => "Black",
    }
}

fn colour(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A small checker, for the cards and the list of turns.
fn small_checker(ui: &Ui, centre: Pos2, radius: f32, side: Side) {
    let (body, edge) = match side {
        Side::White => (colour(IVORY), colour(IVORY_EDGE)),
        Side::Black => (colour(INK), mix(colour(INK_EDGE), Color32::WHITE, 0.45)),
    };
    ui.painter().circle(centre, radius, body, Stroke::new(1.2, edge));
    ui.painter()
        .circle_stroke(centre, radius * 0.58, Stroke::new(1.0, mix(body, edge, 0.5)));
}

fn put(ui: &mut Ui, at: Rect, piece: impl egui::Widget) -> egui::Response {
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    child.add(piece)
}

impl BackgammonUi {
    pub fn new(session: Session, sounds: Sounds) -> BackgammonUi {
        BackgammonUi {
            session,
            sounds,
            mode: Mode::System,
            selected: None,
            shown: Shown::new(),
            end_waits: false,
            caught_up: false,
            sprites: None,
            flat: None,
            view3d: None,
            three_d: false,
            spin: -0.5,
            tilt: 0.12,
            next_opponent: Opponent::Model,
            next_side: SideChoice::White,
            reveal: false,
            result_closed: false,
            saved: HashMap::new(),
            has_home: false,
            go_home: false,
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_gpu(&mut self, gpu: egui_wgpu::RenderState) {
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue);
        let set = BackgammonSet::new(&mut renderer);
        self.view3d = Some(View3d {
            gpu,
            renderer,
            set,
            texture: None,
        });
    }

    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    /// The side whose home is at the bottom of the board.
    fn below(state: &State) -> Side {
        match state.opponent {
            Opponent::Model => state.person,
            Opponent::Person => Side::White,
        }
    }

    /// A place as the side below counts, as the side to move counts.
    fn for_mover(state: &State, place: Place) -> Place {
        match place {
            Place::Point(n) if state.game.turn() != Self::below(state) => Place::Point(25 - n),
            other => other,
        }
    }

    /// The screen. The theme is installed by whoever shows it.
    pub fn show(&mut self, ui: &mut Ui) {
        let look = benthic::look(ui);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, look.tokens.bg);
        let session = self.session.clone();
        let mut state = session.lock();
        if !std::mem::replace(&mut self.caught_up, true) {
            state.events.clear();
            self.shown.restart(state.game.board().clone());
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        let below = Self::below(&state);
        let finished = state.finished();
        for cue in self.shown.advance(now, below, &state.game, finished) {
            match cue {
                Cue::Thrown => self.sounds.play(Sound::Dice),
                Cue::Lands { hit, after } => self.sounds.play_after(
                    if hit { Sound::Capture } else { Sound::Move },
                    Duration::from_secs_f32(after.max(0.0)),
                ),
            }
        }
        if self.shown.is_idle() {
            if std::mem::take(&mut self.end_waits) {
                self.sounds.play(Sound::End);
            }
        } else {
            ui.ctx().request_repaint();
        }
        if let Some(on) = state.want_three_d.take() {
            self.set_three_d(on);
        }
        if let Some(place) = state.want_press.take() {
            self.press(&mut state, place);
        }

        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let panel_width = if body.width() >= 760.0 { PANEL } else { 0.0 };
        let work = Rect::from_min_max(body.min, pos2(body.right() - panel_width, body.bottom()));
        let panel = Rect::from_min_max(pos2(body.right() - panel_width, body.top()), body.max);

        // While a model plays for the person its banner floats over the top of the work area;
        // the board steps down under it.
        let board_area = if state.you.is_some() { Rect::from_min_max(pos2(work.left(), work.top() + FOR_YOU_ROOM), work.max) } else { work };
        self.work(ui, &look, board_area, &mut state);
        if state.you.is_some() {
            game_ui::playing_for_you(ui, work, &state.you_name());
        }
        if panel_width > 0.0 {
            self.panel(ui, &look, panel, &mut state);
        }
        self.toolbar(ui, bar, &mut state);
        self.resign_dialog(ui, &mut state);
        if !state.finished() || state.opponent == Opponent::Model {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
        drop(state);
        for id in Toasts::show(ui.ctx()) {
            if let Some(path) = self.saved.remove(&id) {
                #[cfg(target_os = "macos")]
                let _ = std::process::Command::new("open").arg("-R").arg(&path).spawn();
                #[cfg(not(target_os = "macos"))]
                let _ = path;
            }
        }
    }

    fn name_of(state: &State, side: Side) -> String {
        match state.opponent {
            Opponent::Model if state.model_side() == Some(side) => state.model_name(),
            Opponent::Model => "You".to_owned(),
            Opponent::Person => side_name(side).to_owned(),
        }
    }

    /// How long a thing of `seconds` takes on this screen: nothing where motion is reduced,
    /// longer under `AGON_SLOW`.
    fn pace(look: &Look, seconds: f32) -> f32 {
        if look.reduced_motion { 0.0 } else { seconds * slow() }
    }

    /// Turns what the game did into things to show and hear, in order.
    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        for event in events {
            match event {
                Event::Rolled(side, dice) => {
                    self.selected = None;
                    let seconds = if dice.0 == dice.1 { pace::DOUBLE } else { pace::ROLL };
                    self.shown.push(Act::Roll(side, dice), Self::pace(look, seconds));
                }
                Event::Moved { side, step, by_model } => {
                    // What the other side did is shown slower, to be followed.
                    let mine = !by_model && state.opponent == Opponent::Model;
                    let seconds = pace::step(mine, step.die);
                    let seconds = if step.hit { seconds * pace::HIT } else { seconds };
                    self.shown.push(
                        Act::Step { side, step, back: false },
                        Self::pace(look, seconds),
                    );
                }
                Event::NoMove(side, dice) => {
                    // Held long enough to be read, even with reduced motion: it is a pause to
                    // understand, not an animation.
                    self.shown.push(Act::Wait, pace::NO_MOVE * game_motion::slow());
                    let who = Self::name_of(state, side);
                    let roll = if dice.0 == dice.1 { format!("a double {}", dice.0) } else { format!("{} and {}", dice.0, dice.1) };
                    let (title, why) = if who == "You" {
                        ("No move for you".to_owned(), format!("Your roll, {roll}, has no open point to land on, so your turn passes."))
                    } else {
                        (format!("No move for {who}"), format!("Their roll, {roll}, has no open point to land on, so the turn passes to you."))
                    };
                    Toasts::push(ui.ctx(), Toast::info(title).text(why));
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started(board) => {
                    self.selected = None;
                    self.result_closed = false;
                    self.end_waits = false;
                    self.shown.restart(board);
                    self.sounds.play(Sound::Start);
                }
                Event::Ended(_) | Event::Stopped => {
                    self.selected = None;
                    self.result_closed = false;
                    self.end_waits = true;
                }
                Event::TookBack(side, step) => {
                    self.selected = None;
                    self.shown.push(
                        Act::Step { side, step, back: true },
                        Self::pace(look, pace::BACK),
                    );
                }
                Event::Saved(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let id = Toasts::push(
                        ui.ctx(),
                        Toast::good("Game saved").text(name).action("Show"),
                    );
                    self.saved.insert(id, path);
                }
            }
        }
    }

    /// The checker and die pictures at `unit` pixels a checker, drawn once per size.
    fn sprites(&mut self, ui: &Ui, unit: f32) -> &Sprites {
        let scale = ui.ctx().pixels_per_point();
        let px = (unit * scale).round().max(4.0) as u32;
        if self.sprites.as_ref().is_none_or(|(at, _)| *at != px) {
            let load = |name: &str, pixmap: tiny_skia::Pixmap| {
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [pixmap.width() as usize, pixmap.height() as usize],
                    pixmap.data(),
                );
                ui.ctx().load_texture(name, image, egui::TextureOptions::LINEAR)
            };
            let die_px = (px as f32 * 0.9).round() as u32;
            let sprites = Sprites {
                checkers: [Side::White, Side::Black]
                    .map(|side| load("agon-bg-checker", picture::checker_sprite(side, px as f32))),
                dice: std::array::from_fn(|i| {
                    let (value, faded) = ((i % 6) as u8 + 1, i >= 6);
                    load("agon-bg-die", picture::die_sprite(value, faded, die_px))
                }),
            };
            self.sprites = Some((px, sprites));
        }
        &self.sprites.as_ref().expect("just made").1
    }

    /// The dice and the checkers in the air, over the flat board whose field starts at
    /// `origin`, `alpha` of their full strength.
    fn paint_moving_flat(
        &mut self,
        ui: &Ui,
        origin: Pos2,
        unit: f32,
        below: Side,
        alpha: f32,
        now: f64,
    ) {
        if alpha <= 0.0 {
            return;
        }
        let dice: Vec<DieShow> = self.shown.dice_now(now);
        let flying: Vec<Flying> = self.shown.flying(now);
        let sprites = self.sprites(ui, unit);
        let painter = ui.painter();
        let at = |x: f32, y: f32| origin + vec2(x * unit, y * unit);
        let tint = Color32::from_white_alpha((alpha * 255.0) as u8);
        for die in &dice {
            // Higher in its bounce: a little larger, its shadow further off.
            let size = unit * 0.9 * (1.0 + 0.22 * die.height);
            let centre = at(die.x, die.y) - vec2(0.0, die.height * unit * 0.35);
            let shadow = at(die.x, die.y) + vec2(unit * 0.05, unit * (0.08 + 0.12 * die.height));
            painter.add(egui::Shape::ellipse_filled(
                shadow,
                vec2(unit * 0.42, unit * 0.36),
                Color32::from_black_alpha((alpha * (40.0 - 22.0 * die.height)) as u8),
            ));
            let texture = &sprites.dice[usize::from(die.face.clamp(1, 6) - 1) + if die.used { 6 } else { 0 }];
            let mut mesh = egui::Mesh::with_texture(texture.id());
            mesh.add_rect_with_uv(
                Rect::from_center_size(centre, Vec2::splat(size)),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                tint,
            );
            mesh.rotate(egui::emath::Rot2::from_angle(die.turn), centre);
            painter.add(egui::Shape::mesh(mesh));
        }
        for flying in &flying {
            let (x, y, height) = flying.flat(below);
            let flat = flying.flatness();
            // Lifted only a little, as a chess piece glides: it slides to its place.
            let grow = 1.0 + 0.10 * height;
            let size = vec2(
                unit * picture::SPRITE * grow,
                unit * picture::SPRITE * grow * (0.3 + 0.7 * flat),
            );
            let centre = at(x, y) - vec2(0.0, height * unit * 0.08);
            // The shadow stays on the board, a touch further below as it rises.
            painter.add(egui::Shape::ellipse_filled(
                at(x, y) + vec2(unit * 0.04, unit * (0.06 + 0.06 * height)),
                vec2(unit * 0.44, unit * 0.44 * (0.3 + 0.7 * flat)),
                Color32::from_black_alpha((alpha * (52.0 - 14.0 * height)) as u8),
            ));
            painter.image(
                sprites.checkers[flying.side as usize].id(),
                Rect::from_center_size(centre, size),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                tint,
            );
        }
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, state: &mut State) {
        // The seat across from the person: Connect while empty, the model's pill with an ✕ once taken.
        let narrow = bar.width() < game_ui::NARROW;
        let seat: Option<Option<String>> = if state.model_side().is_some() { Some(state.client.is_some().then(|| state.model_name())) } else { None };
        // The person's own seat: Connect while they hold it, the pill of the model playing for them.
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let may_take_back =
            live && state.board_may_move() && !state.game.steps_this_turn().is_empty();
        let has_turns = !state.game.turns().is_empty() || !state.game.steps_this_turn().is_empty();
        let (mut undo, mut save, mut toggle_3d, mut home, mut start) = (false, false, false, false, false);
        let mut end: Option<String> = None;
        let mut muted = self.sounds.muted;
        let mut day = match self.mode {
            Mode::Light => true,
            Mode::Dark => false,
            Mode::System => benthic::look(ui).night < 0.5,
        };
        let was_day = day;
        let (has_home, has_3d, three_d) = (self.has_home, self.view3d.is_some(), self.three_d);
        let (mut next_opponent, mut next_side) = (self.next_opponent, self.next_side);

        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home
                    && ui
                        .add(
                            IconButton::new("home", "All games")
                                .role(ButtonRole::Quiet)
                                .size(ControlSize::Small),
                        )
                        .clicked()
                {
                    home = true;
                }
            }))
            .add(Icon::new("dice").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Backgammon").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "backgammon", "Backgammon", model.as_deref(), Some(you.as_deref()), narrow);
                }
            }))
            .add(Spacer::grow())
            .add(
                ToolButton::new("undo", "Take back a step")
                    .enabled(may_take_back)
                    .clicked(&mut undo),
            )
            .add(
                ToolButton::new("cube", if three_d { "Flat view" } else { "3D view" })
                    .chosen(three_d)
                    .enabled(has_3d)
                    .clicked(&mut toggle_3d),
            )
            .add(
                ToolButton::new("download", "Save the game")
                    .enabled(has_turns)
                    .clicked(&mut save),
            )
            .add(Egui::new(|ui| {
                let response = ui.add(ToolButton::new("flag", "End the game").enabled(live));
                let menu = Menu::new()
                    .item(MenuItem::new("End with no result").id("stop").icon("stop"))
                    .separator()
                    .item(MenuItem::new("Resign").id("resign").icon("flag").danger(true));
                if live {
                    end = dropdown(&response, menu);
                }
            }))
            .add(ToolSeparator)
            .add(Egui::new(|ui| {
                let response = ui.add(
                    IconButton::new("volume", "Mute the sounds")
                        .morph("volume", "Turn the sounds on", muted)
                        .to_variant(benthic::icon::Variant::Slashed)
                        .role(ButtonRole::Quiet)
                        .size(ControlSize::Small),
                );
                if response.clicked() {
                    muted = !muted;
                }
            }))
            .add(Egui::new(|ui| {
                let response = ui.add(
                    IconButton::new("moon", "Switch to day")
                        .morph("sun", "Switch to night", day)
                        .role(ButtonRole::Quiet)
                        .size(ControlSize::Small),
                );
                if response.clicked() {
                    day = !day;
                }
            }))
            .add(Spacer::fixed(Space::S8))
            .add(Egui::new(|ui| {
                // A narrow window keeps the plus alone, so both seats fit.
                let response = if narrow {
                    ui.add(IconButton::new("plus", "New game").role(ButtonRole::Secondary).size(ControlSize::Medium))
                } else {
                    ui.add(Button::secondary("New game").icon("plus").size(ControlSize::Medium))
                };
                Popover::new().width(300.0).label("New game").show(&response, |ui| {
                    Column::new()
                        .gap(Space::S12)
                        .padding(Space::S16)
                        .align(Align::Stretch)
                        .add(Text::new("Against").style(TextStyle::Caption))
                        .add(
                            Segmented::new(&mut next_opponent)
                                .icon_label_item(Opponent::Model, "robot", "A model")
                                .icon_label_item(Opponent::Person, "users", "A person"),
                        )
                        .add(Text::new("You play").style(TextStyle::Caption))
                        .add(
                            Segmented::new(&mut next_side)
                                .item(SideChoice::White, "White")
                                .item(SideChoice::Black, "Black")
                                .icon_item(SideChoice::Either, "dice", "Either"),
                        )
                        .add(Spacer::fixed(Space::S4))
                        .add(Egui::new(|ui| {
                            let width = ui.available_width();
                            if ui
                                .add(Button::new("Start").icon("play").min_width(width))
                                .clicked()
                            {
                                start = true;
                            }
                        }))
                        .show(ui);
                });
                if start {
                    overlay::close(ui.ctx(), benthic::overlay::popover_id(&response));
                }
            }))
            .add(Spacer::fixed(Space::S4))
            .show(ui, bar);

        self.go_home = home;
        self.next_opponent = next_opponent;
        self.next_side = next_side;
        self.sounds.muted = muted;
        if day != was_day {
            self.mode = if day { Mode::Light } else { Mode::Dark };
        }
        if toggle_3d {
            self.three_d = !self.three_d;
        }
        if undo {
            state.take_back();
        }
        if save && let Err(why) = state.save_record() {
            Toasts::push(ui.ctx(), Toast::bad("Not saved").text(why));
        }
        if start {
            self.start_game(state);
        }
        match end.as_deref() {
            Some("stop") => {
                state.stop();
            }
            Some("resign") => overlay::open(ui.ctx(), resign_id()),
            _ => {}
        }
    }

    fn start_game(&mut self, state: &mut State) {
        let nanos = game_luck::fresh_seed();
        let person = match self.next_side {
            SideChoice::White => Side::White,
            SideChoice::Black => Side::Black,
            SideChoice::Either => {
                if nanos % 2 == 0 { Side::White } else { Side::Black }
            }
        };
        state.new_game(self.next_opponent, person, Game::new(nanos ^ 0x2545_F491_4F6C_DD1D));
    }

    fn resign_dialog(&mut self, ui: &mut Ui, state: &mut State) {
        let model = state.opponent == Opponent::Model;
        let mine = if model { state.person } else { state.game.turn() };
        let line = if model {
            format!("{} wins this game.", state.model_name())
        } else {
            format!("{} resigns and the other side wins.", side_name(mine))
        };
        let answer = Dialog::new(resign_id())
            .icon("flag")
            .title("Resign this game?")
            .text(&line)
            .danger(true)
            .confirm("Resign")
            .cancel("Keep playing")
            .show(ui.ctx());
        game_ui::on_top(ui.ctx(), resign_id());
        if answer == Some(Answer::Confirm) {
            state.resign(mine);
        }
    }

    // ---- the board ----

    /// The steps the chosen checker may make, and where each lands in the field's measures
    /// (seen from the side below).
    fn targets(&self, state: &State) -> Vec<(Step, f32, f32)> {
        let Some(from) = self.selected else {
            return Vec::new();
        };
        let below = Self::below(state);
        let turn = state.game.turn();
        let board = state.game.board();
        let mut out: Vec<(Step, f32, f32)> = Vec::new();
        for step in state.game.legal_steps().into_iter().filter(|s| s.from == from) {
            if out.iter().any(|(s, _, _)| s.to == step.to) {
                continue;
            }
            let (x, y) = match step.to {
                Place::Point(n) => {
                    let seen = if turn == below { n } else { 25 - n };
                    let (x, top) = point_place(seen);
                    // Where the next checker would lie on that point.
                    let there = match board.at(below, seen) {
                        Some((side, count)) if side == turn => count,
                        _ => 0,
                    };
                    let from_edge = 0.5 + f32::from(there.min(4)) * 0.92;
                    (x, if top { from_edge } else { HEIGHT - from_edge })
                }
                _ => {
                    // Off the board: the middle of the mover's half of the tray.
                    let lower = turn == below;
                    (WIDTH + FRAME + TRAY / 2.0, if lower { HEIGHT * 0.75 } else { HEIGHT * 0.25 })
                }
            };
            out.push((step, x, y));
        }
        out
    }

    /// The place under a point of the field, as the side below counts.
    fn place_at(x: f32, y: f32) -> Option<Place> {
        if !(0.0..=HEIGHT).contains(&y) {
            return None;
        }
        if x > WIDTH + FRAME * 0.5 && x < WIDTH + FRAME + TRAY + FRAME * 0.5 {
            return Some(Place::Off);
        }
        if (HALF..=HALF + BAR_WIDTH).contains(&x) {
            return Some(Place::Bar);
        }
        let top = y < HEIGHT / 2.0;
        (1..=24u8)
            .find(|p| {
                let (px, is_top) = point_place(*p);
                is_top == top && (x - px).abs() <= 0.5
            })
            .map(Place::Point)
    }

    /// A press on a place of the board (as the side below counts): pick a checker up, put
    /// it down, or let go of it.
    fn press(&mut self, state: &mut State, seen: Place) {
        if !state.board_may_move() {
            return;
        }
        let place = Self::for_mover(state, seen);
        if let Some(from) = self.selected {
            if from == place {
                self.selected = None;
                return;
            }
            if state.game.find_step(from, place).is_some() {
                state.board_step(from, place);
                // The same checker's place stays chosen while it has more to play.
                self.selected = None;
                return;
            }
        }
        let has_steps = state.game.legal_steps().iter().any(|s| s.from == place);
        if has_steps {
            self.selected = Some(place);
        } else if self.selected.take().is_some() || matches!(place, Place::Point(_) | Place::Bar) {
            // Something that cannot move, or a place that cannot be reached.
            let own = match place {
                Place::Point(n) => state.game.board().count(state.game.turn(), n) > 0,
                Place::Bar => state.game.board().bar(state.game.turn()) > 0,
                Place::Off => false,
            };
            if own || matches!(seen, Place::Point(_)) {
                self.sounds.play(Sound::Illegal);
            }
        }
    }

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(
            work,
            0.0,
            mix(
                mix(t.bg, Color32::BLACK, 0.035),
                mix(t.bg, Color32::BLACK, 0.22),
                look.night,
            ),
        );
        let room = work.shrink(28.0);
        let unit = (room.width() / OUTER_WIDTH).min(room.height() / OUTER_HEIGHT).max(8.0);
        let board = Rect::from_center_size(
            room.center().round(),
            vec2(OUTER_WIDTH * unit, OUTER_HEIGHT * unit),
        );
        let result = (state.finished() && !self.result_closed)
            .then(|| Rect::from_center_size(board.center(), vec2(300.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let seconds = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui
            .ctx()
            .animate_value_with_time(Id::unique("agon-backgammon-depth"), goal, seconds)
            .clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let below = Self::below(state);
        let now = ui.input(|i| i.time);
        // The marks only once everything shown has come to rest: they belong to the game's board.
        let settled = self.shown.is_idle();
        let targets = if settled && state.board_may_move() {
            self.targets(state)
        } else {
            Vec::new()
        };
        // The chosen place as the side below sees it.
        let lifted = self.selected.filter(|_| settled).map(|place| match place {
            Place::Point(n) if state.game.turn() != below => 25 - n,
            Place::Point(n) => n,
            _ => 0,
        });

        let response = ui.interact(work, Id::unique("agon-backgammon-board"), Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Image, true, "The backgammon board")
        });
        let mut pressed: Option<(f32, f32)> = None;

        // The flat board: drawn into a picture whenever the game changes. It is the whole
        // view when flat, and fades over the set at the top of the turn into 3D.
        let pixels = (board.width() * ui.ctx().pixels_per_point()).round().clamp(64.0, 4096.0) as u32;
        let key = (self.shown.revision, pixels);
        if self.flat.as_ref().is_none_or(|(k, _)| *k != key) {
            // The dice and the checkers in the air are drawn over it, each frame.
            let pixmap = picture::draw_with(
                &self.shown.board,
                below,
                &picture::Extras::default(),
                pixels,
                false,
                &self.shown.hidden(),
            );
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            let texture = ui.ctx().load_texture("agon-backgammon", image, egui::TextureOptions::LINEAR);
            self.flat = Some((key, texture));
        }

        if depth > 0.004 && self.view3d.is_some() {
            let ease = depth * depth * (3.0 - 2.0 * depth);
            let mut camera = Camera {
                yaw: self.spin * ease,
                pitch: TOP + (ISOMETRIC + self.tilt - TOP) * ease,
                target: game_3d::vec3(0.0, 0.1 * ease, 0.0),
                half_height: 1.0,
                aspect: work.width() / work.height().max(1.0),
            };
            let top_half = work.height() / (2.0 * unit);
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.07);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            let marks = Marks {
                lifted,
                targets: targets.iter().map(|(_, x, y)| (*x, *y)).collect(),
            };
            let scale = ui.ctx().pixels_per_point();
            let (width, height) = (
                (work.width() * scale).round() as u32,
                (work.height() * scale).round() as u32,
            );
            let moving = Moving {
                hidden: self.shown.hidden(),
                flying: self
                    .shown
                    .flying(now)
                    .iter()
                    .map(|f| (f.side, f.solid(below)))
                    .collect(),
                dice: self.shown.dice_now(now),
            };
            if let Some(view) = self.view3d.as_mut() {
                let scene = view
                    .set
                    .scene(&self.shown.board, below, &moving, &marks, 1.0, camera);
                let (picture, fresh) = view.renderer.render(width, height, &scene);
                let id = match view.texture {
                    Some(id) => {
                        if fresh {
                            view.gpu.renderer.write().update_egui_texture_from_wgpu_texture(
                                &view.gpu.device,
                                picture,
                                wgpu::FilterMode::Linear,
                                id,
                            );
                        }
                        id
                    }
                    None => view.gpu.renderer.write().register_native_texture(
                        &view.gpu.device,
                        picture,
                        wgpu::FilterMode::Linear,
                    ),
                };
                if fresh || view.texture.is_none() {
                    benthic::glass::share(&view.gpu, id, picture);
                }
                view.texture = Some(id);
                ui.painter().image(
                    id,
                    work,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            // Near the top view the flat board lies over the set, fading as it tilts.
            let flat = (1.0 - depth * 3.5).clamp(0.0, 1.0);
            if flat > 0.0
                && let Some((_, texture)) = &self.flat
            {
                ui.painter().image(
                    texture.id(),
                    board,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::from_white_alpha((flat * 255.0) as u8),
                );
            }
            let origin = board.min + vec2(FRAME * unit, FRAME * unit);
            self.paint_moving_flat(ui, origin, unit, below, flat, now);
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.2, 0.8);
                ui.ctx().request_repaint();
            }
            if response.clicked()
                && let Some(pointer) = response.interact_pointer_pos()
                && !result.is_some_and(|card| card.contains(pointer))
                && let Some(hit) = camera.pick(
                    (pointer.x - work.left()) / work.width(),
                    (pointer.y - work.top()) / work.height(),
                    0.0,
                )
            {
                pressed = Some(set3d::field(hit));
            }
        } else {
            // A soft shadow under the board.
            for (grow, alpha) in [(10.0, 10), (6.0, 14), (3.0, 18)] {
                ui.painter().rect_filled(
                    board.expand(grow).translate(vec2(0.0, 4.0)),
                    unit * 0.45 + grow,
                    Color32::from_black_alpha(alpha),
                );
            }
            if let Some((_, texture)) = &self.flat {
                ui.painter().image(
                    texture.id(),
                    board,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            let origin = board.min + vec2(FRAME * unit, FRAME * unit);
            self.paint_moving_flat(ui, origin, unit, below, 1.0, now);
            let at = |x: f32, y: f32| origin + vec2(x * unit, y * unit);
            // The chosen checker: a ring of the accent around the top one of its point.
            if let Some(point) = lifted {
                let lying = crate::layout::checkers(state.game.board(), below);
                let top = lying
                    .iter()
                    .rev()
                    .find(|c| c.point == point && (point != 0 || c.side == state.game.turn()));
                if let Some(c) = top {
                    ui.painter().circle_stroke(
                        at(c.x, c.y),
                        unit * 0.47,
                        Stroke::new((unit * 0.09).max(2.0), t.accent),
                    );
                }
            }
            for (step, x, y) in &targets {
                let centre = at(*x, *y);
                ui.painter().circle_filled(
                    centre,
                    unit * 0.2,
                    Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 210),
                );
                ui.painter()
                    .circle_stroke(centre, unit * 0.2, Stroke::new(1.5, Color32::WHITE));
                if step.hit {
                    ui.painter().circle_stroke(
                        centre,
                        unit * 0.45,
                        Stroke::new((unit * 0.07).max(2.0), t.accent),
                    );
                }
            }
            if response.clicked()
                && let Some(pointer) = response.interact_pointer_pos()
                && !result.is_some_and(|card| card.contains(pointer))
            {
                let v = pointer - origin;
                pressed = Some((v.x / unit, v.y / unit));
            }
        }

        if let Some((x, y)) = pressed {
            match Self::place_at(x, y) {
                Some(place) => self.press(state, place),
                None => self.selected = None,
            }
        }
        if let Some(card) = result {
            self.result_card(ui, look, card, state);
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = match state.game.outcome() {
            Some(outcome) => {
                let who = Self::name_of(state, outcome.winner);
                let wins = if who == "You" { "You win".to_owned() } else { format!("{who} wins") };
                match outcome.ending {
                    Ending::Single => ("Game over", wins, "trophy"),
                    Ending::Gammon => ("Gammon", format!("{wins}, two points"), "trophy"),
                    Ending::Backgammon => ("Backgammon", format!("{wins}, three points"), "trophy"),
                    Ending::Resignation => ("Resigned", wins, "flag"),
                }
            }
            None => ("Stopped", "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-backgammon-result"), Sense::click());
        floating(ui, look, card, 24.0, Role::Surface, 1.0);
        let (mut again, mut close) = (false, false);
        let mut child = ui.new_child(UiBuilder::new().max_rect(card));
        Column::new()
            .gap(Space::S8)
            .padding(Space::S16)
            .align(Align::Center)
            .add(Egui::new(|ui| {
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter().add(egui::Shape::convex_polygon(
                    benthic::shape::icon_tile(tile),
                    mix(t.surface, t.accent, 0.22),
                    Stroke::NONE,
                ));
                Icon::new(icon).size(22.0).paint(
                    ui,
                    Rect::from_center_size(tile.center(), Vec2::splat(22.0)),
                    mix(t.accent, t.text, 0.35),
                );
            }))
            .add(Text::new(title).style(TextStyle::Heading))
            .add(Text::new(&line).colour(t.muted))
            .add(Spacer::fixed(Space::S4))
            .add(
                Row::new()
                    .gap(Space::S8)
                    .add(Egui::new(|ui| {
                        if ui
                            .add(Button::quiet("Look at the board").size(ControlSize::Medium))
                            .clicked()
                        {
                            close = true;
                        }
                    }))
                    .add(Egui::new(|ui| {
                        if ui
                            .add(
                                Button::new("Play again")
                                    .icon("refresh")
                                    .size(ControlSize::Medium),
                            )
                            .clicked()
                        {
                            again = true;
                        }
                    })),
            )
            .show(&mut child);
        if close {
            self.result_closed = true;
        }
        if again {
            let (opponent, person) = (state.opponent, state.person);
            let nanos = game_luck::fresh_seed();
            state.new_game(opponent, person, Game::new(nanos ^ 0x94D0_49BB_1331_11EB));
        }
    }

    // ---- the panel ----

    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment(
            [panel.left_top(), panel.left_bottom()],
            Stroke::new(1.0, t.line),
        );
        let inner = panel.shrink(16.0);
        let below = Self::below(state);
        let above = below.other();
        let reveal = self.reveal && state.model_side() == Some(above);
        let top_height = if reveal { 178.0 } else { 100.0 };
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), top_height));
        let bottom = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 100.0), inner.max);
        let turns = Rect::from_min_max(
            pos2(inner.left(), top.bottom() + 12.0),
            pos2(inner.right(), bottom.top() - 12.0),
        );
        self.player_card(ui, look, top, state, above);
        if turns.height() >= 80.0 {
            self.turn_list(ui, look, turns, state);
        }
        self.player_card(ui, look, bottom, state, below);
    }

    fn player_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State, side: Side) {
        let t = look.tokens;
        let model = state.model_side() == Some(side);
        let live = !state.finished();
        let to_move = live && state.game.turn() == side;
        let fill = surface(ui, look, card, 18.0, Role::Surface, if to_move { 0.6 } else { 0.25 }).fill;
        if to_move {
            let x = card.left() + 3.0;
            ui.painter().line_segment(
                [pos2(x, card.top() + 20.0), pos2(x, card.top() + 62.0)],
                Stroke::new(3.0, t.accent),
            );
        }
        let name = Self::name_of(state, side);
        let name = if name.chars().count() > 22 {
            name.chars().take(21).chain(['…']).collect()
        } else {
            name
        };
        let present = state.model_present();
        let won = state.game.outcome().is_some_and(|o| o.winner == side);
        let status: &str = if !live {
            side_name(side)
        } else if model && state.client.is_none() {
            "Not connected"
        } else if model && !present {
            "Away"
        } else if model && to_move {
            "Thinking"
        } else if to_move {
            "To move"
        } else {
            "Waiting"
        };
        let pips = format!("{} pips", state.game.board().pips(side));
        let off = state.game.board().off(side);
        let time = clock(state.time_used(side));
        let reveal_now = self.reveal;
        let reveal = std::cell::Cell::new(reveal_now);

        let mut child = ui.new_child(UiBuilder::new().max_rect(card));
        let mut column = Column::new()
            .gap(Space::S8)
            .padding(Space::S12)
            .align(Align::Stretch)
            .add(
                Row::new()
                    .gap(Space::S12)
                    .align(Align::Center)
                    .add(Egui::new(|ui| {
                        let avatar = if model {
                            Avatar::blob_of(&name).here(present)
                        } else {
                            Avatar::blob_of(if name == "You" { "the person" } else { &name })
                        };
                        ui.add(avatar.name(&name).size(40.0).on(fill));
                    }))
                    .add(
                        Column::new()
                            .gap(Space::S4)
                            .add(
                                Row::new()
                                    .gap(Space::S8)
                                    .align(Align::Center)
                                    .add(Text::new(&name).style(TextStyle::Label))
                                    .add(Egui::new(|ui| {
                                        let (r, response) =
                                            ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                        small_checker(ui, r.center(), 8.0, side);
                                        let label = format!("plays {}", side.name());
                                        response.widget_info(|| {
                                            WidgetInfo::labeled(egui::Role::Image, true, &label)
                                        });
                                    })),
                            )
                            .add(Egui::new(|ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if won {
                                        ui.add(
                                            Badge::new("Winner")
                                                .tone(Tone::Good)
                                                .icon("trophy")
                                                .height(18.0),
                                        );
                                    } else {
                                        if status == "Thinking" {
                                            ui.add(Loader::new().size(14.0).label("Thinking"));
                                        }
                                        ui.add(
                                            Text::new(status)
                                                .style(TextStyle::Caption)
                                                .colour(t.muted),
                                        );
                                    }
                                });
                            })),
                    )
                    .add(Spacer::grow())
                    .add(Egui::new(|ui| {
                        if model {
                            let response = ui.add(
                                IconButton::new("eye", "Hide the model's reasons")
                                    .morph("eye", "Show the model's reasons", !reveal_now)
                                    .to_variant(benthic::icon::Variant::Slashed)
                                    .role(ButtonRole::Quiet)
                                    .size(ControlSize::Small),
                            );
                            if response.clicked() {
                                reveal.set(!reveal_now);
                            }
                        }
                    })),
            )
            .add(
                Row::new()
                    .gap(Space::S8)
                    .align(Align::Center)
                    .add(Badge::new(&pips).height(24.0))
                    .add(Egui::new(|ui| {
                        if off > 0 {
                            ui.add(Badge::new(&format!("{off} off")).icon("check").height(24.0));
                        }
                    }))
                    .add(Spacer::grow())
                    .add(
                        Badge::new(&time)
                            .tone(if to_move { Tone::Accent } else { Tone::Plain })
                            .icon("clock")
                            .height(24.0),
                    ),
            );
        if model && reveal_now {
            let reason = state.last_reason().map(str::to_owned);
            column = column.add(Egui::new(move |ui| {
                let (area, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
                surface(ui, look, area, 12.0, Role::Well, 0.0);
                let words = reason
                    .clone()
                    .unwrap_or_else(|| "No reason given yet.".to_owned());
                let galley = ui.painter().layout(
                    words.clone(),
                    TextStyle::Caption.font_id(),
                    if reason.is_some() { t.text } else { t.muted },
                    area.width() - 20.0,
                );
                let clip = ui.painter().with_clip_rect(area.shrink2(vec2(10.0, 8.0)));
                clip.galley(area.min + vec2(10.0, 8.0), galley, t.text);
                response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, &words));
            }));
        }
        column.show(&mut child);
        self.reveal = reveal.get();
    }

    fn turn_list(&mut self, ui: &mut Ui, look: &Look, area: Rect, state: &State) {
        let t = look.tokens;
        surface(ui, look, area, 18.0, Role::Surface, 0.25);
        let turns = state.game.turns();
        let body = area.shrink2(vec2(0.0, 8.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        if turns.is_empty() {
            let mut centre = child.new_child(UiBuilder::new().max_rect(Rect::from_center_size(
                body.center(),
                vec2(body.width() - 32.0, 20.0),
            )));
            centre.vertical_centered(|ui| {
                ui.add(Text::new("No turns yet").style(TextStyle::Caption).colour(t.muted));
            });
            return;
        }
        let row_height = 30.0;
        egui::ScrollArea::vertical()
            .id_salt("agon-backgammon-turns")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    vec2(body.width(), turns.len() as f32 * row_height),
                    Sense::hover(),
                );
                for (i, turn) in turns.iter().enumerate() {
                    let top = rect.top() + i as f32 * row_height;
                    let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                    if !ui.is_rect_visible(line) {
                        continue;
                    }
                    if i + 1 == turns.len() {
                        ui.painter().rect_filled(
                            line.shrink2(vec2(10.0, 2.0)),
                            8.0,
                            mix(t.surface, t.accent, 0.22),
                        );
                    }
                    let mid = line.center().y;
                    let text_at = |x: f32, w: f32, size: f32| {
                        Rect::from_min_size(pos2(x, mid - size * 0.7), vec2(w, size * 1.4))
                    };
                    put(
                        ui,
                        text_at(line.left() + 18.0, 26.0, 11.5),
                        Text::new(&format!("{}", i + 1))
                            .style(TextStyle::Caption)
                            .colour(t.muted),
                    );
                    small_checker(ui, pos2(line.left() + 56.0, mid), 7.0, turn.side);
                    put(
                        ui,
                        text_at(line.left() + 72.0, 40.0, 13.0),
                        Text::new(&format!("{}{}", turn.dice.0, turn.dice.1))
                            .style(TextStyle::Label)
                            .colour(t.muted),
                    );
                    put(
                        ui,
                        text_at(line.left() + 112.0, line.width() - 126.0, 13.0),
                        Text::new(&turn.notation()).style(TextStyle::Label),
                    );
                }
            });
    }
}


fn resign_id() -> Id {
    Id::unique("agon-backgammon-resign")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(opponent: Opponent, person: Side, first: Side, roll: (u8, u8)) -> BackgammonUi {
        let session = Session::new();
        session
            .lock()
            .new_game(opponent, person, Game::with_rolls(first, &[roll, (3, 1)]));
        BackgammonUi::new(session, Sounds::silent())
    }

    #[test]
    fn every_place_of_the_board_is_found_under_the_pointer() {
        for point in 1..=24u8 {
            let (x, top) = point_place(point);
            for from_edge in [0.2, 2.5, 4.9] {
                let y = if top { from_edge } else { HEIGHT - from_edge };
                assert_eq!(BackgammonUi::place_at(x, y), Some(Place::Point(point)));
                assert_eq!(BackgammonUi::place_at(x + 0.4, y), Some(Place::Point(point)));
            }
        }
        assert_eq!(BackgammonUi::place_at(HALF + BAR_WIDTH / 2.0, 3.0), Some(Place::Bar));
        assert_eq!(
            BackgammonUi::place_at(WIDTH + FRAME + TRAY / 2.0, 8.0),
            Some(Place::Off)
        );
        assert_eq!(BackgammonUi::place_at(3.0, -0.3), None);
    }

    #[test]
    fn a_press_picks_a_checker_up_and_the_next_puts_it_down() {
        let mut ui = screen(Opponent::Model, Side::White, Side::White, (6, 1));
        let session = ui.session.clone();
        let mut state = session.lock();
        // A place with nothing to move chooses nothing.
        ui.press(&mut state, Place::Point(10));
        assert_eq!(ui.selected, None);
        ui.press(&mut state, Place::Point(13));
        assert_eq!(ui.selected, Some(Place::Point(13)));
        let targets: Vec<Place> = ui.targets(&state).iter().map(|(s, _, _)| s.to).collect();
        // The 6 is open; the 1 would land on the five checkers Black keeps on White's 12.
        assert_eq!(targets, [Place::Point(7)]);
        // The same place again lets go of it.
        ui.press(&mut state, Place::Point(13));
        assert_eq!(ui.selected, None);
        ui.press(&mut state, Place::Point(13));
        ui.press(&mut state, Place::Point(7));
        assert_eq!(state.game.steps_this_turn().len(), 1);
        assert_eq!(state.game.steps_this_turn()[0].to_string(), "13/7");
        // The second die ends the turn; then the board is the model's and presses do nothing.
        ui.press(&mut state, Place::Point(8));
        ui.press(&mut state, Place::Point(7));
        assert_eq!(state.game.turns().len(), 1);
        assert_eq!(state.game.turn(), Side::Black);
        ui.press(&mut state, Place::Point(12));
        assert_eq!(ui.selected, None);
    }

    #[test]
    fn two_people_share_one_board_seen_from_whites_side() {
        let mut ui = screen(Opponent::Person, Side::White, Side::Black, (6, 1));
        let session = ui.session.clone();
        let mut state = session.lock();
        // Black's 13-point is where White counts 12; Black's 7 is White's 18.
        ui.press(&mut state, Place::Point(12));
        assert_eq!(ui.selected, Some(Place::Point(13)));
        let seen: Vec<(f32, f32)> = ui.targets(&state).iter().map(|(_, x, y)| (*x, *y)).collect();
        // The 6 lands on the top row (White's 18), an empty point: at its edge.
        assert!(seen.contains(&(point_place(18).0, 0.5)), "{seen:?}");
        ui.press(&mut state, Place::Point(18));
        assert_eq!(state.game.steps_this_turn()[0].to_string(), "13/7");
    }
}
