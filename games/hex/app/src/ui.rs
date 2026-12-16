//! The Hex screen (look B, ceramic tiles): the bar across the top, the rhombus flat or in 3D,
//! and beside it the two players with the moves between them. The person clicks an empty tile;
//! the tile under the pointer shows a faint glaze first. When the person may swap, a Swap
//! button shows in the panel.

use std::cell::Cell as Shared;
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
use game_motion::{hop, settle, slow};
use game_sound::{Sound, Sounds};
use hex_core::{Cell, Colour, Move, Outcome};

use crate::art;
use crate::layout::{self, Board};
use crate::motion::{Cue, Shown};
use crate::picture::{TileKind, ring};
use crate::session::{Event, Opponent, PERSON, Session, State};
use crate::set3d::{self, HexSet, PlacedTile, TALLEST};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
const ANGLED: f32 = 0.85;
const KINDS: [TileKind; 5] = [TileKind::Plain, TileKind::Red, TileKind::Blue, TileKind::EdgeRed, TileKind::EdgeBlue];

/// Who moves first in the next game against a model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FirstChoice {
    You,
    Model,
    Either,
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: HexSet,
    texture: Option<egui::TextureId>,
}

/// The tiles as textures, for one size of tile on the screen.
struct Sprites {
    px: u32,
    tiles: HashMap<TileKind, egui::TextureHandle>,
}

/// Whether the person may answer the first tile with the Swap button now.
pub fn swap_offered(state: &State) -> bool {
    !state.finished() && state.you.is_none() && state.game.may_swap() && (state.opponent == Opponent::Person || state.game.turn() == Some(PERSON))
}

fn kind_of(colour: Colour) -> TileKind {
    match colour {
        Colour::Red => TileKind::Red,
        Colour::Blue => TileKind::Blue,
    }
}

pub struct HexUi {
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
    next_swap: bool,
    reveal: bool,
    result_closed: bool,
    saved: HashMap<u64, PathBuf>,
    /// The tile named beside the pointer last frame, taken or not.
    label: Option<Cell>,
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

/// A pointy-top hexagon's corners round `c`, `k` of `s`.
fn hexagon(c: Pos2, s: f32, k: f32) -> Vec<Pos2> {
    (0..6).map(|i| {
        let a = (60.0 * i as f32 - 90.0).to_radians();
        c + vec2(s * k * a.cos(), s * k * a.sin())
    })
    .collect()
}

impl HexUi {
    pub fn new(session: Session, sounds: Sounds) -> HexUi {
        HexUi {
            session,
            sounds,
            mode: Mode::System,
            shown: Shown::default(),
            caught_up: false,
            end_waits: false,
            sprites: None,
            view3d: None,
            three_d: false,
            spin: -0.3,
            tilt: 0.0,
            next_opponent: Opponent::Model,
            next_first: FirstChoice::You,
            next_size: 11,
            next_swap: true,
            reveal: true,
            result_closed: false,
            saved: HashMap::new(),
            label: None,
            has_home: false,
            go_home: false,
        }
    }

    /// The tile named beside the pointer (a test hook as well).
    pub fn label(&self) -> Option<Cell> {
        self.label
    }

    /// What a tile shows now, bottom layer first (a test hook as well).
    pub fn layers_at(&self, cell: Cell, now: f64) -> Vec<(TileKind, f32)> {
        let state = self.session.lock();
        self.layers(&state, now).into_iter().filter(|(c, _, _)| *c == cell).map(|(_, k, t)| (k, t)).collect()
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_gpu(&mut self, gpu: egui_wgpu::RenderState) {
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue);
        let set = HexSet::new(&mut renderer);
        self.view3d = Some(View3d { gpu, renderer, set, texture: None });
    }

    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    fn name_of(state: &State, colour: Colour) -> String {
        match state.opponent {
            Opponent::Model if colour != PERSON => state.model_name(),
            Opponent::Model => "You".to_owned(),
            Opponent::Person => if colour == Colour::Red { "Red".to_owned() } else { "Blue".to_owned() },
        }
    }

