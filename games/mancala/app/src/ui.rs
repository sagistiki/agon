//! The mancala screen: the bar across the top, the carved board (flat or in 3D), and beside it
//! the two players with the moves between them. Every stone keeps its own colour and glides
//! from pit to pit as it is sown; the person sows by clicking one of their pits.

use std::cell::Cell;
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
use egui::{Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_3d::camera::TOP;
use game_3d::{Camera, Renderer};
use game_motion::slow;
use game_sound::{Sound, Sounds};
use mancala_core::{Outcome, Side, Spot};

use crate::art;
use crate::layout::{self, HEIGHT, PIT_RX, PIT_RY, STONE, STORE_HX, STORE_HY, WIDTH};
use crate::motion::{Cue, Shown};
use crate::picture::spots;
use crate::session::{Event, Opponent, Session, State};
use crate::set3d::{self, MancalaSet, Placed, REACH_X, REACH_Z, TALLEST};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
const ANGLED: f32 = 0.85;
const GOLD: Color32 = Color32::from_rgb(255, 214, 120);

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
    set: MancalaSet,
    texture: Option<egui::TextureId>,
}

struct Art {
    board: egui::TextureHandle,
    stones: Vec<egui::TextureHandle>,
}

/// Where a stone is drawn now, and how high it floats.
#[derive(Clone, Copy, Debug)]
struct Anim {
    x: f32,
    y: f32,
    lift: f32,
}

pub struct MancalaUi {
    pub session: Session,
    pub sounds: Sounds,
    mode: Mode,
    shown: Shown,
    caught_up: bool,
    end_waits: bool,
    art: Option<Art>,
    view3d: Option<View3d>,
    three_d: bool,
    spin: f32,
    tilt: f32,
    anims: HashMap<usize, Anim>,
    snap: bool,
    next_opponent: Opponent,
    next_side: SideChoice,
    next_stones: u8,
    reveal: bool,
    result_closed: bool,
    saved: HashMap<u64, PathBuf>,
    pub has_home: bool,
    pub go_home: bool,
}

fn texture(ui: &Ui, name: &str, pixmap: &tiny_skia::Pixmap) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
    let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
    ui.ctx().load_texture(name, image, options)
}

