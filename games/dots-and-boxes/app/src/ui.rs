//! The Dots and Boxes screen (look B, the wooden pegboard): the bar across the top, the board
//! flat or in 3D, and beside it the two players with the lines between them. The person points
//! at a line and clicks; the line nearest the pointer shows as a faint stick first.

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
use dots_core::{Line, Outcome, Side};
use egui::{Color32, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_3d::camera::TOP;
use game_3d::{Camera, Renderer};
use game_motion::{carry, settle, slow};
use game_sound::{Sound, Sounds};

use crate::art;
use crate::layout::{self, Board};
use crate::motion::{Cue, Shown};
use crate::picture::GOLD;
use crate::session::{Event, Opponent, Session, State};
use crate::set3d::{self, DotsSet, PlacedStick, PlacedTile, TALLEST};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
const ANGLED: f32 = 0.85;

/// Who draws first in the next game against a model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FirstChoice {
    You,
    Model,
    Either,
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: DotsSet,
    texture: Option<egui::TextureId>,
}

/// The pieces as textures, for one size of board on the screen.
struct Sprites {
    key: (u8, u32),
    slab: egui::TextureHandle,
    peg: egui::TextureHandle,
    /// By colour (red, blue), then way (down, across).
    sticks: [[egui::TextureHandle; 2]; 2],
    tiles: [egui::TextureHandle; 2],
}

pub struct DotsUi {
    pub session: Session,
    pub sounds: Sounds,
    mode: Mode,
    shown: Shown,
    caught_up: bool,
    end_waits: bool,
    sprites: Option<Sprites>,
    view3d: Option<View3d>,
    three_d: bool,
    spin: f32,
    tilt: f32,
    next_opponent: Opponent,
    next_first: FirstChoice,
    next_size: u8,
    reveal: bool,
    result_closed: bool,
    saved: HashMap<u64, PathBuf>,
    /// The line named beside the pointer last frame, drawn or not.
    label: Option<Line>,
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

fn gold() -> Color32 {
    Color32::from_rgb(GOLD[0], GOLD[1], GOLD[2])
}

impl DotsUi {
    pub fn new(session: Session, sounds: Sounds) -> DotsUi {
        DotsUi {
            session,
            sounds,
            mode: Mode::System,
            shown: Shown::default(),
            caught_up: false,
            end_waits: false,
            sprites: None,
            view3d: None,
            three_d: false,
            spin: -0.35,
            tilt: 0.0,
            next_opponent: Opponent::Model,
            next_first: FirstChoice::You,
            next_size: 5,
            reveal: true,
            result_closed: false,
            saved: HashMap::new(),
            label: None,
            has_home: false,
            go_home: false,
        }
    }

    /// The line named beside the pointer (a test hook as well).
    pub fn label(&self) -> Option<Line> {
        self.label
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_gpu(&mut self, gpu: egui_wgpu::RenderState) {
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue);
        let set = DotsSet::new(&mut renderer);
        self.view3d = Some(View3d { gpu, renderer, set, texture: None });
    }

    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    /// The side at the bottom of the panel: the person's against a model, blue otherwise.
    fn viewer(state: &State) -> Side {
        match state.opponent {
            Opponent::Model => state.person,
            Opponent::Person => state.blue(),
        }
    }

    fn name_of(state: &State, side: Side) -> String {
        match state.opponent {
            Opponent::Model if state.model_side() == Some(side) => state.model_name(),
            Opponent::Model => "You".to_owned(),
            Opponent::Person => if side == state.blue() { "Blue".to_owned() } else { "Red".to_owned() },
        }
    }

