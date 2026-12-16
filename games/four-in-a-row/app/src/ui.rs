//! The four in a row screen: the bar across the top, the frame (flat or in 3D), and beside it
//! the two players with the moves between them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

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
use four_in_a_row_core::{Cell, Outcome, Side};
use game_3d::{Camera, Renderer};
use game_motion::slow;
use game_sound::{Sound, Sounds};

use crate::motion::{ABOVE, Act, Cue, Shown};
use crate::picture::{self, DISC, HEIGHT, RED, WIDTH, YELLOW, cell_centre, column_at};
use crate::session::{Event, Opponent, Session, State};
use crate::set3d::{self, FourSet, Moving, REACH_X, REACH_Z};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
/// The angled 3D view's pitch: from straight ahead (the flat view) up to this.
const ANGLED: f32 = 0.42;

/// The side the person takes in the next game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SideChoice {
    First,
    Second,
    Either,
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: FourSet,
    texture: Option<egui::TextureId>,
}

/// The frame drawn flat: its back and its face, at one size.
struct Flat {
    px: u32,
    back: egui::TextureHandle,
    face: egui::TextureHandle,
    /// Red, then yellow.
    discs: [egui::TextureHandle; 2],
}

pub struct FourUi {
    pub session: Session,
    pub sounds: Sounds,
    mode: Mode,
    shown: Shown,
    caught_up: bool,
    end_waits: bool,
    flat: Option<Flat>,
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
        Side::First => "Red",
        Side::Second => "Yellow",
    }
}

fn colour(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A small disc, for the cards and the list of moves.
fn small_disc(ui: &Ui, centre: Pos2, radius: f32, side: Side) {
    let body = colour(if side == Side::First { RED } else { YELLOW });
    ui.painter().circle(centre, radius, body, Stroke::new(1.0, mix(body, Color32::BLACK, 0.35)));
    ui.painter().circle_stroke(centre, radius * 0.58, Stroke::new(1.0, mix(body, Color32::BLACK, 0.18)));
}

fn put(ui: &mut Ui, at: Rect, piece: impl egui::Widget) -> egui::Response {
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    child.add(piece)
}

fn load(ui: &Ui, name: &str, pixmap: tiny_skia::Pixmap) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_premultiplied(
        [pixmap.width() as usize, pixmap.height() as usize],
        pixmap.data(),
    );
    ui.ctx().load_texture(name, image, egui::TextureOptions::LINEAR)
}

