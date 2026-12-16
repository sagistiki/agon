//! The sea battle screen: the bar across the top, the two cases (flat or in 3D), and beside
//! them the two players with the shots between them. Before the first shot the person lays
//! out their fleet on a screen of its own (`placing`).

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
use game_3d::camera::{ISOMETRIC, TOP};
use game_3d::{Camera, Renderer};
use game_motion::slow;
use game_sound::{Sound, Sounds};
use sea_battle_core::{Fleet, Ship, ShotResult, Side, Square, Waters};

use crate::motion::{Act, Cue, Shown};
use crate::picture::{self, Hull, OUTER, PEG_RED, PEG_WHITE};
use crate::session::{Event, Session, State};
use crate::set3d::{self, HEIGHT, Moving, REACH_X, REACH_Z, SeaSet, TALLEST, WIDTH, case_at, square_centre, square_under};

pub mod placing;

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
/// Room above the cases for their names.
const LABELS: f32 = 30.0;

/// Who shoots first in the next game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FirstChoice {
    Me,
    Model,
    Either,
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: SeaSet,
    texture: Option<egui::TextureId>,
}

/// A ship lifted while the fleet is laid out: which, and where on it it was taken (in squares).
#[derive(Clone, Copy, Debug)]
struct Lifted {
    index: usize,
    grip: (f32, f32),
}

/// The two cases drawn flat, and what they were drawn for.
struct Flat {
    key: (u64, u64, u32, bool),
    theirs: egui::TextureHandle,
    mine: egui::TextureHandle,
}