    fn ensure_sprites(&mut self, ui: &Ui, n: u8, step: f32) {
        let px = (step * ui.ctx().pixels_per_point()).round().max(8.0) as u32;
        if self.sprites.as_ref().is_some_and(|s| s.key == (n, px)) {
            return;
        }
        let step_px = px as f32;
        let stick = |blue: bool, across: bool| texture(ui, &format!("agon-dots-stick-{blue}-{across}"), &art::stick(blue, across, step_px));
        self.sprites = Some(Sprites {
            key: (n, px),
            slab: texture(ui, "agon-dots-slab", &art::slab(n, step_px)),
            peg: texture(ui, "agon-dots-peg", &art::peg(step_px)),
            sticks: [[stick(false, false), stick(false, true)], [stick(true, false), stick(true, true)]],
            tiles: [texture(ui, "agon-dots-tile-red", &art::tile(false, step_px)), texture(ui, "agon-dots-tile-blue", &art::tile(true, step_px))],
        });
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
            self.shown.catch_up(state.game.moves().len());
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        for cue in self.shown.advance(now) {
            match cue {
                Cue::Stick => self.sounds.play(Sound::Stick),
                Cue::Tile => self.sounds.play(Sound::Tile),
                Cue::End => {}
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

        // Without the panel, a strip over the board keeps the score and whose turn it is.
        let compact = panel_width == 0.0;
        let board_area = if compact { Rect::from_min_max(pos2(work.left(), work.top() + 44.0), work.max) } else { work };
        self.work(ui, &look, board_area, &mut state);
        if state.you.is_some() {
            game_ui::playing_for_you(ui, board_area, &state.you_name());
        }
        if panel_width > 0.0 {
            self.panel(ui, &look, panel, &mut state);
        } else {
            let strip = Rect::from_min_max(work.min, pos2(work.right(), work.top() + 44.0));
            self.strip(ui, &look, strip, &state, now);
        }
        self.toolbar(ui, bar, &mut state);
        self.resign_dialog(ui, &mut state);
        if !state.finished() {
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
        for event in events {
            match &event {
                Event::Drawn { .. } => self.shown.hear(&event, state, Self::pace(look)),
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started => {
                    self.result_closed = false;
                    self.end_waits = false;
                    self.shown.catch_up(0);
                    self.sounds.play(Sound::Start);
                }
                Event::Ended(_) => {
                    self.result_closed = false;
                    self.end_waits = true;
                    self.shown.hear(&event, state, Self::pace(look));
                }
                Event::Stopped => {
                    self.result_closed = false;
                    self.end_waits = true;
                }
                Event::TookBack(_) => self.shown.catch_up(state.game.moves().len()),
                Event::Saved(path) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let id = Toasts::push(ui.ctx(), Toast::good("Game saved").text(name).action("Show"));
                    self.saved.insert(id, path.clone());
                }
            }
        }
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, state: &mut State) {
        let narrow = bar.width() < game_ui::NARROW;
        let seat: Option<Option<String>> = if state.model_side().is_some() { Some(state.client.is_some().then(|| state.model_name())) } else { None };
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let may_take_back = live
            && state.you.is_none()
            && match state.opponent {
                Opponent::Person => !state.game.moves().is_empty(),
                Opponent::Model => state.game.moves().iter().any(|d| d.side == state.person),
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
        let (mut next_opponent, mut next_first, mut next_size) = (self.next_opponent, self.next_first, self.next_size);

        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Icon::new("grid").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Dots and Boxes").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "dots_and_boxes", "Dots and Boxes", model.as_deref(), Some(you.as_deref()), narrow);
                }
            }))
            .add(Spacer::grow())
            .add(ToolButton::new("undo", "Take back a turn").enabled(may_take_back).clicked(&mut undo))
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
                // A narrow window keeps the plus alone, so both seats fit.
                let response = if narrow {
                    ui.add(IconButton::new("plus", "New game").role(ButtonRole::Secondary).size(ControlSize::Medium))
                } else {
                    ui.add(Button::secondary("New game").icon("plus").size(ControlSize::Medium))
                };
                let against_model = next_opponent == Opponent::Model;
                Popover::new().width(320.0).label("New game").show(&response, |ui| {
                    let mut column = Column::new()
                        .gap(Space::S12)
                        .padding(Space::S16)
                        .align(Align::Stretch)
                        .add(Text::new("Against").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_opponent).icon_label_item(Opponent::Model, "robot", "A model").icon_label_item(Opponent::Person, "users", "A person"));
                    if against_model {
                        column = column
                            .add(Text::new("Who draws first").style(TextStyle::Caption))
                            .add(Segmented::new(&mut next_first).item(FirstChoice::You, "You").item(FirstChoice::Model, "The model").icon_item(FirstChoice::Either, "dice", "Either"));
                    }
                    column
                        .add(Text::new("Boxes a side").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_size).item(3, "3").item(4, "4").item(5, "5").item(6, "6").item(7, "7"))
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
        self.next_first = next_first;
        self.next_size = next_size;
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
            let person = match (self.next_opponent, self.next_first) {
                (Opponent::Person, _) | (_, FirstChoice::You) => Side::First,
                (_, FirstChoice::Model) => Side::Second,
                (_, FirstChoice::Either) => {
                    if game_luck::coin() {
                        Side::First
                    } else {
                        Side::Second
                    }
                }
            };
            state.new_game(self.next_opponent, person, self.next_size);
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
        let mine = if model { state.person } else { state.game.turn().unwrap_or(Side::First) };
        let line = if model { format!("{} wins this game.", state.model_name()) } else { format!("{} resigns and the other side wins.", Self::name_of(state, mine)) };
        let answer = Dialog::new(resign_id()).icon("flag").title("Resign this game?").text(&line).danger(true).confirm("Resign").cancel("Keep playing").show(ui.ctx());
        game_ui::on_top(ui.ctx(), resign_id());
        if answer == Some(Answer::Confirm) {
            state.resign(mine);
        }
    }