fn clock(time: Duration) -> String {
    let secs = time.as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn put(ui: &mut Ui, at: Rect, piece: impl egui::Widget) -> egui::Response {
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    child.add(piece)
}

impl MancalaUi {
    pub fn new(session: Session, sounds: Sounds) -> MancalaUi {
        MancalaUi {
            session,
            sounds,
            mode: Mode::System,
            shown: Shown::new(),
            caught_up: false,
            end_waits: false,
            art: None,
            view3d: None,
            three_d: false,
            spin: 0.0,
            tilt: 0.0,
            anims: HashMap::new(),
            snap: true,
            next_opponent: Opponent::Model,
            next_side: SideChoice::First,
            next_stones: 4,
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
        let set = MancalaSet::new(&mut renderer);
        self.view3d = Some(View3d { gpu, renderer, set, texture: None });
    }

    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    fn ensure_art(&mut self, ui: &Ui) {
        if self.art.is_none() {
            self.art = Some(Art {
                board: texture(ui, "agon-mancala-board", art::board()),
                stones: (0..art::COLOURS).map(|c| texture(ui, &format!("agon-mancala-stone-{c}"), art::stone(c))).collect(),
            });
        }
    }

    /// Whose row is at the bottom: the person's against a model, the first side's otherwise.
    fn viewer(state: &State) -> Side {
        match state.opponent {
            Opponent::Model => state.person,
            Opponent::Person => Side::First,
        }
    }

    fn name_of(state: &State, side: Side) -> String {
        match state.opponent {
            Opponent::Model if state.model_side() == Some(side) => state.model_name(),
            Opponent::Model => "You".to_owned(),
            Opponent::Person => if side == Side::First { "First".to_owned() } else { "Second".to_owned() },
        }
    }

    /// The screen. The theme is installed by whoever shows it.
    pub fn show(&mut self, ui: &mut Ui) {
        let look = benthic::look(ui);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, look.tokens.bg);
        self.ensure_art(ui);
        let session = self.session.clone();
        let mut state = session.lock();
        if !std::mem::replace(&mut self.caught_up, true) {
            state.events.clear();
            self.shown.catch_up(state.game.board(), state.game.moves().last());
            self.snap = true;
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        for cue in self.shown.advance(now) {
            match cue {
                Cue::Lift => {}
                Cue::Stone => self.sounds.play(Sound::Move),
                Cue::Gather => self.sounds.play(Sound::Capture),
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
        let panel_width = if body.width() >= 800.0 { PANEL } else { 0.0 };
        let work = Rect::from_min_max(body.min, pos2(body.right() - panel_width, body.bottom()));
        let panel = Rect::from_min_max(pos2(body.right() - panel_width, body.top()), body.max);

        self.work(ui, &look, work, &mut state);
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

    fn pace(look: &Look) -> f32 {
        if look.reduced_motion { 0.0 } else { slow() }
    }

    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        let viewer = Self::viewer(state);
        for event in events {
            match event {
                Event::Sown { sown, .. } => self.shown.hear(&sown, Self::pace(look)),
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started => {
                    self.result_closed = false;
                    self.end_waits = false;
                    self.shown.catch_up(state.game.board(), None);
                    self.anims.clear();
                    self.snap = true;
                    self.sounds.play(Sound::Start);
                }
                Event::Ended(outcome) => {
                    self.result_closed = false;
                    self.end_waits = true;
                    let names = [Self::name_of(state, Side::First), Self::name_of(state, Side::Second)];
                    self.shown.ended(&outcome, viewer, [&names[0], &names[1]], Self::pace(look));
                }
                Event::Stopped => {
                    self.result_closed = false;
                    self.end_waits = true;
                }
                Event::TookBack(_) => {
                    // The stones glide back to where they lay.
                    self.shown.catch_up(state.game.board(), state.game.moves().last());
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
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let may_take_back = live
            && state.you.is_none()
            && match state.opponent {
                Opponent::Person => !state.game.moves().is_empty(),
                Opponent::Model => state.game.moves().iter().any(|m| m.side == state.person),
            };
        let has_moves = !state.game.moves().is_empty();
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
        let (mut next_opponent, mut next_side, mut next_stones) = (self.next_opponent, self.next_side, self.next_stones);

        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Icon::new("coins").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Mancala").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "mancala", "Mancala", model.as_deref(), Some(you.as_deref()), narrow);
                }
            }))
            .add(Spacer::grow())
            .add(ToolButton::new("undo", "Take back a move").enabled(may_take_back).clicked(&mut undo))
            .add(ToolButton::new("cube", if three_d { "Flat view" } else { "3D view" }).chosen(three_d).enabled(has_3d).clicked(&mut toggle_3d))
            .add(ToolButton::new("download", "Save the game").enabled(has_moves).clicked(&mut save))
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
                let response = ui.add(IconButton::new("moon", "Switch to day").morph("sun", "Switch to night", day).role(ButtonRole::Quiet).size(ControlSize::Small));
                if response.clicked() {
                    day = !day;
                }
            }))
            .add(Spacer::fixed(Space::S8))
            .add(Egui::new(|ui| {
                let response = ui.add(Button::secondary("New game").icon("plus").size(ControlSize::Medium));
                Popover::new().width(300.0).label("New game").show(&response, |ui| {
                    Column::new()
                        .gap(Space::S12)
                        .padding(Space::S16)
                        .align(Align::Stretch)
                        .add(Text::new("Against").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_opponent).icon_label_item(Opponent::Model, "robot", "A model").icon_label_item(Opponent::Person, "users", "A person"))
                        .add(Text::new("You play").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_side).item(SideChoice::First, "First").item(SideChoice::Second, "Second").icon_item(SideChoice::Either, "dice", "Either"))
                        .add(Text::new("Stones in each pit").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_stones).item(3, "3").item(4, "4").item(5, "5").item(6, "6"))
                        .add(Spacer::fixed(Space::S4))
                        .add(Egui::new(|ui| {
                            let width = ui.available_width();
                            if ui.add(Button::new("Start").icon("play").min_width(width)).clicked() {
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
        self.next_stones = next_stones;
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
            let nanos = game_luck::fresh_seed();
            let person = match self.next_side {
                SideChoice::First => Side::First,
                SideChoice::Second => Side::Second,
                SideChoice::Either if nanos.is_multiple_of(2) => Side::First,
                SideChoice::Either => Side::Second,
            };
            state.new_game(self.next_opponent, person, self.next_stones);
        }
        match end.as_deref() {
            Some("stop") => {
                state.stop();
            }
            Some("resign") => overlay::open(ui.ctx(), resign_id()),
            _ => {}
        }
    }

    fn resign_dialog(&mut self, ui: &mut Ui, state: &mut State) {
        let model = state.opponent == Opponent::Model;
        let mine = if model { state.person } else { state.game.turn() };
        let line = if model { format!("{} wins this game.", state.model_name()) } else { format!("{} resigns and the other side wins.", Self::name_of(state, mine)) };
        let answer = Dialog::new(resign_id()).icon("flag").title("Resign this game?").text(&line).danger(true).confirm("Resign").cancel("Keep playing").show(ui.ctx());
        game_ui::on_top(ui.ctx(), resign_id());
        if answer == Some(Answer::Confirm) {
            state.resign(mine);
        }
    }

    // ---- the board ----

    /// Where every stone belongs now, and how high: the ones lifted from a pit float over it.
    fn targets(&self, viewer: Side) -> HashMap<usize, Anim> {
        let v = &self.shown.view;
        let mut out = HashMap::new();
        for (spot, ids) in &v.at {
            for (i, id) in ids.iter().enumerate() {
                let (x, y) = layout::slot(*spot, viewer, i, ids.len(), *id);
                out.insert(*id, Anim { x, y, lift: 0.0 });
            }
        }
        if let Some(from) = v.from {
            for (i, id) in v.hand.iter().enumerate() {
                let (x, y) = layout::slot(from, viewer, i, v.hand.len(), *id);
                out.insert(*id, Anim { x, y: y - 0.12, lift: 1.0 });
            }
        }
        out
    }

    /// Moves every stone toward its place; returns whether any is still moving.
    fn ease(&mut self, targets: &HashMap<usize, Anim>, dt: f32) -> bool {
        self.anims.retain(|id, _| targets.contains_key(id));
        let k = 1.0 - (-dt * 20.0).exp();
        let mut moving = false;
        for (id, t) in targets {
            let a = self.anims.entry(*id).or_insert(*t);
            if self.snap {
                *a = *t;
                continue;
            }
            let (dx, dy) = (t.x - a.x, t.y - a.y);
            let dist = (dx * dx + dy * dy).sqrt();
            a.x += dx * k;
            a.y += dy * k;
            // A stone in flight rises with the distance still to go.
            let goal = t.lift.max((dist * 0.35).min(0.9));
            a.lift += (goal - a.lift) * k;
            if dist > 0.002 || (a.lift - t.lift).abs() > 0.004 {
                moving = true;
            } else {
                *a = *t;
            }
        }
        self.snap = false;
        moving
    }

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(work, 0.0, mix(mix(t.bg, Color32::BLACK, 0.035), mix(t.bg, Color32::BLACK, 0.22), look.night));
        let room = work.shrink2(vec2(28.0, 28.0));
        let unit = (room.width() / WIDTH).min(room.height() / HEIGHT).max(8.0);
        let board = Rect::from_center_size(room.center(), vec2(WIDTH * unit, HEIGHT * unit));
        let viewer = Self::viewer(state);
        let settled = self.shown.is_idle();
        let result = (state.finished() && !self.result_closed && settled).then(|| Rect::from_center_size(board.center(), vec2(320.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui.ctx().animate_value_with_time(Id::unique("agon-mancala-depth"), goal, fade).clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let response = ui.interact(work, Id::unique("agon-mancala-board"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The mancala board"));

        let ease = depth * depth * (3.0 - 2.0 * depth);
        let camera = (depth > 0.004 && self.view3d.is_some()).then(|| {
            let shift = (work.center() - board.center()) / unit;
            let mut camera = Camera {
                yaw: self.spin * ease,
                pitch: TOP + (ANGLED + self.tilt - TOP) * ease,
                target: game_3d::vec3(shift.x * (1.0 - ease), 0.0, shift.y * (1.0 - ease)),
                half_height: 1.0,
                aspect: work.width() / work.height().max(1.0),
            };
            let top_half = work.height() / (2.0 * unit);
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.06);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            camera
        });
        let to_board = |p: Pos2| -> Option<(f32, f32)> {
            match camera {
                Some(cam) => cam.pick((p.x - work.left()) / work.width(), (p.y - work.top()) / work.height(), -0.15).map(set3d::field),
                None => Some(((p.x - board.left()) / unit, (p.y - board.top()) / unit)),
            }
        };
        let to_screen = |x: f32, y: f32, h: f32| -> Pos2 {
            match camera {
                Some(cam) => {
                    let (px, py) = cam.project(set3d::world(x, y, h));
                    pos2(work.left() + px * work.width(), work.top() + py * work.height())
                }
                None => board.min + vec2(x * unit, y * unit),
            }
        };

        let targets = self.targets(viewer);
        let dt = ui.input(|i| i.stable_dt).clamp(0.0, 0.05);
        if self.ease(&targets, dt) {
            ui.ctx().request_repaint();
        }
        // The pit under the pointer that may be sown now.
        let may = settled && state.board_may_move();
        let hover = response.hover_pos().and_then(to_board).and_then(|(x, y)| layout::spot_at(x, y, viewer)).filter(|spot| match spot {
            Spot::Pit(side, i) => may && *side == state.game.turn() && state.game.board().pits[*side as usize][*i as usize] > 0,
            Spot::Store(_) => false,
        });

        if let Some(cam) = camera {
            let placed: Vec<Placed> = self.anims.iter().map(|(id, a)| Placed { at: (a.x, a.y), lift: a.lift * 0.5, colour: *id % art::COLOURS }).collect();
            let scale = ui.ctx().pixels_per_point();
            let (w, h) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(v) = self.view3d.as_mut() {
                let scene = v.set.scene(&placed, viewer, cam);
                let (pic, fresh) = v.renderer.render(w, h, &scene);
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
                self.paint_flat(ui, board, unit, flat);
            }
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.3, 0.5);
                ui.ctx().request_repaint();
            }
        } else {
            self.paint_flat(ui, board, unit, 1.0);
        }
        self.paint_marks(ui, viewer, hover, state, &to_screen, unit);

        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
            && !result.is_some_and(|r| r.contains(p))
        {
            match hover {
                Some(Spot::Pit(_, i)) => {
                    state.board_sow(i);
                }
                _ => {
                    if may
                        && let Some((x, y)) = to_board(p)
                        && let Some(Spot::Pit(_, _)) = layout::spot_at(x, y, viewer)
                    {
                        self.sounds.play(Sound::Illegal);
                    }
                }
            }
        }
        if let Some(r) = result {
            self.result_card(ui, look, r, state);
        }
    }

    /// The board flat: its picture, then every stone with its shadow, the floating ones last.
    fn paint_flat(&self, ui: &Ui, board: Rect, unit: f32, alpha: f32) {
        let Some(art) = &self.art else { return };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = |a: f32| Color32::from_white_alpha((alpha * a * 255.0).round() as u8);
        ui.painter().image(art.board.id(), board, uv, tint(1.0));
        let mut stones: Vec<(&usize, &Anim)> = self.anims.iter().collect();
        stones.sort_by(|a, b| (a.1.lift > 0.05, a.1.y).partial_cmp(&(b.1.lift > 0.05, b.1.y)).unwrap_or(std::cmp::Ordering::Equal));
        for (id, a) in stones {
            let r = STONE * unit * (1.0 + a.lift * 0.22);
            let centre = board.min + vec2(a.x * unit, (a.y - a.lift * 0.12) * unit);
            let shadow = board.min + vec2(a.x * unit + r * 0.25 * (1.0 + a.lift * 3.0), a.y * unit + r * 0.35 * (1.0 + a.lift * 2.0));
            ui.painter().circle_filled(shadow, r, Color32::from_black_alpha((alpha * (80.0 - a.lift * 30.0)) as u8));
            let sprite = &art.stones[*id % art::COLOURS];
            let size = 2.0 * r * 128.0 / 120.0;
            ui.painter().image(sprite.id(), Rect::from_center_size(centre, Vec2::splat(size)), uv, tint(1.0));
        }
    }

    /// The counts by every pit, the ring round the pit that may be sown, and where the last
    /// stone fell.
    fn paint_marks(&self, ui: &Ui, viewer: Side, hover: Option<Spot>, state: &State, to_screen: &dyn Fn(f32, f32, f32) -> Pos2, unit: f32) {
        let ring = |spot: Spot, stroke: Stroke| {
            let (cx, cy) = layout::centre(spot, viewer);
            let (rx, ry) = match spot {
                Spot::Pit(..) => (PIT_RX, PIT_RY),
                Spot::Store(_) => (STORE_HX, STORE_HY),
            };
            let points: Vec<Pos2> = (0..=64)
                .map(|k| {
                    let a = k as f32 / 64.0 * std::f32::consts::TAU;
                    let (x, y) = match spot {
                        Spot::Pit(..) => (cx + rx * 1.03 * a.cos(), cy + ry * 1.03 * a.sin()),
                        Spot::Store(_) => {
                            let (sx, sy) = (a.cos(), a.sin());
                            (cx + rx * 1.03 * sx, cy + (ry - rx) * sy.signum() + rx * 1.03 * sy)
                        }
                    };
                    to_screen(x, y, 0.0)
                })
                .collect();
            ui.painter().add(egui::Shape::line(points, stroke));
        };
        let settled = self.shown.is_idle();
        if settled && !state.finished() && state.board_may_move() {
            for i in state.game.legal() {
                ring(Spot::Pit(state.game.turn(), i), Stroke::new((unit * 0.025).max(1.0), GOLD.gamma_multiply(0.35)));
            }
        }
        if let Some(spot) = hover {
            ring(spot, Stroke::new((unit * 0.05).max(2.0), GOLD));
        }
        if let Some((_, landed)) = self.shown.view.last
            && settled
        {
            ring(landed, Stroke::new((unit * 0.03).max(1.5), Color32::from_rgba_unmultiplied(255, 244, 220, 150)));
        }
        let size = (unit * 0.3).clamp(10.0, 20.0);
        for spot in spots() {
            let (x, y) = layout::count_at(spot, viewer);
            let n = self.shown.count(spot) + if self.shown.view.from == Some(spot) { self.shown.view.hand.len() } else { 0 };
            let galley = ui.painter().layout_no_wrap(n.to_string(), FontId::proportional(size), Color32::from_rgb(252, 238, 214));
            let at = to_screen(x, y, 0.0);
            let r = Rect::from_center_size(at, galley.size() + vec2(size * 0.9, size * 0.35));
            ui.painter().rect_filled(r, r.height() / 2.0, Color32::from_rgba_unmultiplied(36, 20, 8, 190));
            ui.painter().galley(r.center() - galley.size() / 2.0, galley, Color32::WHITE);
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = match state.game.outcome() {
            Some(outcome) => {
                let b = state.game.board();
                let viewer = Self::viewer(state);
                let (mine, theirs) = (b.stores[viewer as usize], b.stores[viewer.other() as usize]);
                match outcome.winner() {
                    Some(w) => {
                        let who = Self::name_of(state, w);
                        let wins = if who == "You" { "You win".to_owned() } else { format!("{who} wins") };
                        match outcome {
                            Outcome::Resigned(_) => (wins, "By resignation".to_owned(), "flag"),
                            _ => (wins, format!("Stores {mine} to {theirs}"), "trophy"),
                        }
                    }
                    None => ("A draw".to_owned(), format!("Stores {mine} to {theirs}"), "contrast"),
                }
            }
            None => ("Stopped".to_owned(), "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-mancala-result"), Sense::click());
        floating(ui, look, card, 24.0, Role::Surface, 1.0);
        let (mut again, mut close) = (false, false);
        let mut child = ui.new_child(UiBuilder::new().max_rect(card));
        Column::new()
            .gap(Space::S8)
            .padding(Space::S16)
            .align(Align::Center)
            .add(Egui::new(|ui| {
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter().add(egui::Shape::convex_polygon(benthic::shape::icon_tile(tile), mix(t.surface, t.accent, 0.22), Stroke::NONE));
                Icon::new(icon).size(22.0).paint(ui, Rect::from_center_size(tile.center(), Vec2::splat(22.0)), mix(t.accent, t.text, 0.35));
            }))
            .add(Text::new(&title).style(TextStyle::Heading))
            .add(Text::new(&line).colour(t.muted))
            .add(Spacer::fixed(Space::S4))
            .add(
                Row::new()
                    .gap(Space::S8)
                    .add(Egui::new(|ui| {
                        if ui.add(Button::quiet("Look at the board").size(ControlSize::Medium)).clicked() {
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
            let (opponent, person, stones) = (state.opponent, state.person, state.game.stones);
            state.new_game(opponent, person, stones);
        }
    }

    // ---- the panel ----

    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink(16.0);
        let below = Self::viewer(state);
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
            ui.painter().line_segment([pos2(x, card.top() + 20.0), pos2(x, card.top() + 62.0)], Stroke::new(3.0, t.accent));
        }
        let name = Self::name_of(state, side);
        let name = if name.chars().count() > 22 { name.chars().take(21).chain(['…']).collect() } else { name };
        let present = state.model_present();
        let won = state.game.outcome().is_some_and(|o| o.winner() == Some(side));
        let status: &str = if !live {
            ""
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
        let store = format!("Store {}", self.shown.count(Spot::Store(side)));
        let time = clock(state.time_used(side));
        let reveal_now = self.reveal;
        let reveal = Cell::new(reveal_now);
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
                        let avatar = if model { Avatar::blob_of(&name).here(present) } else { Avatar::blob_of(if name == "You" { "the person" } else { &name }) };
                        ui.add(avatar.name(&name).size(40.0).on(fill));
                    }))
                    .add(
                        Column::new().gap(Space::S4).add(Text::new(&name).style(TextStyle::Label)).add(Egui::new(|ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if won {
                                    ui.add(Badge::new("Winner").tone(Tone::Good).icon("trophy").height(18.0));
                                } else {
                                    if status == "Thinking" {
                                        ui.add(Loader::new().size(14.0).label("Thinking"));
                                    }
                                    ui.add(Text::new(status).style(TextStyle::Caption).colour(t.muted));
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
                    .add(Badge::new(&store).icon("coins").height(24.0))
                    .add(Spacer::grow())
                    .add(Badge::new(&time).tone(if to_move { Tone::Accent } else { Tone::Plain }).icon("clock").height(24.0)),
            );
        if model && reveal_now {
            let reason = state.last_reason().map(str::to_owned);
            column = column.add(Egui::new(move |ui| {
                let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
                surface(ui, look, area, 12.0, Role::Well, 0.0);
                let words = reason.clone().unwrap_or_else(|| "No reason given yet.".to_owned());
                let galley = ui.painter().layout(words.clone(), TextStyle::Caption.font_id(), if reason.is_some() { t.text } else { t.muted }, area.width() - 20.0);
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
        let moves = state.game.moves();
        let body = area.shrink2(vec2(0.0, 8.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        if moves.is_empty() {
            let mut centre = child.new_child(UiBuilder::new().max_rect(Rect::from_center_size(body.center(), vec2(body.width() - 32.0, 20.0))));
            centre.vertical_centered(|ui| {
                ui.add(Text::new("No moves yet").style(TextStyle::Caption).colour(t.muted));
            });
            return;
        }
        let row_height = 30.0;
        egui::ScrollArea::vertical().id_salt("agon-mancala-moves").auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(body.width(), moves.len() as f32 * row_height), Sense::hover());
            for (i, m) in moves.iter().enumerate() {
                let top = rect.top() + i as f32 * row_height;
                let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                if !ui.is_rect_visible(line) {
                    continue;
                }
                if i + 1 == moves.len() {
                    ui.painter().rect_filled(line.shrink2(vec2(10.0, 2.0)), 8.0, mix(t.surface, t.accent, 0.22));
                }
                let mid = line.center().y;
                let text_at = |x: f32, w: f32, size: f32| Rect::from_min_size(pos2(x, mid - size * 0.7), vec2(w, size * 1.4));
                put(ui, text_at(line.left() + 18.0, 26.0, 11.5), Text::new(&format!("{}", i + 1)).style(TextStyle::Caption).colour(t.muted));
                let who = Self::name_of(state, m.side);
                let who: String = if who.chars().count() > 10 { who.chars().take(9).chain(['…']).collect() } else { who };
                put(ui, text_at(line.left() + 50.0, 90.0, 13.0), Text::new(&who).style(TextStyle::Caption).colour(t.muted));
                let mut words = format!("pit {}", m.pit + 1);
                if let Some((_, _, n)) = m.capture {
                    words.push_str(&format!(", took {}", n + 1));
                }
                if m.again {
                    words.push_str(", again");
                }
                put(ui, text_at(line.left() + 140.0, line.width() - 150.0, 13.0), Text::new(&words).style(TextStyle::Label));
            }
        });
    }
}

fn resign_id() -> Id {
    Id::unique("agon-mancala-resign")
}