pub struct SeaBattleUi {
    pub session: Session,
    pub sounds: Sounds,
    mode: Mode,
    shown: Shown,
    caught_up: bool,
    end_waits: bool,
    flat: Option<Flat>,
    /// The ship going down, drawn over its case: whose case, which, the hull, its picture.
    layer: Option<((bool, usize, Hull, u32, u64), egui::TextureHandle)>,
    pegs: Option<(u32, [egui::TextureHandle; 2])>,
    view3d: Option<View3d>,
    three_d: bool,
    spin: f32,
    tilt: f32,
    lifted: Option<Lifted>,
    /// The ship picked while the fleet is laid out.
    picked: Option<usize>,
    /// The board while laying out: what it was drawn for, and the picture.
    placing_picture: Option<((u64, u32, Option<usize>), egui::TextureHandle)>,
    /// The ship being carried, drawn alone.
    carried: Option<((usize, u32, u64), egui::TextureHandle)>,
    /// Once ready: when the board began to slide to its place, and from where.
    slide: Option<(f64, Rect)>,
    next_fleet: Fleet,
    next_first: FirstChoice,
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

fn colour(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A small peg, for the list of shots.
fn small_peg(ui: &Ui, centre: Pos2, radius: f32, red: bool) {
    let body = colour(if red { PEG_RED } else { PEG_WHITE });
    ui.painter().circle(centre, radius, body, Stroke::new(1.0, mix(body, Color32::BLACK, 0.35)));
}

/// The ground the cases lie on.
fn sea_bg(look: &Look) -> Color32 {
    let t = look.tokens;
    mix(mix(t.bg, Color32::BLACK, 0.035), mix(t.bg, Color32::BLACK, 0.22), look.night)
}

fn put(ui: &mut Ui, at: Rect, piece: impl egui::Widget) -> egui::Response {
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    child.add(piece)
}

impl SeaBattleUi {
    pub fn new(session: Session, sounds: Sounds) -> SeaBattleUi {
        SeaBattleUi {
            session,
            sounds,
            mode: Mode::System,
            shown: Shown::new(),
            caught_up: false,
            end_waits: false,
            flat: None,
            layer: None,
            pegs: None,
            view3d: None,
            three_d: false,
            spin: -0.42,
            tilt: 0.08,
            lifted: None,
            picked: None,
            placing_picture: None,
            carried: None,
            slide: None,
            next_fleet: Fleet::Classic,
            next_first: FirstChoice::Me,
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
        let set = SeaSet::new(&mut renderer);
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
            self.shown.restart(state.game.shots().len());
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        for cue in self.shown.advance(now, &state.game) {
            match cue {
                Cue::Peg { hit, after } => self.sounds.play_after(
                    if hit { Sound::Capture } else { Sound::Move },
                    Duration::from_secs_f32(after.max(0.0)),
                ),
                Cue::Sunk { after } => self
                    .sounds
                    .play_after(Sound::Promotion, Duration::from_secs_f32(after.max(0.0))),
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

        if state.placing() {
            self.placing_view(ui, &look, work, &mut state);
        } else {
            self.work(ui, &look, work, &mut state);
        }
        if state.you.is_some() {
            game_ui::playing_for_you(ui, work, &state.you_name());
        }
        if panel_width > 0.0 {
            self.panel(ui, &look, panel, &mut state);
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

    fn name_of(state: &State, side: Side) -> String {
        if side == state.model_side() { state.model_name() } else { "You".to_owned() }
    }

    /// How long a thing takes on this screen: nothing where motion is reduced, longer under `AGON_SLOW`.
    fn pace(look: &Look) -> f32 {
        if look.reduced_motion { 0.0 } else { slow() }
    }

    /// Turns what the game did into things to show and hear, in order.
    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        for event in events {
            match event {
                Event::Shot { side, at, result, by_model } => {
                    let index = state
                        .game
                        .shots()
                        .iter()
                        .rposition(|s| s.side == side && s.at == at)
                        .unwrap_or(state.game.shots().len().saturating_sub(1));
                    self.shown
                        .push(Act::new(index, side, at, result, !by_model), Self::pace(look));
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started => {
                    self.picked = None;
                    self.slide = None;
                    self.result_closed = false;
                    self.end_waits = false;
                    self.lifted = None;
                    self.shown.restart(0);
                    self.sounds.play(Sound::Start);
                }
                Event::Ready | Event::ModelReady => self.sounds.play(Sound::Castle),
                Event::Ended(_) | Event::Stopped => {
                    self.result_closed = false;
                    self.end_waits = true;
                }
                Event::Saved(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let id = Toasts::push(ui.ctx(), Toast::good("Game saved").text(name).action("Show"));
                    self.saved.insert(id, path);
                }
            }
        }
    }

    fn peg_textures(&mut self, ui: &Ui, unit: f32) -> &[egui::TextureHandle; 2] {
        let px = (unit * 0.6 * ui.ctx().pixels_per_point()).round().max(8.0) as u32;
        if self.pegs.as_ref().is_none_or(|(at, _)| *at != px) {
            let load = |red: bool| {
                let pixmap = picture::peg_sprite(red, px);
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [pixmap.width() as usize, pixmap.height() as usize],
                    pixmap.data(),
                );
                ui.ctx().load_texture("agon-sea-peg", image, egui::TextureOptions::LINEAR)
            };
            self.pegs = Some((px, [load(false), load(true)]));
        }
        &self.pegs.as_ref().expect("just made").1
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, state: &mut State) {
        // The seat across from the person: Connect while empty, the model's pill with an ✕ once taken.
        let narrow = bar.width() < game_ui::NARROW;
        let seat: Option<Option<String>> = if true { Some(state.client.is_some().then(|| state.model_name())) } else { None };
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let has_turns = !state.game.shots().is_empty();
        let (mut save, mut toggle_3d, mut home, mut start) = (false, false, false, false);
        let mut end: Option<String> = None;
        let mut muted = self.sounds.muted;
        let mut day = match self.mode {
            Mode::Light => true,
            Mode::Dark => false,
            Mode::System => benthic::look(ui).night < 0.5,
        };
        let was_day = day;
        let (has_home, has_3d, three_d) = (self.has_home, self.view3d.is_some(), self.three_d);
        let (mut next_fleet, mut next_first) = (self.next_fleet, self.next_first);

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
            .add(Icon::new("ship").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Sea battle").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "sea_battle", "Sea battle", model.as_deref(), Some(you.as_deref()), narrow);
                }
            }))
            .add(Spacer::grow())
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
                    ui.add(
                        Button::secondary("New game")
                            .icon("plus")
                            .size(ControlSize::Medium),
                    )
                };
                Popover::new().width(300.0).label("New game").show(&response, |ui| {
                    Column::new()
                        .gap(Space::S12)
                        .padding(Space::S16)
                        .align(Align::Stretch)
                        .add(Text::new("Fleet").style(TextStyle::Caption))
                        .add(
                            Segmented::new(&mut next_fleet)
                                .item(Fleet::Classic, "Five ships")
                                .item(Fleet::Ten, "Ten ships"),
                        )
                        .add(Text::new("First shot").style(TextStyle::Caption))
                        .add(
                            Segmented::new(&mut next_first)
                                .item(FirstChoice::Me, "You")
                                .icon_item(FirstChoice::Model, "robot", "The model")
                                .icon_item(FirstChoice::Either, "dice", "Either"),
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
        self.next_fleet = next_fleet;
        self.next_first = next_first;
        self.sounds.muted = muted;
        if day != was_day {
            self.mode = if day { Mode::Light } else { Mode::Dark };
        }
        if toggle_3d {
            self.three_d = !self.three_d;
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
        let person = Side::One;
        let first = match self.next_first {
            FirstChoice::Me => person,
            FirstChoice::Model => person.other(),
            FirstChoice::Either if nanos % 2 == 0 => person,
            FirstChoice::Either => person.other(),
        };
        state.new_game(person, self.next_fleet, first, nanos ^ 0x9E37_79B9_7F4A_7C15);
    }

    fn resign_dialog(&mut self, ui: &mut Ui, state: &mut State) {
        let line = format!("{} wins this game.", state.model_name());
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
            let person = state.person;
            state.resign(person);
        }
    }

    // ---- the cases ----

    /// The person's ship turned about its first square, or shifted back onto the waters.
    fn turned(waters: &Waters, index: usize) -> Option<Ship> {
        let old = waters.ships[index];
        let len = old.kind.len();
        let others: Vec<Ship> = waters.ships.iter().enumerate().filter(|(j, _)| *j != index).map(|(_, s)| *s).collect();
        // About its first square, then slid back along its new line until it fits.
        (0..len).find_map(|back| {
            let (col, row) = if old.down {
                (old.at.col.checked_sub(back)?, old.at.row)
            } else {
                (old.at.col, old.at.row.checked_sub(back)?)
            };
            let ship = Ship {
                at: Square::new(col, row),
                down: !old.down,
                ..old
            };
            Waters::allowed_among(waters.fleet, &others, &ship).then_some(ship)
        })
    }

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        ui.painter().rect_filled(work, 0.0, sea_bg(look));
        let room = Rect::from_min_max(work.min + vec2(28.0, 28.0 + LABELS), work.max - vec2(28.0, 28.0));
        let unit = (room.width() / WIDTH).min(room.height() / HEIGHT).max(4.0);
        let field = Rect::from_center_size(room.center().round(), vec2(WIDTH * unit, HEIGHT * unit));
        let to_screen = |x: f32, y: f32| field.min + vec2(x * unit, y * unit);
        let me = state.person;
        let them = state.model_side();
        let finished = state.finished();
        let settled = self.shown.is_idle();
        let result = (finished && !self.result_closed && settled)
            .then(|| Rect::from_center_size(work.center(), vec2(320.0, 196.0)));
        // While the board slides to its place after laying out, the view stays flat.
        let goal = if self.three_d && self.view3d.is_some() && self.slide.is_none() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui
            .ctx()
            .animate_value_with_time(Id::unique("agon-sea-depth"), goal, fade)
            .clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let now = ui.input(|i| i.time);
        let theirs_view = self.shown.view(&state.game, them);
        let mine_view = self.shown.view(&state.game, me);
        let moment = self.shown.moment(now);
        let last = [self.shown.last_on(&state.game, them), self.shown.last_on(&state.game, me)];
        let reveal = finished && settled;

        // The names over the cases.
        for (theirs, label) in [(true, "Their waters"), (false, "Your fleet")].into_iter().filter(|_| depth < 0.3) {
            let (x, y, k) = case_at(theirs);
            let at = to_screen(x, y);
            put(
                ui,
                Rect::from_min_size(at - vec2(0.0, 26.0), vec2(OUTER * k * unit, 20.0)),
                Text::new(label).style(TextStyle::Label),
            );
        }

        let response = ui.interact(work, Id::unique("agon-sea-board"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The two cases: their waters and your fleet"));
        let pointer_field = |p: Pos2| ((p.x - field.left()) / unit, (p.y - field.top()) / unit);

        // The flat cases, drawn again when what rests on them changes.
        let px_theirs = (OUTER * unit * ui.ctx().pixels_per_point()).round().clamp(64.0, 4096.0) as u32;
        let px_mine = (OUTER * set3d::K * unit * ui.ctx().pixels_per_point()).round().clamp(64.0, 4096.0) as u32;
        let sinking = moment.and_then(|m| m.sinking.map(|(i, p)| (m.side == them, i, p)));
        let key = (self.shown.revision, state.version, px_theirs, reveal);
        if self.flat.as_ref().is_none_or(|f| f.key != key) {
            let hide = |theirs: bool| sinking.filter(|s| s.0 == theirs).map(|s| vec![s.1]).unwrap_or_default();
            let theirs_board = picture::Board {
                owner: false,
                last: last[0],
                hidden: Vec::new(),
                hidden_ships: hide(true),
                reveal,
            };
            let mine_board = picture::Board {
                owner: true,
                last: last[1],
                hidden: Vec::new(),
                hidden_ships: hide(false),
                reveal: false,
            };
            let load = |pixmap: tiny_skia::Pixmap, name: &str| {
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [pixmap.width() as usize, pixmap.height() as usize],
                    pixmap.data(),
                );
                ui.ctx().load_texture(name, image, egui::TextureOptions::LINEAR)
            };
            self.flat = Some(Flat {
                key,
                theirs: load(picture::draw(&theirs_view, &theirs_board, px_theirs), "agon-sea-theirs"),
                mine: load(picture::draw(&mine_view, &mine_board, px_mine), "agon-sea-mine"),
            });
        }
        // The ship going down, as a layer over its case.
        if let Some((theirs, index, _)) = sinking {
            let waters = if theirs { &theirs_view } else { &mine_view };
            let px = if theirs { px_theirs } else { px_mine };
            let lkey = (theirs, index, Hull::Sunk, px, self.shown.revision);
            if self.layer.as_ref().is_none_or(|(k, _)| *k != lkey) {
                let pixmap = picture::ship_layer(waters, index, Hull::Sunk, px);
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [pixmap.width() as usize, pixmap.height() as usize],
                    pixmap.data(),
                );
                self.layer = Some((lkey, ui.ctx().load_texture("agon-sea-sinking", image, egui::TextureOptions::LINEAR)));
            }
        }
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let case_rect = |theirs: bool| {
            let (x, y, k) = case_at(theirs);
            Rect::from_min_size(to_screen(x, y), Vec2::splat(OUTER * k * unit))
        };
        let square_rect = |theirs: bool, sq: Square| {
            let (x, y) = square_centre(theirs, sq);
            let k = case_at(theirs).2;
            Rect::from_center_size(to_screen(x, y), Vec2::splat(unit * k))
        };

        let mut pressed: Option<(bool, Square)> = None;
        if depth > 0.004 && self.view3d.is_some() {
            let ease = depth * depth * (3.0 - 2.0 * depth);
            let mut camera = Camera {
                yaw: self.spin * ease,
                pitch: TOP + (ISOMETRIC + self.tilt - TOP) * ease,
                target: game_3d::vec3((field.center().x - work.center().x) / unit * (1.0 - ease) * 0.0, 0.1 * ease, 0.0),
                half_height: 1.0,
                aspect: work.width() / work.height().max(1.0),
            };
            // From the top it matches the flat cases; tilted it fits the room.
            let top_half = work.height() / (2.0 * unit);
            camera.target = game_3d::vec3(
                (work.center().x - field.center().x) / unit * (1.0 - ease),
                0.1 * ease,
                (work.center().y - field.center().y) / unit * (1.0 - ease),
            );
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.06);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            let moving = Moving {
                falling: moment.and_then(|m| m.falling.map(|h| (m.side == them, m.at, m.red, h * 1.6))),
                sinking,
                aim: moment.and_then(|m| m.aim.map(|a| (m.side == them, m.at, a))),
                ring: moment.and_then(|m| m.ripple.map(|r| (m.side == them, m.at, r, m.red))),
                last,
                reveal,
            };
            let scale = ui.ctx().pixels_per_point();
            let (width, height) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(view) = self.view3d.as_mut() {
                let scene = view.set.scene(&theirs_view, &mine_view, &moving, camera);
                let (pic, fresh) = view.renderer.render(width, height, &scene);
                let id = match view.texture {
                    Some(id) => {
                        if fresh {
                            view.gpu.renderer.write().update_egui_texture_from_wgpu_texture(
                                &view.gpu.device,
                                pic,
                                wgpu::FilterMode::Linear,
                                id,
                            );
                        }
                        id
                    }
                    None => view.gpu.renderer.write().register_native_texture(&view.gpu.device, pic, wgpu::FilterMode::Linear),
                };
                if fresh || view.texture.is_none() {
                    benthic::glass::share(&view.gpu, id, pic);
                }
                view.texture = Some(id);
                ui.painter().image(id, work, uv, Color32::WHITE);
            }
            // Near the top view the flat cases lie over the set, fading as it tilts.
            let flat = (1.0 - depth * 3.5).clamp(0.0, 1.0);
            if flat > 0.0 {
                self.paint_flat(ui, &case_rect, &square_rect, moment.as_ref(), sinking, them, unit, flat);
            }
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
                let (x, y) = set3d::field(hit);
                pressed = square_under(x, y);
            }
        } else {
            self.paint_flat(ui, &case_rect, &square_rect, moment.as_ref(), sinking, them, unit, 1.0);
            if response.clicked()
                && let Some(pointer) = response.interact_pointer_pos()
                && !result.is_some_and(|card| card.contains(pointer))
            {
                let (x, y) = pointer_field(pointer);
                pressed = square_under(x, y);
            }
            // The square under the pointer on their waters, when it is the person's shot.
            if state.person_may_shoot()
                && settled
                && let Some(p) = response.hover_pos()
                && let Some((true, sq)) = {
                    let (x, y) = pointer_field(p);
                    square_under(x, y)
                }
                && !theirs_view.is_shot(sq)
            {
                let r = square_rect(true, sq);
                ui.painter().rect_stroke(r.shrink(unit * 0.04), unit * 0.12, Stroke::new(2.0, Color32::from_rgb(242, 196, 90)), egui::StrokeKind::Inside);
                ui.painter().circle_stroke(r.center(), unit * 0.26, Stroke::new(1.5, Color32::from_rgba_unmultiplied(242, 196, 90, 200)));
            }
        }

        match pressed {
            // A shot at their waters, when it is the person's.
            Some((true, sq)) if state.person_may_shoot() && settled => {
                if state.game.waters(them).is_shot(sq) {
                    self.sounds.play(Sound::Illegal);
                } else {
                    state.person_shoots(sq);
                }
            }
            _ => {}
        }

        // Just ready: the large board slides into its case, and their waters come up.
        if let Some((began, from)) = self.slide {
            let p = ((now - began) / placing::SLIDE).clamp(0.0, 1.0) as f32;
            if p >= 1.0 {
                self.slide = None;
            } else {
                let e = p * p * (3.0 - 2.0 * p);
                let to = case_rect(false);
                let bg = sea_bg(look);
                ui.painter().rect_filled(case_rect(true).expand(2.0), 0.0, bg.gamma_multiply(1.0 - e));
                ui.painter().rect_filled(to.expand(2.0), 0.0, bg);
                let r = Rect::from_min_max(from.min.lerp(to.min, e), from.max.lerp(to.max, e));
                if let Some((_, texture)) = &self.placing_picture {
                    ui.painter().image(texture.id(), r, uv, Color32::WHITE);
                }
                ui.ctx().request_repaint();
            }
        }
        if let Some(card) = result {
            self.result_card(ui, look, card, state);
        }
    }

    /// The flat cases and what moves on them, `alpha` of their full strength.
    #[allow(clippy::too_many_arguments)]
    fn paint_flat(
        &mut self,
        ui: &Ui,
        case_rect: &dyn Fn(bool) -> Rect,
        square_rect: &dyn Fn(bool, Square) -> Rect,
        moment: Option<&crate::motion::Moment>,
        sinking: Option<(bool, usize, f32)>,
        them: Side,
        unit: f32,
        alpha: f32,
    ) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = Color32::from_white_alpha((alpha * 255.0) as u8);
        if let Some(flat) = &self.flat {
            ui.painter().image(flat.theirs.id(), case_rect(true), uv, tint);
            ui.painter().image(flat.mine.id(), case_rect(false), uv, tint);
        }
        if let Some((theirs, _, p)) = sinking
            && let Some((_, layer)) = &self.layer
        {
            // Theirs comes into view rusted; yours goes from steel to rust (the steel one is
            // drawn under it from the case below the layer).
            ui.painter().image(layer.id(), case_rect(theirs), uv, Color32::from_white_alpha((alpha * p * 255.0) as u8));
        }
        let Some(m) = moment else { return };
        let theirs = m.side == them;
        let cell = square_rect(theirs, m.at);
        let k = case_at(theirs).2;
        if let Some(a) = m.aim {
            let gold = Color32::from_rgba_unmultiplied(242, 196, 90, (alpha * a * 255.0) as u8);
            let r = unit * k * (0.34 + 0.5 * (1.0 - a));
            ui.painter().circle_stroke(cell.center(), r, Stroke::new(2.0, gold));
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let from = cell.center() + vec2(dx, dy) * r * 0.65;
                let to = cell.center() + vec2(dx, dy) * r * 1.25;
                ui.painter().line_segment([from, to], Stroke::new(2.0, gold));
            }
        }
        if let Some(h) = m.falling {
            let pegs = self.peg_textures(ui, unit * k);
            let size = unit * k * 0.6 * (1.0 + 0.9 * h);
            ui.painter().circle_filled(
                cell.center() + vec2(unit * k * 0.05, unit * k * (0.06 + 0.35 * h)),
                unit * k * 0.17,
                Color32::from_black_alpha((alpha * 90.0 * (1.0 - 0.6 * h)) as u8),
            );
            ui.painter().image(
                pegs[usize::from(m.red)].id(),
                Rect::from_center_size(cell.center() - vec2(0.0, unit * k * 0.5 * h), Vec2::splat(size)),
                uv,
                Color32::from_white_alpha((alpha * (1.0 - h * 0.35) * 255.0) as u8),
            );
        }
        if let Some(r) = m.ripple {
            let base = if m.red { Color32::from_rgb(255, 120, 90) } else { Color32::from_rgb(210, 240, 248) };
            for (i, lag) in [0.0, 0.3].into_iter().enumerate() {
                let s = (r - lag).clamp(0.0, 1.0);
                if s <= 0.0 {
                    continue;
                }
                let colour = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (alpha * (1.0 - s) * 220.0) as u8);
                ui.painter().circle_stroke(cell.center(), unit * k * (0.25 + 0.75 * s), Stroke::new(2.5 - i as f32, colour));
            }
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = match state.game.outcome() {
            Some(outcome) if outcome.winner == state.person => (
                "You win",
                if outcome.resigned { "They resigned".to_owned() } else { "Their whole fleet is sunk".to_owned() },
                "trophy",
            ),
            Some(outcome) => (
                "Game over",
                format!(
                    "{} wins{}",
                    state.model_name(),
                    if outcome.resigned { "" } else { ", your fleet is sunk" }
                ),
                if outcome.resigned { "flag" } else { "ship" },
            ),
            None => ("Stopped", "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-sea-result"), Sense::click());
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
                        if ui.add(Button::quiet("Look at the waters").size(ControlSize::Medium)).clicked() {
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
            self.next_fleet = state.game.fleet();
            self.start_game(state);
        }
    }