    // ---- the board ----

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(work, 0.0, mix(mix(t.bg, Color32::BLACK, 0.035), mix(t.bg, Color32::BLACK, 0.22), look.night));
        let n = state.game.n();
        let board = layout::board(work, n);
        self.ensure_sprites(ui, n, board.step);
        let now = ui.input(|i| i.time);
        let settled = self.shown.is_idle();
        let result = (state.finished() && !self.result_closed && settled).then(|| Rect::from_center_size(board.rect.center(), vec2(320.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui.ctx().animate_value_with_time(Id::unique("agon-dots-depth"), goal, fade).clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let response = ui.interact(work, Id::unique("agon-dots-board"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The pegboard: point at a line and click to draw it"));

        let ease = depth * depth * (3.0 - 2.0 * depth);
        let reach = set3d::reach(n);
        let camera = (depth > 0.004 && self.view3d.is_some()).then(|| {
            let shift = (work.center() - board.rect.center()) / board.step;
            let mut camera = Camera {
                yaw: self.spin * ease,
                pitch: TOP + (ANGLED + self.tilt - TOP) * ease,
                target: game_3d::vec3(shift.x * (1.0 - ease), 0.0, shift.y * (1.0 - ease)),
                half_height: 1.0,
                aspect: work.width() / work.height().max(1.0),
            };
            let top_half = work.height() / (2.0 * board.step);
            camera.fit_box(reach, TALLEST, reach, 1.06);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            camera
        });
        let to_units = |p: Pos2| -> Option<(f32, f32)> {
            match camera {
                Some(cam) => cam.pick((p.x - work.left()) / work.width(), (p.y - work.top()) / work.height(), 0.0).map(|w| set3d::field(n, w)),
                None => Some(board.units(p)),
            }
        };
        let to_screen = |u: f32, v: f32| -> Pos2 {
            match camera {
                Some(cam) => {
                    let (px, py) = cam.project(set3d::world(n, u, v, 0.05));
                    pos2(work.left() + px * work.width(), work.top() + py * work.height())
                }
                None => board.origin + vec2(u * board.step, v * board.step),
            }
        };

        // The line the pointer would draw: only the nearest one, and only if it is not drawn.
        let may = settled && state.board_may_draw();
        let pointer = response.hover_pos();
        let hover = pointer
            .filter(|_| may)
            .filter(|p| !result.is_some_and(|r| r.contains(*p)))
            .and_then(to_units)
            .and_then(|(u, v)| layout::line_near(u, v, n))
            .filter(|l| !state.game.is_drawn(*l));
        let hover_blue = state.game.turn() == Some(state.blue());
        // The name beside the pointer: the line nearest it, drawn or not, on any turn.
        let named = pointer.and_then(to_units).and_then(|(u, v)| layout::line_near(u, v, n));
        self.label = named;

        if let Some(cam) = camera {
            let blue = state.blue();
            let mut sticks = Vec::new();
            let mut tiles = Vec::new();
            for (i, d) in state.game.moves().iter().enumerate() {
                if let Some(t) = self.shown.stick(i, now) {
                    sticks.push(PlacedStick { line: d.line, blue: d.side == blue, lift: (1.0 - carry(t)) * 0.35 });
                }
                if let Some(t) = self.shown.tiles(i, now) {
                    for b in &d.boxes {
                        tiles.push(PlacedTile { at: *b, blue: d.side == blue, drop: (1.0 - settle(t)) * 0.3 });
                    }
                }
            }
            let scale = ui.ctx().pixels_per_point();
            let (w, h) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(v) = self.view3d.as_mut() {
                let scene = v.set.scene(n, &sticks, &tiles, cam);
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
                self.paint_flat(ui, &board, state, now, flat, None);
            }
            // The line to draw, as a faint stroke over the set.
            if let Some(line) = hover {
                let (a, b) = (line.from, line.to());
                let stroke = Stroke::new(board.step * 0.1, if hover_blue { Color32::from_rgba_unmultiplied(61, 123, 224, 110) } else { Color32::from_rgba_unmultiplied(224, 80, 61, 110) });
                ui.painter().line_segment([to_screen(f32::from(a.col), f32::from(a.row)), to_screen(f32::from(b.col), f32::from(b.row))], stroke);
            }
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.3, 0.5);
                ui.ctx().request_repaint();
            }
        } else {
            self.paint_flat(ui, &board, state, now, 1.0, hover.map(|l| (l, hover_blue)));
        }
        // The name of the line under the pointer, beside it.
        if let (Some(line), Some(p)) = (named, pointer) {
            let galley = ui.painter().layout_no_wrap(line.to_string(), FontId::proportional(12.0), Color32::WHITE);
            let r = Rect::from_min_size(p + vec2(14.0, 12.0), galley.size() + vec2(12.0, 6.0));
            ui.painter().rect_filled(r, r.height() / 2.0, Color32::from_rgba_unmultiplied(20, 22, 26, 210));
            ui.painter().galley(r.min + vec2(6.0, 3.0), galley, Color32::WHITE);
        }

        if response.clicked()
            && let Some(line) = hover
        {
            state.board_draw(line);
        }
        if let Some(r) = result {
            self.result_card(ui, look, r, state);
        }
    }

    /// The board flat: the slab, the tiles, the sticks, the last line's gold, the line to draw.
    fn paint_flat(&self, ui: &Ui, board: &Board, state: &State, now: f64, alpha: f32, hover: Option<(Line, bool)>) {
        let Some(sprites) = &self.sprites else { return };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = |a: f32| Color32::from_white_alpha((alpha * a * 255.0).round() as u8);
        let painter = ui.painter();
        painter.image(sprites.slab.id(), Rect::from_min_size(board.rect.min, sprites.slab.resolution_vec2() / ui.ctx().pixels_per_point()), uv, tint(1.0));
        let blue = state.blue();
        let moves = state.game.moves();
        let pad = art::STICK_PAD * board.step;
        // The winner's tiles brighten in the order they were claimed.
        let winner = match state.game.outcome() {
            Some(Outcome::Won(w)) => Some(w),
            _ => None,
        };
        let shine = self.shown.shine(now);
        let won: Vec<dots_core::BoxAt> = winner.map(|w| moves.iter().filter(|d| d.side == w).flat_map(|d| d.boxes.clone()).collect()).unwrap_or_default();
        for (i, d) in moves.iter().enumerate() {
            let Some(t) = self.shown.tiles(i, now) else { continue };
            for b in &d.boxes {
                let cell = board.cell(b.col, b.row);
                let grow = 1.0 + 0.14 * (1.0 - settle(t));
                let r = Rect::from_center_size(cell.center(), cell.size() * grow);
                painter.image(sprites.tiles[usize::from(d.side == blue)].id(), r, uv, tint(t.min(1.0)));
                if let (Some(s), Some(k)) = (shine, won.iter().position(|w| w == b)) {
                    let peak = s * (won.len() as f32 + 1.0) - (k as f32 + 1.0);
                    let a = (1.0 - peak.abs()).clamp(0.0, 1.0) * 0.45 * alpha;
                    painter.rect_filled(cell.shrink(board.step * 0.12), board.step * 0.08, Color32::from_white_alpha((a * 255.0) as u8));
                }
            }
        }
        for (i, d) in moves.iter().enumerate() {
            let Some(t) = self.shown.stick(i, now) else { continue };
            let r = board.stick(d.line).expand(pad).translate(vec2(0.0, -(1.0 - carry(t)) * board.step * 0.22));
            let sprite = &sprites.sticks[usize::from(d.side == blue)][usize::from(!d.line.down)];
            painter.image(sprite.id(), Rect::from_min_size(r.min, sprite.resolution_vec2() / ui.ctx().pixels_per_point()), uv, tint((t * 4.0).min(1.0)));
        }
        // The pegs over the sticks' ends, as the mockup.
        let peg = sprites.peg.resolution_vec2() / ui.ctx().pixels_per_point();
        for row in 0..=board.n {
            for col in 0..=board.n {
                let at = board.dot(dots_core::Dot { col, row });
                painter.image(sprites.peg.id(), Rect::from_center_size(at, peg), uv, tint(1.0));
            }
        }
        if self.shown.is_idle()
            && let Some(last) = moves.last()
        {
            let r = board.stick(last.line);
            let thick = r.width().min(r.height());
            painter.rect_stroke(r.expand(thick * 0.35), thick, Stroke::new((thick * 0.2).max(1.5), gold().gamma_multiply(alpha)), StrokeKind::Outside);
        }
        // The line to draw: a plain stick of the drawer's colour at 35 %, as the mockup.
        if let Some((line, blue)) = hover {
            let r = board.stick(line);
            let c = if blue { Color32::from_rgb(0x3d, 0x7b, 0xe0) } else { Color32::from_rgb(0xe0, 0x50, 0x3d) };
            painter.rect_filled(r, r.width().min(r.height()) / 2.0, c.gamma_multiply(0.35 * alpha));
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let viewer = Self::viewer(state);
        let (mine, theirs) = (state.game.score(viewer), state.game.score(viewer.other()));
        let (title, line, icon) = match state.game.outcome() {
            Some(Outcome::Won(w)) => {
                let who = Self::name_of(state, w);
                let wins = if who == "You" { "You win".to_owned() } else { format!("{who} wins") };
                (wins, format!("Boxes {mine} to {theirs}"), "trophy")
            }
            Some(Outcome::Draw) => ("A draw".to_owned(), format!("Boxes {mine} to {theirs}"), "contrast"),
            Some(Outcome::Resigned(side)) => {
                let who = Self::name_of(state, side.other());
                (if who == "You" { "You win".to_owned() } else { format!("{who} wins") }, "By resignation".to_owned(), "flag")
            }
            None => ("Stopped".to_owned(), "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-dots-result"), Sense::click());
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
            let (opponent, person, n) = (state.opponent, state.person, state.game.n());
            state.new_game(opponent, person, n);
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
        let lines = Rect::from_min_max(pos2(inner.left(), top.bottom() + 12.0), pos2(inner.right(), bottom.top() - 12.0));
        self.player_card(ui, look, top, state, above);
        if lines.height() >= 80.0 {
            self.line_list(ui, look, lines, state);
        }
        self.player_card(ui, look, bottom, state, below);
    }

    fn player_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State, side: Side) {
        let t = look.tokens;
        let model = state.model_side() == Some(side);
        let live = !state.finished();
        let to_move = live && state.game.turn() == Some(side);
        let fill = surface(ui, look, card, 18.0, Role::Surface, if to_move { 0.6 } else { 0.25 }).fill;
        let blue = side == state.blue();
        let colour = if blue { Color32::from_rgb(0x3d, 0x7b, 0xe0) } else { Color32::from_rgb(0xe0, 0x50, 0x3d) };
        if to_move {
            let x = card.left() + 3.0;
            ui.painter().line_segment([pos2(x, card.top() + 20.0), pos2(x, card.top() + 62.0)], Stroke::new(3.0, colour));
        }
        let name = Self::name_of(state, side);
        let name = if name.chars().count() > 18 { name.chars().take(17).chain(['…']).collect() } else { name };
        let present = state.model_present();
        let won = match state.game.outcome() {
            Some(Outcome::Won(w)) => w == side,
            Some(Outcome::Resigned(r)) => r != side,
            _ => false,
        };
        let again = to_move && state.game.moves().last().is_some_and(|d| d.side == side && d.again);
        let status: &str = if !live {
            ""
        } else if model && state.client.is_none() {
            "Not connected"
        } else if model && !present {
            "Away"
        } else if model && to_move {
            "Thinking"
        } else if again {
            "Closed a box: again"
        } else if to_move && state.opponent == Opponent::Model {
            "Your line"
        } else if to_move {
            "To draw"
        } else {
            "Waiting"
        };
        let score = self.shown.boxes(state, side, ui.input(|i| i.time)).to_string();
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
                        Column::new()
                            .gap(Space::S4)
                            .add(
                                Row::new().gap(Space::S8).align(Align::Center).add(Text::new(&name).style(TextStyle::Label)).add(Egui::new(|ui| {
                                    let (r, response) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 6.0, colour);
                                    let label = if blue { "plays blue" } else { "plays red" };
                                    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, label));
                                })),
                            )
                            .add(Egui::new(|ui| {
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
                    }))
                    .add(Column::new().align(Align::Center).add(Text::new(&score).style(TextStyle::Title)).add(Text::new("boxes").style(TextStyle::Caption).colour(t.muted))),
            )
            .add(
                Row::new()
                    .gap(Space::S8)
                    .align(Align::Center)
                    .add(Badge::new(if blue { "Blue" } else { "Red" }).icon("grid").height(24.0))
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

    /// The narrow window's strip: each side's colour, name and boxes, the one to draw marked.
    fn strip(&self, ui: &mut Ui, look: &Look, area: Rect, state: &State, now: f64) {
        let t = look.tokens;
        let viewer = Self::viewer(state);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area.shrink2(vec2(16.0, 6.0))));
        let mut row = Row::new().gap(Space::S12).align(Align::Center);
        for side in [viewer, viewer.other()] {
            let blue = side == state.blue();
            let colour = if blue { Color32::from_rgb(0x3d, 0x7b, 0xe0) } else { Color32::from_rgb(0xe0, 0x50, 0x3d) };
            let to_move = !state.finished() && state.game.turn() == Some(side);
            let name = Self::name_of(state, side);
            let count = self.shown.boxes(state, side, now);
            let boxes = format!("{count} {}", if count == 1 { "box" } else { "boxes" });
            row = row.add(Egui::new(move |ui| {
                let fill = if to_move { mix(t.surface, colour, 0.16) } else { t.surface };
                egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, if to_move { colour } else { t.line })).corner_radius(14.0).inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 5.0, colour);
                        ui.add(Text::new(&name).style(TextStyle::Label));
                        ui.add(Text::new(&boxes).style(TextStyle::Caption).colour(t.text));
                    });
                });
            }));
        }
        row.show(&mut child);
    }

    /// The lines so far, a row each; a turn's lines grouped under its number and player.
    fn line_list(&mut self, ui: &mut Ui, look: &Look, area: Rect, state: &State) {
        let t = look.tokens;
        surface(ui, look, area, 18.0, Role::Surface, 0.25);
        let moves = state.game.moves();
        let body = area.shrink2(vec2(0.0, 8.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        if moves.is_empty() {
            let mut centre = child.new_child(UiBuilder::new().max_rect(Rect::from_center_size(body.center(), vec2(body.width() - 32.0, 20.0))));
            centre.vertical_centered(|ui| {
                ui.add(Text::new("No lines yet").style(TextStyle::Caption).colour(t.muted));
            });
            return;
        }
        // No fade at the edges: egui fades to a grey that dims the rows under it.
        child.spacing_mut().scroll.fade.strength = 0.0;
        let row_height = 28.0;
        let mut turn = 0;
        let rows: Vec<(Option<usize>, usize)> = moves
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let starts = i == 0 || moves[i - 1].side != d.side;
                if starts {
                    turn += 1;
                }
                (starts.then_some(turn), i)
            })
            .collect();
        egui::ScrollArea::vertical().id_salt("agon-dots-lines").auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(body.width(), rows.len() as f32 * row_height), Sense::hover());
            for (k, (turn, i)) in rows.iter().enumerate() {
                let d = &moves[*i];
                let top = rect.top() + k as f32 * row_height;
                let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                if !ui.is_rect_visible(line) {
                    continue;
                }
                let latest = *i + 1 == moves.len();
                if latest {
                    ui.painter().rect_filled(line.shrink2(vec2(10.0, 2.0)), 8.0, mix(t.surface, t.accent, 0.22));
                }
                // On the highlighted row the quiet words would be too faint.
                let quiet = if latest { t.text } else { t.muted };
                let mid = line.center().y;
                let text_at = |x: f32, w: f32, size: f32| Rect::from_min_size(pos2(x, mid - size * 0.7), vec2(w, size * 1.4));
                if let Some(n) = turn {
                    put(ui, text_at(line.left() + 18.0, 26.0, 11.5), Text::new(&n.to_string()).style(TextStyle::Caption).colour(quiet));
                    let who = Self::name_of(state, d.side);
                    let who: String = if who.chars().count() > 10 { who.chars().take(9).chain(['…']).collect() } else { who };
                    put(ui, text_at(line.left() + 50.0, 90.0, 13.0), Text::new(&who).style(TextStyle::Caption).colour(quiet));
                }
                let mut words = d.line.to_string();
                if !d.boxes.is_empty() {
                    let names: Vec<String> = d.boxes.iter().map(ToString::to_string).collect();
                    words.push_str(&format!(" · {}", names.join(", ")));
                }
                put(ui, text_at(line.left() + 140.0, line.width() - 150.0, 13.0), Text::new(&words).style(TextStyle::Label));
            }
        });
    }
}

fn resign_id() -> Id {
    Id::unique("agon-dots-resign")
}