impl FourUi {
    pub fn new(session: Session, sounds: Sounds) -> FourUi {
        FourUi {
            session,
            sounds,
            mode: Mode::System,
            shown: Shown::new(),
            caught_up: false,
            end_waits: false,
            flat: None,
            view3d: None,
            three_d: false,
            spin: -0.55,
            tilt: 0.0,
            next_opponent: Opponent::Model,
            next_side: SideChoice::First,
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
        let set = FourSet::new(&mut renderer);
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

    /// The screen. The theme is installed by whoever shows it.
    pub fn show(&mut self, ui: &mut Ui) {
        let look = benthic::look(ui);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, look.tokens.bg);
        let session = self.session.clone();
        let mut state = session.lock();
        if !std::mem::replace(&mut self.caught_up, true) {
            state.events.clear();
            let lit = match state.game.outcome() {
                Some(Outcome::Line(_, cells)) => Some(cells.clone()),
                _ => None,
            };
            self.shown.restart(lit);
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        for cue in self.shown.advance(now) {
            match cue {
                Cue::Lands { after } => self.sounds.play_after(Sound::Move, Duration::from_secs_f32(after.max(0.0))),
                Cue::Line { after } => self.sounds.play_after(Sound::Promotion, Duration::from_secs_f32(after.max(0.0))),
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

        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let panel_width = if body.width() >= 760.0 { PANEL } else { 0.0 };
        let work = Rect::from_min_max(body.min, pos2(body.right() - panel_width, body.bottom()));
        let panel = Rect::from_min_max(pos2(body.right() - panel_width, body.top()), body.max);

        self.work(ui, &look, work, &mut state);
        // While a model plays for the person its banner floats over the top of the work area, in
        // the room kept over the frame for a waiting disc (which no hand holds meanwhile).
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

    fn pace(look: &Look) -> f32 {
        if look.reduced_motion { 0.0 } else { slow() }
    }

    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        for event in events {
            match event {
                Event::Dropped { side, cell, by_model } => {
                    let own = !by_model && state.opponent == Opponent::Model;
                    self.shown.push(Act::drop(side, cell, own), Self::pace(look));
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started => {
                    self.result_closed = false;
                    self.end_waits = false;
                    self.shown.restart(None);
                    self.sounds.play(Sound::Start);
                }
                Event::Ended(outcome) => {
                    self.result_closed = false;
                    self.end_waits = true;
                    if let Outcome::Line(_, cells) = outcome {
                        self.shown.push(Act::Line(cells), Self::pace(look));
                    }
                }
                Event::Stopped => {
                    self.result_closed = false;
                    self.end_waits = true;
                }
                Event::TookBack(undone) => {
                    for placed in undone {
                        self.shown.push(Act::Lift { side: placed.side, cell: placed.cell }, Self::pace(look));
                    }
                }
                Event::Saved(path) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let id = Toasts::push(ui.ctx(), Toast::good("Game saved").text(name).action("Show"));
                    self.saved.insert(id, path);
                }
            }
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
        // Something of the person's own to take back.
        let may_take_back = live
            && state.you.is_none()
            && match state.opponent {
                Opponent::Person => !state.game.drops().is_empty(),
                Opponent::Model => state.game.drops().iter().any(|p| p.side == state.person),
            };
        let has_turns = !state.game.drops().is_empty();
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
            .add(Icon::new("grid").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Four in a row").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "four_in_a_row", "Four in a row", model.as_deref(), Some(you.as_deref()), narrow);
                }
            }))
            .add(Spacer::grow())
            .add(
                ToolButton::new("undo", "Take back a move")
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
                                .item(SideChoice::First, "Red, first")
                                .item(SideChoice::Second, "Yellow")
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
            SideChoice::First => Side::First,
            SideChoice::Second => Side::Second,
            SideChoice::Either if nanos % 2 == 0 => Side::First,
            SideChoice::Either => Side::Second,
        };
        state.new_game(self.next_opponent, person);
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

    // ---- the frame ----

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(
            work,
            0.0,
            mix(mix(t.bg, Color32::BLACK, 0.035), mix(t.bg, Color32::BLACK, 0.22), look.night),
        );
        // Room over the frame for a disc waiting over its column.
        let room = Rect::from_min_max(work.min + vec2(28.0, 28.0), work.max - vec2(28.0, 28.0));
        let unit = (room.width() / WIDTH).min(room.height() / (HEIGHT - ABOVE + 0.2)).max(6.0);
        let frame = Rect::from_center_size(
            room.center() + vec2(0.0, (-ABOVE + 0.2) * unit * 0.5),
            vec2(WIDTH * unit, HEIGHT * unit),
        );
        let settled = self.shown.is_idle();
        let result = (state.finished() && !self.result_closed && settled)
            .then(|| Rect::from_center_size(frame.center(), vec2(300.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui.ctx().animate_value_with_time(Id::unique("agon-four-depth"), goal, fade).clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let now = ui.input(|i| i.time);
        let view = self.shown.view(state.game.board());
        let moving = self.shown.moving(now);
        let lit = self.shown.lit.clone();
        let last = state.game.drops().last().map(|d| d.cell).filter(|_| settled && lit.is_none());

        let response = ui.interact(work, Id::unique("agon-four-board"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The frame of four in a row"));
        let mut pressed: Option<u8> = None;
        let at = |x: f32, y: f32| frame.min + vec2(x * unit, y * unit);

        let px = (unit * ui.ctx().pixels_per_point()).round().max(6.0) as u32;
        if self.flat.as_ref().is_none_or(|f| f.px != px) {
            let u = px as f32;
            let disc_px = (u * (DISC * 2.0 + 0.12)).ceil() as u32;
            self.flat = Some(Flat {
                px,
                back: load(ui, "agon-four-back", picture::back(u)),
                face: load(ui, "agon-four-face", picture::face(u)),
                discs: [
                    load(ui, "agon-four-red", picture::disc_sprite(Side::First, disc_px)),
                    load(ui, "agon-four-yellow", picture::disc_sprite(Side::Second, disc_px)),
                ],
            });
        }

        if depth > 0.004 && self.view3d.is_some() {
            let ease = depth * depth * (3.0 - 2.0 * depth);
            let centre_shift = (work.center() - frame.center()) / unit;
            let mut camera = Camera {
                yaw: self.spin * ease,
                pitch: (ANGLED + self.tilt) * ease,
                target: game_3d::vec3(centre_shift.x * (1.0 - ease), HEIGHT / 2.0 - centre_shift.y * (1.0 - ease), 0.0),
                half_height: 1.0,
                aspect: work.width() / work.height().max(1.0),
            };
            let front_half = work.height() / (2.0 * unit);
            camera.fit_box(REACH_X, 0.0, REACH_Z, 1.1);
            camera.half_height = front_half + (camera.half_height.max(HEIGHT * 0.58) - front_half) * ease;
            let moving3d = Moving {
                falling: moving.map(|m| (m.side, m.col, m.down)),
                hidden: Vec::new(),
                rings: lit.iter().flat_map(|(cells, s)| cells.iter().map(move |c| (*c, *s))).collect(),
            };
            let scale = ui.ctx().pixels_per_point();
            let (width, height) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(v) = self.view3d.as_mut() {
                let scene = v.set.scene(&view, &moving3d, camera);
                let (pic, fresh) = v.renderer.render(width, height, &scene);
                let id = match v.texture {
                    Some(id) => {
                        if fresh {
                            v.gpu.renderer.write().update_egui_texture_from_wgpu_texture(&v.gpu.device, pic, wgpu::FilterMode::Linear, id);
                        }
                        id
                    }
                    None => v.gpu.renderer.write().register_native_texture(&v.gpu.device, pic, wgpu::FilterMode::Linear),
                };
                if fresh || v.texture.is_none() {
                    benthic::glass::share(&v.gpu, id, pic);
                }
                v.texture = Some(id);
                ui.painter().image(id, work, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let flat = (1.0 - depth * 3.5).clamp(0.0, 1.0);
            if flat > 0.0 {
                self.paint_flat(ui, frame, unit, &view, moving, lit.as_ref(), last, flat);
            }
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.3, 0.6);
                ui.ctx().request_repaint();
            }
            if response.clicked()
                && let Some(pointer) = response.interact_pointer_pos()
                && !result.is_some_and(|card| card.contains(pointer))
            {
                pressed = set3d::column_under(&camera, (pointer.x - work.left()) / work.width());
            }
        } else {
            self.paint_flat(ui, frame, unit, &view, moving, lit.as_ref(), last, 1.0);
            // The column under the pointer, and the disc that would drop into it.
            if state.board_may_move()
                && settled
                && let Some(p) = response.hover_pos()
                && let Some(col) = column_at((p.x - frame.left()) / unit)
                && state.game.board().height(col) < four_in_a_row_core::ROWS
            {
                let (x, _) = cell_centre(Cell { col, row: 0 });
                let lane = Rect::from_min_max(at(x - 0.48, 0.12), at(x + 0.48, picture::TOP + 6.0 - 0.05));
                ui.painter().rect_filled(lane, unit * 0.2, Color32::from_white_alpha(18));
                if let Some(flat) = &self.flat {
                    let side = state.game.turn();
                    let size = unit * (DISC * 2.0 + 0.12);
                    ui.painter().image(
                        flat.discs[side as usize].id(),
                        Rect::from_center_size(at(x, ABOVE), Vec2::splat(size)),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::from_white_alpha(150),
                    );
                }
            }
            if response.clicked()
                && let Some(pointer) = response.interact_pointer_pos()
                && !result.is_some_and(|card| card.contains(pointer))
            {
                pressed = column_at((pointer.x - frame.left()) / unit);
            }
        }

        if let Some(col) = pressed
            && settled
            && state.board_may_move()
        {
            state.board_drop(col);
        }
        if let Some(card) = result {
            self.result_card(ui, look, card, state);
        }
    }

    /// The frame flat: its back, the discs (the one falling too), its face, and the rings.
    #[allow(clippy::too_many_arguments)]
    fn paint_flat(
        &self,
        ui: &Ui,
        frame: Rect,
        unit: f32,
        view: &four_in_a_row_core::Board,
        moving: Option<crate::motion::Moving>,
        lit: Option<&(Vec<Cell>, f32)>,
        last: Option<Cell>,
        alpha: f32,
    ) {
        let Some(flat) = &self.flat else { return };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = Color32::from_white_alpha((alpha * 255.0) as u8);
        let at = |x: f32, y: f32| frame.min + vec2(x * unit, y * unit);
        let size = unit * (DISC * 2.0 + 0.12);
        // The frame's whole picture, feet included, is drawn from its corner.
        let px = flat.px as f32;
        let whole = Rect::from_min_size(
            frame.min,
            vec2((WIDTH * px).ceil(), (HEIGHT * px).ceil()) * (unit / px),
        );
        ui.painter().image(flat.back.id(), whole, uv, tint);
        for (cell, side) in view.discs() {
            let (x, y) = cell_centre(cell);
            ui.painter().image(flat.discs[side as usize].id(), Rect::from_center_size(at(x, y), Vec2::splat(size)), uv, tint);
        }
        if let Some(m) = moving {
            let (x, _) = cell_centre(Cell { col: m.col, row: 0 });
            ui.painter().image(
                flat.discs[m.side as usize].id(),
                Rect::from_center_size(at(x, m.down), Vec2::splat(size)),
                uv,
                Color32::from_white_alpha((alpha * m.shown * 255.0) as u8),
            );
        }
        ui.painter().image(flat.face.id(), whole, uv, tint);
        let gold = |a: f32| Color32::from_rgba_unmultiplied(255, 224, 122, (alpha * a * 255.0) as u8);
        if let Some((cells, s)) = lit {
            for cell in cells {
                let (x, y) = cell_centre(*cell);
                ui.painter().circle_stroke(at(x, y), unit * (picture::HOLE + 0.04), Stroke::new(unit * 0.08, gold(*s)));
            }
        } else if let Some(cell) = last {
            let (x, y) = cell_centre(cell);
            ui.painter().circle_stroke(at(x, y), unit * (picture::HOLE + 0.03), Stroke::new((unit * 0.04).max(1.5), gold(0.9)));
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = match state.game.outcome() {
            Some(outcome) => match outcome.winner() {
                Some(winner) => {
                    let who = Self::name_of(state, winner);
                    let wins = if who == "You" { "You win".to_owned() } else { format!("{who} wins") };
                    match outcome {
                        Outcome::Resigned(_) => ("Resigned", wins, "flag"),
                        _ => ("Four in a row", wins, "trophy"),
                    }
                }
                None => ("Draw", "The frame is full, no four in a line".to_owned(), "contrast"),
            },
            None => ("Stopped", "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-four-result"), Sense::click());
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
                Icon::new(icon).size(22.0).paint(ui, Rect::from_center_size(tile.center(), Vec2::splat(22.0)), mix(t.accent, t.text, 0.35));
            }))
            .add(Text::new(title).style(TextStyle::Heading))
            .add(Text::new(&line).colour(t.muted))
            .add(Spacer::fixed(Space::S4))
            .add(
                Row::new()
                    .gap(Space::S8)
                    .add(Egui::new(|ui| {
                        if ui.add(Button::quiet("Look at the frame").size(ControlSize::Medium)).clicked() {
                            close = true;
                        }
                    }))
                    .add(Egui::new(|ui| {
                        if ui.add(Button::new("Play again").icon("refresh").size(ControlSize::Medium)).clicked() {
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
            state.new_game(opponent, person);
        }
    }

    // ---- the panel ----

    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink(16.0);
        let below = match state.opponent {
            Opponent::Model => state.person,
            Opponent::Person => Side::First,
        };
        let above = below.other();
        let reveal = self.reveal && state.model_side() == Some(above);
        let top_height = if reveal { 178.0 } else { 100.0 };
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), top_height));
        let bottom = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 100.0), inner.max);
        let moves = Rect::from_min_max(pos2(inner.left(), top.bottom() + 12.0), pos2(inner.right(), bottom.top() - 12.0));
        self.player_card(ui, look, top, state, above);
        if moves.height() >= 80.0 {
            self.move_list(ui, look, moves, state);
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
        let won = state.game.outcome().is_some_and(|o| o.winner() == Some(side));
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
        let played = state.game.drops().iter().filter(|d| d.side == side).count();
        let pips = format!("{} left", 21 - played);
        let off = 0u8;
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
                                        small_disc(ui, r.center(), 8.0, side);
                                        let label = format!("plays {}", side_name(side).to_lowercase());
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
                            ui.add(Badge::new(&format!("{off}")).icon("crown").height(24.0));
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

    fn move_list(&mut self, ui: &mut Ui, look: &Look, area: Rect, state: &State) {
        let t = look.tokens;
        surface(ui, look, area, 18.0, Role::Surface, 0.25);
        let drops = state.game.drops();
        let body = area.shrink2(vec2(0.0, 8.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        if drops.is_empty() {
            let mut centre = child.new_child(UiBuilder::new().max_rect(Rect::from_center_size(body.center(), vec2(body.width() - 32.0, 20.0))));
            centre.vertical_centered(|ui| {
                ui.add(Text::new("No moves yet").style(TextStyle::Caption).colour(t.muted));
            });
            return;
        }
        let row_height = 30.0;
        egui::ScrollArea::vertical()
            .id_salt("agon-four-moves")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(body.width(), drops.len() as f32 * row_height), Sense::hover());
                for (i, drop) in drops.iter().enumerate() {
                    let top = rect.top() + i as f32 * row_height;
                    let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                    if !ui.is_rect_visible(line) {
                        continue;
                    }
                    if i + 1 == drops.len() {
                        ui.painter().rect_filled(line.shrink2(vec2(10.0, 2.0)), 8.0, mix(t.surface, t.accent, 0.22));
                    }
                    let mid = line.center().y;
                    let text_at = |x: f32, w: f32, size: f32| Rect::from_min_size(pos2(x, mid - size * 0.7), vec2(w, size * 1.4));
                    put(ui, text_at(line.left() + 18.0, 26.0, 11.5), Text::new(&format!("{}", i + 1)).style(TextStyle::Caption).colour(t.muted));
                    small_disc(ui, pos2(line.left() + 56.0, mid), 7.0, drop.side);
                    put(
                        ui,
                        text_at(line.left() + 74.0, line.width() - 90.0, 13.0),
                        Text::new(&format!("column {}", drop.cell.col + 1)).style(TextStyle::Label),
                    );
                }
            });
    }
}

fn resign_id() -> Id {
    Id::unique("agon-four-resign")
}