    // ---- the panel ----

    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink(16.0);
        let reveal = self.reveal;
        let top_height = if reveal { 178.0 } else { 100.0 };
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), top_height));
        let bottom = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 100.0), inner.max);
        let shots = Rect::from_min_max(pos2(inner.left(), top.bottom() + 12.0), pos2(inner.right(), bottom.top() - 12.0));
        let (them, me) = (state.model_side(), state.person);
        self.player_card(ui, look, top, state, them);
        if shots.height() >= 80.0 {
            self.shot_list(ui, look, shots, state);
        }
        self.player_card(ui, look, bottom, state, me);
    }

    fn player_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State, side: Side) {
        let t = look.tokens;
        let model = state.model_side() == side;
        let live = !state.finished();
        // Both fleets are laid out at the same time; the shooting begins when both are ready.
        let laying_out = live && !state.game.both_ready();
        let to_move = live && state.game.both_ready() && state.game.turn() == side;
        let side_ready = state.game.is_ready(side);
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
            if won { "Winner" } else { "Game over" }
        } else if model && state.client.is_none() {
            "Not connected"
        } else if model && !present {
            "Away"
        } else if laying_out && !side_ready {
            if model { "Laying out its fleet" } else { "Laying out the fleet" }
        } else if laying_out {
            "Fleet ready"
        } else if model && to_move {
            "Thinking"
        } else if to_move {
            "Your shot"
        } else {
            "Waiting"
        };
        let fleet = state.game.waters(side);
        let afloat = (0..fleet.ships.len()).filter(|&i| !fleet.is_sunk(i)).count();
        let pips = format!("{afloat}/{}", fleet.ships.len());
        let hits = state.game.shots().iter().filter(|s| s.side == side && s.result.is_hit()).count();
        let off = hits as u8;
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
                            Avatar::blob_of("the person")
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
                                        small_peg(ui, r.center(), 7.0, model);
                                        let label = if model { "shoots red at your fleet".to_owned() } else { "your pegs".to_owned() };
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
                                    } else if status == "Fleet ready" {
                                        ui.add(Badge::new("Fleet ready").tone(Tone::Good).icon("check").height(18.0));
                                    } else {
                                        if status == "Thinking" || status == "Laying out its fleet" {
                                            ui.add(Loader::new().size(14.0).label(status));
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
                    .add(Badge::new(&pips).icon("ship").height(24.0))
                    .add(Egui::new(|ui| {
                        if off > 0 {
                            ui.add(Badge::new(&format!("{off}")).icon("target").height(24.0));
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

    fn shot_list(&mut self, ui: &mut Ui, look: &Look, area: Rect, state: &State) {
        let t = look.tokens;
        surface(ui, look, area, 18.0, Role::Surface, 0.25);
        let shots: Vec<_> = state.game.shots().iter().take(self.shown.resting()).copied().collect();
        let body = area.shrink2(vec2(0.0, 8.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        if shots.is_empty() {
            let mut centre = child.new_child(UiBuilder::new().max_rect(Rect::from_center_size(body.center(), vec2(body.width() - 32.0, 20.0))));
            centre.vertical_centered(|ui| {
                ui.add(Text::new("No shots yet").style(TextStyle::Caption).colour(t.muted));
            });
            return;
        }
        let model = state.model_side();
        let row_height = 30.0;
        egui::ScrollArea::vertical()
            .id_salt("agon-sea-shots")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(body.width(), shots.len() as f32 * row_height), Sense::hover());
                for (i, shot) in shots.iter().enumerate() {
                    let top = rect.top() + i as f32 * row_height;
                    let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                    if !ui.is_rect_visible(line) {
                        continue;
                    }
                    if i + 1 == shots.len() {
                        ui.painter().rect_filled(line.shrink2(vec2(10.0, 2.0)), 8.0, mix(t.surface, t.accent, 0.22));
                    }
                    let mid = line.center().y;
                    let text_at = |x: f32, w: f32, size: f32| Rect::from_min_size(pos2(x, mid - size * 0.7), vec2(w, size * 1.4));
                    put(ui, text_at(line.left() + 18.0, 26.0, 11.5), Text::new(&format!("{}", i + 1)).style(TextStyle::Caption).colour(t.muted));
                    let who = if shot.side == model { "them" } else { "you" };
                    put(ui, text_at(line.left() + 50.0, 46.0, 11.5), Text::new(who).style(TextStyle::Caption).colour(t.muted));
                    put(ui, text_at(line.left() + 96.0, 40.0, 13.0), Text::new(&shot.at.to_string()).style(TextStyle::Label));
                    small_peg(ui, pos2(line.left() + 148.0, mid), 6.0, shot.result.is_hit());
                    let words = match shot.result {
                        ShotResult::Miss => "miss".to_owned(),
                        ShotResult::Hit => "hit".to_owned(),
                        ShotResult::Sunk(i) => {
                            let kind = state.game.waters(shot.side.other()).ships[i].kind;
                            match state.game.fleet() {
                                Fleet::Classic => format!("sunk {}", kind.name()),
                                Fleet::Ten if kind.len() == 1 => "sunk, 1 square".to_owned(),
                                Fleet::Ten => format!("sunk, {} squares", kind.len()),
                            }
                        }
                    };
                    put(ui, text_at(line.left() + 162.0, line.width() - 170.0, 13.0), Text::new(&words).style(TextStyle::Label));
                }
            });
    }
}

fn resign_id() -> Id {
    Id::unique("agon-sea-resign")
}