    fn ensure_sprites(&mut self, ui: &Ui, s: f32) {
        let px = (s * ui.ctx().pixels_per_point()).round().max(4.0) as u32;
        if self.sprites.as_ref().is_some_and(|sp| sp.px == px) {
            return;
        }
        let tiles = KINDS.iter().map(|k| (*k, texture(ui, &format!("agon-hex-{k:?}"), &art::tile(*k, px as f32)))).collect();
        self.sprites = Some(Sprites { px, tiles });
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
                Cue::Glaze { model } => self.sounds.play(if model { Sound::GlazeLow } else { Sound::Glaze }),
                Cue::Chain => self.sounds.play(Sound::Chain),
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
        // Without the panel the Swap button floats over the board's corner, so the rule stays in reach.
        if panel_width == 0.0 && swap_offered(&state) && self.shown.is_idle() {
            let r = Rect::from_min_size(pos2(work.right() - 260.0, work.top() + 12.0), vec2(244.0, 40.0));
            if put(ui, r, Button::new("Swap: take their first tile").icon("refresh").size(ControlSize::Medium).min_width(r.width())).clicked() {
                state.board_play(Move::Swap);
            }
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
                Event::Played { .. } => self.shown.hear(&event, state, Self::pace(look)),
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
        let seat: Option<Option<String>> = if state.model_colour().is_some() { Some(state.client.is_some().then(|| state.model_name())) } else { None };
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let may_take_back = live
            && state.you.is_none()
            && match state.opponent {
                Opponent::Person => !state.game.moves().is_empty(),
                Opponent::Model => state.game.moves().iter().any(|(c, _)| *c == PERSON),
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
        let (mut next_opponent, mut next_first, mut next_size, mut next_swap) = (self.next_opponent, self.next_first, self.next_size, self.next_swap);

        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Icon::new("shape-polygon").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Hex").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "hex", "Hex", model.as_deref(), Some(you.as_deref()), narrow);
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
                            .add(Text::new("Who moves first").style(TextStyle::Caption))
                            .add(Segmented::new(&mut next_first).item(FirstChoice::You, "You").item(FirstChoice::Model, "The model").icon_item(FirstChoice::Either, "dice", "Either"));
                    }
                    column
                        .add(Text::new("Tiles a side").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_size).item(9, "9").item(11, "11").item(13, "13"))
                        .add(Text::new("The swap rule").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_swap).item(true, "On").item(false, "Off"))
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
        self.next_swap = next_swap;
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
            let first = match (self.next_opponent, self.next_first) {
                (Opponent::Person, _) | (_, FirstChoice::You) => PERSON,
                (_, FirstChoice::Model) => PERSON.other(),
                (_, FirstChoice::Either) => {
                    if game_luck::coin() {
                        PERSON
                    } else {
                        PERSON.other()
                    }
                }
            };
            state.new_game(self.next_opponent, first, self.next_size, self.next_swap);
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
        let mine = if model { PERSON } else { state.game.turn().unwrap_or(PERSON) };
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
        self.ensure_sprites(ui, board.g.s);
        let now = ui.input(|i| i.time);
        let settled = self.shown.is_idle();
        let middle = board.centre(Cell { col: (n - 1) / 2, row: (n - 1) / 2 });
        let result = (state.finished() && !self.result_closed && settled).then(|| Rect::from_center_size(middle, vec2(320.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui.ctx().animate_value_with_time(Id::unique("agon-hex-depth"), goal, fade).clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let response = ui.interact(work, Id::unique("agon-hex-board"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The board: click an empty tile to glaze it"));

        let ease = depth * depth * (3.0 - 2.0 * depth);
        let (rx, rz) = set3d::reach(n);
        let unit = board.g.width();
        let camera = (depth > 0.004 && self.view3d.is_some()).then(|| {
            let shift = (work.center() - middle) / unit;
            let mut camera = Camera {
                yaw: self.spin * ease,
                pitch: TOP + (ANGLED + self.tilt - TOP) * ease,
                target: game_3d::vec3(shift.x * (1.0 - ease), 0.0, shift.y * (1.0 - ease)),
                half_height: 1.0,
                aspect: work.width() / work.height().max(1.0),
            };
            let top_half = work.height() / (2.0 * unit);
            camera.fit_box(rx, TALLEST, rz, 1.06);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            camera
        });
        let to_cell = |p: Pos2| -> Option<Cell> {
            match camera {
                Some(cam) => cam.pick((p.x - work.left()) / work.width(), (p.y - work.top()) / work.height(), 0.2).and_then(|w| set3d::cell_under(n, w)),
                None => board.cell_at(p),
            }
        };

        // The tile the pointer would glaze: an empty one, on the person's move.
        let may = settled && state.board_may_play();
        let pointer = response.hover_pos();
        let hover = pointer
            .filter(|_| may)
            .filter(|p| !result.is_some_and(|r| r.contains(*p)))
            .and_then(to_cell)
            .filter(|c| state.game.stone(*c).is_none());
        let turn = state.game.turn().unwrap_or(PERSON);
        // The name beside the pointer: the tile under it, taken or not, on any turn.
        let named = pointer.filter(|p| !result.is_some_and(|r| r.contains(*p))).and_then(to_cell);
        self.label = named;

        if let Some(cam) = camera {
            let layers = self.layers(state, now);
            let mut tiles: Vec<PlacedTile> = ring(n).into_iter().map(|(row, col, kind)| PlacedTile { row, col, kind, glaze: 1.0, press: 0.0 }).collect();
            for row in 0..n {
                for col in 0..n {
                    let c = Cell { col, row };
                    // The top layer shows; a glaze still coming blends in from the plain tile.
                    let (kind, t) = layers.iter().rev().find(|(at, _, _)| *at == c).map_or((TileKind::Plain, 1.0), |(_, k, t)| (*k, *t));
                    tiles.push(PlacedTile { row: i16::from(row), col: i16::from(col), kind, glaze: settle(t), press: hop(t) * 0.04 });
                }
            }
            let scale = ui.ctx().pixels_per_point();
            let (w, h) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(v) = self.view3d.as_mut() {
                let scene = v.set.scene(n, &tiles, cam);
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
            // The flat view's cues, projected onto the tiles' tops: the faint glaze under the
            // pointer, the last move's dot, the chain lighting.
            let corners = |c: Cell, k: f32| -> Vec<Pos2> {
                (0..6)
                    .map(|i| {
                        let a = (60.0 * i as f32 - 90.0).to_radians();
                        let centre = set3d::world(n, i16::from(c.row), i16::from(c.col), TALLEST - 0.05);
                        let p = centre + game_3d::vec3(0.577 * k * a.cos(), 0.0, 0.577 * k * a.sin());
                        let (px, py) = cam.project(p);
                        pos2(work.left() + px * work.width(), work.top() + py * work.height())
                    })
                    .collect()
            };
            if let Some(c) = hover {
                let colour = if turn == Colour::Red { Color32::from_rgba_unmultiplied(239, 106, 90, 80) } else { Color32::from_rgba_unmultiplied(91, 147, 240, 80) };
                ui.painter().add(egui::Shape::convex_polygon(corners(c, 0.8), colour, Stroke::NONE));
            }
            if self.shown.is_idle()
                && let Some(last) = state.game.last()
            {
                let ring = corners(last, 0.2);
                let centre = ring.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / 6.0;
                let r = ring.iter().map(|p| (p.to_vec2() - centre).length()).fold(0.0, f32::max);
                ui.painter().circle_filled(centre.to_pos2(), r, Color32::from_white_alpha(217));
            }
            if let (Some(t), Some(chain)) = (self.shown.chain(now), state.game.chain()) {
                let k = chain.len() as f32;
                for (i, cell) in chain.iter().enumerate() {
                    let a = (1.0 - (t * (k + 2.0) - (i as f32 + 1.0)).abs() / 1.5).clamp(0.0, 1.0) * 0.55;
                    if a > 0.0 {
                        ui.painter().add(egui::Shape::convex_polygon(corners(*cell, 0.8), Color32::from_white_alpha((a * 255.0) as u8), Stroke::NONE));
                    }
                }
                ui.ctx().request_repaint();
            }
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.3, 0.5);
                ui.ctx().request_repaint();
            }
        } else {
            self.paint_flat(ui, &board, state, now, 1.0, hover.map(|c| (c, turn)));
        }
        if let (Some(c), Some(p)) = (named, pointer) {
            let galley = ui.painter().layout_no_wrap(c.to_string(), FontId::proportional(12.0), Color32::WHITE);
            let r = Rect::from_min_size(p + vec2(14.0, 12.0), galley.size() + vec2(12.0, 6.0));
            ui.painter().rect_filled(r, r.height() / 2.0, Color32::from_rgba_unmultiplied(20, 22, 26, 210));
            ui.painter().galley(r.min + vec2(6.0, 3.0), galley, Color32::WHITE);
        }
        if response.clicked()
            && let Some(c) = hover
        {
            state.board_play(Move::Place(c));
        }
        if let Some(r) = result {
            self.result_card(ui, look, r, state);
        }
    }

    /// What the tiles show now, bottom layer first: a swapped first tile's red fading, then each
    /// glaze as far as it has come. On the long diagonal the swap's two layers share one tile.
    fn layers(&self, state: &State, now: f64) -> Vec<(Cell, TileKind, f32)> {
        let moves = state.game.moves();
        let mut out = Vec::new();
        let first = match moves.first() {
            Some((_, Move::Place(c))) => Some(*c),
            _ => None,
        };
        // A swap not yet shown leaves the first tile red; while it plays, the red fades.
        if let (Some(c), Some((_, Move::Swap))) = (first, moves.get(1)) {
            let left = self.shown.glaze(1, now).map_or(1.0, |t| 1.0 - t);
            if left > 0.0 {
                out.push((c, kind_of(moves[0].0), left));
            }
        }
        for (i, (colour, m)) in moves.iter().enumerate() {
            let cell = match m {
                Move::Place(c) => *c,
                Move::Swap => match first {
                    Some(c) => c.mirrored(),
                    None => continue,
                },
            };
            if state.game.stone(cell) != Some(*colour) {
                continue;
            }
            if let Some(t) = self.shown.glaze(i, now) {
                out.push((cell, kind_of(*colour), t));
            }
        }
        out
    }

    /// The board flat: the ring, every tile, the glazes as they come, the last move, the chain.
    fn paint_flat(&self, ui: &Ui, board: &Board, state: &State, now: f64, alpha: f32, hover: Option<(Cell, Colour)>) {
        let Some(sprites) = &self.sprites else { return };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = |a: f32| Color32::from_white_alpha((alpha * a * 255.0).round() as u8);
        let ppp = ui.ctx().pixels_per_point();
        let painter = ui.painter();
        let s = board.g.s;
        let draw = |c: Pos2, kind: TileKind, scale: f32, a: f32| {
            let tex = &sprites.tiles[&kind];
            let size = tex.resolution_vec2() / ppp * scale;
            painter.image(tex.id(), Rect::from_center_size(c, size), uv, tint(a));
        };
        let n = board.n;
        for (r, c, kind) in ring(n) {
            let (x, y) = board.g.centre(r, c);
            draw(pos2(x, y), kind, 1.0, 1.0);
        }
        let layers = self.layers(state, now);
        for row in 0..n {
            for col in 0..n {
                let cell = Cell { col, row };
                let at = board.centre(cell);
                let mine: Vec<(TileKind, f32)> = layers.iter().filter(|(c, _, _)| *c == cell).map(|(_, k, t)| (*k, *t)).collect();
                // A tile wholly glazed is drawn once, with its own shadow; otherwise plain under.
                if !(mine.len() == 1 && mine[0].1 >= 1.0) {
                    draw(at, TileKind::Plain, 1.0, 1.0);
                }
                for (kind, t) in mine {
                    let grow = 0.35 + 0.65 * settle(t);
                    draw(at, kind, grow * (1.0 - 0.05 * hop(t)), (t * 2.5).min(1.0));
                }
            }
        }
        if let Some((cell, colour)) = hover {
            draw(board.centre(cell), kind_of(colour), 1.0, 0.3);
        }
        if self.shown.is_idle()
            && let Some(last) = state.game.last()
        {
            painter.circle_filled(board.centre(last), s * 0.22, Color32::from_white_alpha((alpha * 217.0) as u8));
        }
        // The chain lights tile by tile from one side to the other.
        if let (Some(t), Some(chain)) = (self.shown.chain(now), state.game.chain()) {
            let k = chain.len() as f32;
            for (i, cell) in chain.iter().enumerate() {
                let peak = t * (k + 2.0) - (i as f32 + 1.0);
                let a = (1.0 - peak.abs() / 1.5).clamp(0.0, 1.0) * 0.55 * alpha;
                if a > 0.0 {
                    painter.add(egui::Shape::convex_polygon(hexagon(board.centre(*cell), s, 0.86), Color32::from_white_alpha((a * 255.0) as u8), Stroke::NONE));
                }
            }
            ui.ctx().request_repaint();
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = match state.game.outcome() {
            Some(Outcome::Won(w)) => {
                let who = Self::name_of(state, w);
                let wins = if who == "You" { "You win".to_owned() } else { format!("{who} wins") };
                (wins, if w == Colour::Red { "A chain from top to bottom".to_owned() } else { "A chain from left to right".to_owned() }, "trophy")
            }
            Some(Outcome::Resigned(c)) => {
                let who = Self::name_of(state, c.other());
                (if who == "You" { "You win".to_owned() } else { format!("{who} wins") }, "By resignation".to_owned(), "flag")
            }
            None => ("Stopped".to_owned(), "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-hex-result"), Sense::click());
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
            let (opponent, first, n, swap) = (state.opponent, state.game.first(), state.game.n(), state.game.swap_rule());
            state.new_game(opponent, first, n, swap);
        }
    }

    // ---- the panel ----

    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink(16.0);
        let reveal = self.reveal && state.model_colour().is_some();
        let top_height = if reveal { 178.0 } else { 100.0 };
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), top_height));
        let bottom = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 100.0), inner.max);
        let swap = swap_offered(state) && self.shown.is_idle();
        let swap_row = swap.then(|| Rect::from_min_max(pos2(inner.left(), bottom.top() - 12.0 - 44.0), pos2(inner.right(), bottom.top() - 12.0)));
        let list_bottom = swap_row.map_or(bottom.top() - 12.0, |r| r.top() - 12.0);
        let moves = Rect::from_min_max(pos2(inner.left(), top.bottom() + 12.0), pos2(inner.right(), list_bottom));
        self.player_card(ui, look, top, state, Colour::Blue);
        if moves.height() >= 80.0 {
            self.move_list(ui, look, moves, state);
        }
        if let Some(r) = swap_row
            && put(ui, r, Button::new("Swap: take their first tile").icon("refresh").size(ControlSize::Large).min_width(r.width())).clicked()
        {
            state.board_play(Move::Swap);
        }
        self.player_card(ui, look, bottom, state, Colour::Red);
    }

    fn player_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State, colour: Colour) {
        let t = look.tokens;
        let model = state.model_colour() == Some(colour);
        let live = !state.finished();
        let to_move = live && state.game.turn() == Some(colour);
        let fill = surface(ui, look, card, 18.0, Role::Surface, if to_move { 0.6 } else { 0.25 }).fill;
        let dot = if colour == Colour::Red { Color32::from_rgb(0xd0, 0x46, 0x3c) } else { Color32::from_rgb(0x2f, 0x6f, 0xd0) };
        if to_move {
            let x = card.left() + 3.0;
            ui.painter().line_segment([pos2(x, card.top() + 20.0), pos2(x, card.top() + 62.0)], Stroke::new(3.0, dot));
        }
        let name = Self::name_of(state, colour);
        let name = if name.chars().count() > 18 { name.chars().take(17).chain(['…']).collect() } else { name };
        let present = state.model_present();
        let won = match state.game.outcome() {
            Some(Outcome::Won(w)) => w == colour,
            Some(Outcome::Resigned(r)) => r != colour,
            None => false,
        };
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
        let goal = if colour == Colour::Red { "Joins top to bottom" } else { "Joins left to right" };
        let time = clock(state.time_used(colour));
        let reveal_now = self.reveal;
        let reveal = Shared::new(reveal_now);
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
                                    ui.painter().add(egui::Shape::convex_polygon(hexagon(r.center(), 7.0, 1.0), dot, Stroke::NONE));
                                    let label = if colour == Colour::Red { "plays red" } else { "plays blue" };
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
                    })),
            )
            .add(
                Row::new()
                    .gap(Space::S8)
                    .align(Align::Center)
                    .add(Badge::new(goal).icon("shape-polygon").height(24.0))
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
        // No fade at the edges: egui fades to a grey that dims the rows under it.
        child.spacing_mut().scroll.fade.strength = 0.0;
        let row_height = 28.0;
        egui::ScrollArea::vertical().id_salt("agon-hex-moves").auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(body.width(), moves.len() as f32 * row_height), Sense::hover());
            for (i, (colour, m)) in moves.iter().enumerate() {
                let top = rect.top() + i as f32 * row_height;
                let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                if !ui.is_rect_visible(line) {
                    continue;
                }
                let latest = i + 1 == moves.len();
                if latest {
                    ui.painter().rect_filled(line.shrink2(vec2(10.0, 2.0)), 8.0, mix(t.surface, t.accent, 0.22));
                }
                let quiet = if latest { t.text } else { t.muted };
                let mid = line.center().y;
                let text_at = |x: f32, w: f32, size: f32| Rect::from_min_size(pos2(x, mid - size * 0.7), vec2(w, size * 1.4));
                put(ui, text_at(line.left() + 18.0, 26.0, 11.5), Text::new(&(i + 1).to_string()).style(TextStyle::Caption).colour(quiet));
                let who = Self::name_of(state, *colour);
                let who: String = if who.chars().count() > 10 { who.chars().take(9).chain(['…']).collect() } else { who };
                put(ui, text_at(line.left() + 50.0, 90.0, 13.0), Text::new(&who).style(TextStyle::Caption).colour(quiet));
                put(ui, text_at(line.left() + 140.0, line.width() - 150.0, 13.0), Text::new(&m.to_string()).style(TextStyle::Label));
            }
        });
    }
}

fn resign_id() -> Id {
    Id::unique("agon-hex-resign")
}
