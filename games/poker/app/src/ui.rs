//! The poker screen: the bar across the top, the felt table (flat or in 3D) with the betting
//! bar under it, and beside it everyone at the table from the button. The person sits at the
//! bottom with one to five models by the rim (look A, Sagi's pick 15.12): each model's two small
//! cards above its name tag, its bet on the felt toward the middle, the board in the middle with
//! the pot line under it. The program deals.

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
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton, Segmented, Slider};
use egui::{Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_3d::camera::TOP;
use game_3d::{Camera, Renderer};
use game_motion::slow;
use game_sound::{Sound, Sounds};
use poker_core::{Action, Card, RingHappening, Settings};

use crate::layout::{self, CARD_H, CARD_W, CHIP, HEIGHT, TAG_H, TAG_W, WIDTH};
use crate::motion::{Cue, Flight, Shown, grouped};
use crate::session::{Event, Session, State};
use crate::set3d::{self, CARD_T, Lying, PokerSet, REACH_X, REACH_Z, TALLEST};

const BAR: f32 = 52.0;
const PANEL: f32 = 336.0;
/// The betting bar under the table.
const ACTIONS: f32 = 60.0;
/// The angled 3D view's pitch: from straight down (the flat view) to this.
const ANGLED: f32 = 0.9;
/// A row of the panel, and the gap between rows.
const ROW: f32 = 48.0;
const ROW_GAP: f32 = 8.0;

/// Who deals the first hand of the next match.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FirstDealer {
    You,
    /// The model on the person's left.
    Model,
    Either,
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: PokerSet,
    texture: Option<egui::TextureId>,
}

/// The deck, the chips and the table as textures, loaded once.
struct Art {
    faces: HashMap<String, egui::TextureHandle>,
    back: egui::TextureHandle,
    chips: Vec<(u32, egui::TextureHandle)>,
    table: egui::TextureHandle,
}

/// A card to draw: its face (none for its back), where it lies in table units, how high it
/// is lifted (0 at rest), how wide it shows while it turns, how solid, whether it is one of the
/// five that won, its size against a full card and how far it is turned (radians, clockwise).
#[derive(Clone, Copy, Debug)]
struct Drawn {
    face: Option<Card>,
    at: (f32, f32),
    lift: f32,
    width: f32,
    alpha: f32,
    lit: bool,
    scale: f32,
    lean: f32,
}

/// Words on the felt: an amount under chips, or the pot line.
struct Words {
    text: String,
    at: (f32, f32),
    pot: bool,
}

/// A seat's name tag by the rim.
struct Tag {
    seat: usize,
    at: (f32, f32),
    name: String,
    /// Its stack, "All-in" or "Out".
    line: String,
    gold_line: bool,
    /// The one to act: a gold outline.
    to_act: bool,
    /// Folded or out: dimmed.
    dim: bool,
    /// Words under it: "Folded", "Waiting for a model".
    under: Option<(String, bool)>,
    /// No model sits here: the tag offers Connect.
    empty: bool,
    present: bool,
    /// The person's own tag.
    person: bool,
}

pub struct PokerUi {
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
    next_stack: u32,
    next_players: usize,
    next_first: FirstDealer,
    reveal: bool,
    result_closed: bool,
    raise_to: f32,
    raise_key: (u32, usize),
    saved: HashMap<u64, PathBuf>,
    pub has_home: bool,
    pub go_home: bool,
}

fn texture(ui: &Ui, name: &str, pixmap: &tiny_skia::Pixmap) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
    let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
    ui.ctx().load_texture(name, image, options)
}

fn lerp(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

const GOLD: Color32 = Color32::from_rgb(240, 200, 96);

/// Gold for words and outlines: bright by night, a deeper amber by day so it reads on light
/// grounds.
fn gold(look: &Look) -> Color32 {
    mix(Color32::from_rgb(170, 116, 14), GOLD, look.night)
}

/// The four corners of a card `size` across, its middle at `centre`, turned `lean` radians
/// clockwise: top left, top right, bottom right, bottom left.
fn corners(centre: Pos2, size: Vec2, lean: f32) -> [Pos2; 4] {
    let (sin, cos) = lean.sin_cos();
    let turn = |dx: f32, dy: f32| centre + vec2(dx * cos - dy * sin, dx * sin + dy * cos);
    let (w, h) = (size.x / 2.0, size.y / 2.0);
    [turn(-w, -h), turn(w, -h), turn(w, h), turn(-w, h)]
}

/// A picture laid over four corners.
fn quad(ui: &Ui, id: egui::TextureId, corners: [Pos2; 4], colour: Color32) {
    let uvs = [pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)];
    let mut mesh = egui::Mesh::with_texture(id);
    for (pos, uv) in corners.iter().zip(uvs) {
        mesh.vertices.push(egui::epaint::Vertex { pos: *pos, uv, color: colour });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

impl PokerUi {
    pub fn new(session: Session, sounds: Sounds) -> PokerUi {
        PokerUi {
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
            next_stack: 1000,
            next_players: 2,
            next_first: FirstDealer::You,
            reveal: false,
            result_closed: false,
            raise_to: 0.0,
            raise_key: (0, usize::MAX),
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
        let set = PokerSet::new(&mut renderer);
        self.view3d = Some(View3d { gpu, renderer, set, texture: None });
    }

    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    /// Shows the models' reasons in the panel (as the eye beside the panel's title does).
    pub fn set_reveal(&mut self, on: bool) {
        self.reveal = on;
    }

    fn ensure_art(&mut self, ui: &Ui) {
        if self.art.is_some() {
            return;
        }
        let mut faces = HashMap::new();
        for s in ['s', 'h', 'd', 'c'] {
            for r in "23456789TJQKA".chars() {
                let name = format!("{r}{s}");
                if let Some(p) = game_cards::face(&name) {
                    faces.insert(name.clone(), texture(ui, &format!("agon-card-{name}"), p));
                }
            }
        }
        let chips = game_cards::CHIPS
            .iter()
            .filter_map(|&v| game_cards::chip(v).map(|p| (v, texture(ui, &format!("agon-chip-{v}"), p))))
            .collect();
        self.art = Some(Art {
            faces,
            back: texture(ui, "agon-card-back", game_cards::back()),
            chips,
            table: texture(ui, "agon-table", game_cards::table()),
        });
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
            let person = state.person;
            self.shown.catch_up(&state.game, person);
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        for cue in self.shown.advance(now) {
            let after = |s: f32| Duration::from_secs_f32(s.max(0.0));
            match cue {
                Cue::Shuffle => self.sounds.play(Sound::Shuffle),
                Cue::Slide { after: a } => self.sounds.play_after(Sound::CardSlide, after(a)),
                Cue::Place { after: a } => self.sounds.play_after(Sound::CardPlace, after(a)),
                Cue::Chips { after: a } => self.sounds.play_after(Sound::Chips, after(a)),
                Cue::Pot { after: a } => self.sounds.play_after(Sound::Pot, after(a)),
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
        let panel_width = if body.width() >= 820.0 { PANEL } else { 0.0 };
        let work = Rect::from_min_max(body.min, pos2(body.right() - panel_width, body.bottom()));
        let panel = Rect::from_min_max(pos2(body.right() - panel_width, body.top()), body.max);

        self.work(ui, &look, work, &mut state, panel_width == 0.0);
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

    fn pace(look: &Look) -> f32 {
        if look.reduced_motion { 0.0 } else { slow() }
    }

    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        let names: Vec<String> = (0..state.players()).map(|s| state.name_of(s)).collect();
        for event in events {
            match event {
                Event::Table { happening, .. } => {
                    if matches!(happening, RingHappening::MatchOver { .. }) {
                        self.end_waits = true;
                        self.result_closed = false;
                    }
                    self.shown.hear(&happening, &state.game, state.person, &names, Self::pace(look));
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started => {
                    self.result_closed = false;
                    self.end_waits = false;
                    // The stacks before the first hand's blinds.
                    let game = &state.game;
                    let hand = game.hand();
                    let first = game.history.is_empty() && hand.ended.is_none();
                    let stacks = (0..game.players())
                        .map(|s| if first { game.stacks[s] + hand.put[s] } else { game.settings.stack })
                        .collect();
                    self.shown.restart(stacks);
                    self.sounds.play(Sound::Start);
                }
                Event::Stopped => {
                    self.result_closed = false;
                    self.end_waits = true;
                }
                Event::Saved(path) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let id = Toasts::push(ui.ctx(), Toast::good("Match saved").text(name).action("Show"));
                    self.saved.insert(id, path);
                }
            }
        }
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, state: &mut State) {
        let narrow = bar.width() < game_ui::NARROW;
        let players = state.players();
        // The seat across from the person: heads-up, the model's (Connect while empty, its pill
        // once taken). At a larger table each empty seat offers Connect on its own tag; the bar
        // offers one more while a seat is free, and once every seat is taken a pill whose ✕ lets
        // every model go (the hub empties all the seats at once).
        let against: Option<String> = if players == 2 {
            state.models[0].seated().then(|| state.model_name())
        } else {
            let free = (0..state.models.len()).any(|k| !state.models[k].seated() && !state.game.out.contains(&state.seat_of_model(k)));
            (!free).then(|| "Every model".to_owned())
        };
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let has_actions = !state.notes.is_empty();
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
        let (mut next_stack, mut next_first, mut next_players) = (self.next_stack, self.next_first, self.next_players);

        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Egui::new(|ui| suit_mark(ui, 's', 18.0)))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Poker").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                game_ui::seats(ui, "poker", "Poker", against.as_deref(), Some(you.as_deref()), narrow);
            }))
            .add(Spacer::grow())
            .add(ToolButton::new("cube", if three_d { "Flat view" } else { "3D view" }).chosen(three_d).enabled(has_3d).clicked(&mut toggle_3d))
            .add(ToolButton::new("download", "Save the match").enabled(has_actions).clicked(&mut save))
            .add(Egui::new(|ui| {
                let response = ui.add(ToolButton::new("flag", "End the match").enabled(live));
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
                let response = ui.add(Button::secondary("New match").icon("plus").size(ControlSize::Medium));
                Popover::new().width(300.0).label("New match").show(&response, |ui| {
                    let left = if next_players == 2 { "The model" } else { "Your left" };
                    Column::new()
                        .gap(Space::S12)
                        .padding(Space::S16)
                        .align(Align::Stretch)
                        .add(Text::new("Players").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_players).item(2, "2").item(3, "3").item(4, "4").item(5, "5").item(6, "6"))
                        .add(Text::new("Chips each").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_stack).item(500, "500").item(1000, "1000").item(2000, "2000"))
                        .add(Text::new("First dealer").style(TextStyle::Caption))
                        .add(
                            Segmented::new(&mut next_first)
                                .item(FirstDealer::You, "You")
                                .item(FirstDealer::Model, left)
                                .icon_item(FirstDealer::Either, "dice", "Either"),
                        )
                        .add(Spacer::fixed(Space::S4))
                        .add(Egui::new(|ui| {
                            let width = ui.available_width();
                            if ui.add(Button::new("Deal").icon("play").min_width(width)).clicked() {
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
        self.next_stack = next_stack;
        self.next_first = next_first;
        self.next_players = next_players;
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
            self.start_match(state);
        }
        match end.as_deref() {
            Some("stop") => {
                state.stop();
            }
            Some("resign") => overlay::open(ui.ctx(), resign_id()),
            _ => {}
        }
    }

    fn start_match(&mut self, state: &mut State) {
        let nanos = game_luck::fresh_seed();
        let players = self.next_players.clamp(2, 6);
        // Seat 0 deals the first hand; the person sits there, or at the last seat so the model
        // on their left deals.
        let person = match self.next_first {
            FirstDealer::You => 0,
            FirstDealer::Model => players - 1,
            FirstDealer::Either => (nanos % players as u64) as usize,
        };
        let settings = Settings { stack: self.next_stack, small: (self.next_stack / 100).max(1), double_every: 10 };
        state.new_match(person, players, settings, nanos);
    }

    fn resign_dialog(&mut self, ui: &mut Ui, state: &mut State) {
        let line = if state.players() == 2 {
            format!("{} wins the match.", state.model_name())
        } else {
            "Your hand is folded and you leave the table with nothing; the models play on.".to_owned()
        };
        let answer = Dialog::new(resign_id())
            .icon("flag")
            .title("Resign this match?")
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

    // ---- the table ----

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State, no_panel: bool) {
        let t = look.tokens;
        ui.painter().rect_filled(work, 0.0, mix(mix(t.bg, Color32::BLACK, 0.035), mix(t.bg, Color32::BLACK, 0.22), look.night));
        // Room above the table for the cards of the seat across, which stand over the rim.
        let room = Rect::from_min_max(work.min + vec2(24.0, 30.0), pos2(work.right() - 24.0, work.bottom() - ACTIONS - 30.0));
        let unit = (room.width() / WIDTH).min(room.height() / (HEIGHT + 0.4)).max(8.0);
        let table = Rect::from_center_size(room.center() + vec2(0.0, unit * 0.2), vec2(WIDTH * unit, HEIGHT * unit));
        let bar_width = (work.width() - 32.0).min(880.0);
        let actions = Rect::from_center_size(pos2(work.center().x, table.bottom() + 12.0 + ACTIONS / 2.0), vec2(bar_width, ACTIONS));
        let settled = self.shown.is_idle();
        let result = (state.finished() && !self.result_closed && settled).then(|| Rect::from_center_size(table.center(), vec2(320.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui.ctx().animate_value_with_time(Id::unique("agon-poker-depth"), goal, fade).clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let now = ui.input(|i| i.time);
        let response = ui.interact(table.expand(12.0), Id::unique("agon-poker-table"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The poker table"));

        let viewer = state.person;
        let (cards, chips, moving, mut words, button) = self.layout_now(now, viewer);
        if no_panel && let Some(stack) = self.shown.view.stacks.get(viewer).filter(|_| !self.shown.view.out.get(viewer).copied().unwrap_or(false)) {
            words.push(Words { text: grouped(*stack), at: layout::OWN_STACK, pot: false });
        }
        let tags = self.tags(state, settled);

        if depth > 0.004 && self.view3d.is_some() {
            let ease = depth * depth * (3.0 - 2.0 * depth);
            let shift = (work.center() - table.center()) / unit;
            let mut camera = Camera {
                yaw: self.spin * ease,
                pitch: TOP + (ANGLED + self.tilt - TOP) * ease,
                target: game_3d::vec3(shift.x * (1.0 - ease), 0.0, shift.y * (1.0 - ease)),
                half_height: 1.0,
                aspect: work.width() / work.height().max(1.0),
            };
            let top_half = work.height() / (2.0 * unit);
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.04);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            let lying: Vec<Lying> = cards
                .iter()
                .map(|d| Lying { at: d.at, height: d.lift * 0.9, turn: d.lean, width: d.width, scale: d.scale, alpha: d.alpha })
                .collect();
            let mut all_chips = chips.clone();
            all_chips.extend(moving.iter().copied());
            let scale = ui.ctx().pixels_per_point();
            let (width, height) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(v) = self.view3d.as_mut() {
                let scene = v.set.scene(&lying, &all_chips, button, camera);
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
            // The faces of the cards, laid over their slabs.
            let at = |x: f32, y: f32, h: f32| {
                let (px, py) = camera.project(set3d::world(x, y, h));
                pos2(work.left() + px * work.width(), work.top() + py * work.height())
            };
            for d in &cards {
                self.paint_face_3d(ui, d, &at);
            }
            // The letter on the dealer button.
            if let Some(b) = button {
                let (top, edge) = (at(b.0, b.1, 0.08), at(b.0 + 0.25, b.1, 0.08));
                ui.painter().text(top, egui::Align2::CENTER_CENTER, "D", FontId::proportional(((edge - top).length() * 1.15).max(8.0)), Color32::from_rgb(40, 34, 28));
            }
            let flat = (1.0 - depth * 3.5).clamp(0.0, 1.0);
            if flat > 0.0 {
                self.paint_flat(ui, table, unit, &cards, &chips, &moving, button, flat);
            }
            for w in &words {
                paint_words(ui, at(w.at.0, w.at.1, 0.0), unit, w);
            }
            for tag in &tags {
                self.paint_tag(ui, look, at(tag.at.0, tag.at.1, 0.0), unit, tag);
            }
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.35, 0.5);
                ui.ctx().request_repaint();
            }
        } else {
            self.paint_flat(ui, table, unit, &cards, &chips, &moving, button, 1.0);
            for w in &words {
                paint_words(ui, table.min + vec2(w.at.0 * unit, w.at.1 * unit), unit, w);
            }
            for tag in &tags {
                self.paint_tag(ui, look, table.min + vec2(tag.at.0 * unit, tag.at.1 * unit), unit, tag);
            }
        }

        self.actions(ui, look, actions, state, settled);
        if let Some(card) = result {
            self.result_card(ui, look, card, state);
        }
    }

    /// Every seat's tag, the person's too (left of their cards), as the table shows it now.
    fn tags(&self, state: &State, settled: bool) -> Vec<Tag> {
        let v = &self.shown.view;
        let n = v.players().min(state.players());
        let viewer = state.person;
        let to_act = if settled { state.to_act() } else { None };
        (0..n)
            .filter_map(|seat| {
                let person = seat == viewer;
                let at = if person { layout::OWN_TAG } else { layout::tag(seat, viewer, n)? };
                let model = state.model_at(seat);
                let empty = !person && model.is_none_or(|m| !m.seated());
                let out = v.out[seat];
                let folded = v.folded[seat] && !out;
                let all_in = v.all_in(seat);
                let acting = to_act == Some(seat);
                let line = if out {
                    "Out".to_owned()
                } else if all_in {
                    "All-in".to_owned()
                } else {
                    grouped(v.stacks[seat])
                };
                let under = if folded {
                    Some(("Folded".to_owned(), false))
                } else if acting && empty {
                    Some(("Waiting for a model".to_owned(), true))
                } else {
                    None
                };
                Some(Tag {
                    seat,
                    at,
                    name: if person { "You".to_owned() } else if empty { "Connect".to_owned() } else { state.name_of(seat) },
                    line,
                    gold_line: all_in,
                    to_act: acting,
                    dim: folded || out,
                    under,
                    empty: empty && !out,
                    present: person || model.is_some_and(|m| m.present()),
                    person,
                })
            })
            .collect()
    }

    /// What lies on the table now, seen from the person's seat: the cards, the chips at rest,
    /// the chips in the air, the words, and the dealer button.
    #[allow(clippy::type_complexity)]
    fn layout_now(&self, now: f64, viewer: usize) -> (Vec<Drawn>, Vec<(u32, (f32, f32))>, Vec<(u32, (f32, f32))>, Vec<Words>, Option<(f32, f32)>) {
        let v = &self.shown.view;
        let n = v.players();
        let mut cards = Vec::new();
        let rest = |face: Option<Card>, (at, lean, scale): ((f32, f32), f32, f32), lit: bool| Drawn { face, at, lift: 0.0, width: 1.0, alpha: 1.0, lit, scale, lean };
        let dealt = self.shown.resting_holes(now);
        for seat in 0..n.min(v.holes.len()) {
            let up = seat == viewer || v.up[seat];
            for i in 0..dealt.get(seat).copied().unwrap_or(0) as usize {
                let c = v.holes[seat][i];
                cards.push(rest(up.then_some(c), layout::hole(seat, viewer, n, i, up && seat != viewer), up && v.best.contains(&c)));
            }
        }
        for (i, c) in v.board.iter().enumerate() {
            cards.push(rest(Some(*c), (layout::board(i), 0.0, layout::BOARD), v.best.contains(c)));
        }
        let mut moving = Vec::new();
        for f in self.shown.flights(now, viewer) {
            match f {
                Flight::Card { card, from, to, t, lift, turn, fade, scale, lean } => {
                    let (face, width) = match turn {
                        Some(u) => (if u > 0.5 { card } else { None }, (1.0 - 2.0 * u).abs().max(0.03)),
                        None => (card, 1.0),
                    };
                    cards.push(Drawn { face, at: lerp(from, to, t), lift: 0.05 + lift * 0.6, width, alpha: fade, lit: false, scale, lean });
                }
                Flight::Chips { amount, from, to, t } => moving.push((amount, lerp(from, to, t))),
            }
        }
        let (pot_moving, bets_moving) = self.shown.moving_money(now);
        let mut chips = Vec::new();
        let mut words = Vec::new();
        if !bets_moving {
            for seat in 0..n {
                let bet = v.bets[seat];
                if bet > 0 {
                    let at = layout::bet(seat, viewer, n);
                    chips.push((bet, at));
                    words.push(Words { text: grouped(bet), at: layout::under(at), pot: false });
                }
            }
        }
        let pots = v.pots();
        if v.pot > 0 && !pot_moving {
            let mut line = format!("Pot {}", grouped(pots.first().copied().unwrap_or(v.pot)));
            match &pots[1.min(pots.len())..] {
                [] => {}
                [one] => line.push_str(&format!(" · Side pot {}", grouped(*one))),
                more => line.push_str(&format!(" · Side pots {}", more.iter().map(|p| grouped(*p)).collect::<Vec<_>>().join(", "))),
            }
            words.push(Words { text: line, at: layout::POT, pot: true });
        }
        let button = v.button.map(|b| layout::button(b, viewer, n));
        (cards, chips, moving, words, button)
    }

    fn card_texture(&self, face: Option<Card>) -> Option<egui::TextureId> {
        let art = self.art.as_ref()?;
        Some(match face {
            Some(c) => art.faces.get(&c.to_string())?.id(),
            None => art.back.id(),
        })
    }

    /// The table drawn flat: the felt, the board's places, the cards, the bets, the button.
    #[allow(clippy::too_many_arguments)]
    fn paint_flat(&self, ui: &Ui, table: Rect, unit: f32, cards: &[Drawn], chips: &[(u32, (f32, f32))], moving: &[(u32, (f32, f32))], button: Option<(f32, f32)>, alpha: f32) {
        let Some(art) = &self.art else { return };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = |a: f32| Color32::from_white_alpha((alpha * a * 255.0).round() as u8);
        let at = |p: (f32, f32)| table.min + vec2(p.0 * unit, p.1 * unit);
        ui.painter().image(art.table.id(), table, uv, tint(1.0));
        // The empty places of the board.
        for i in 0..5 {
            let r = Rect::from_center_size(at(layout::board(i)), vec2(CARD_W, CARD_H) * unit * layout::BOARD);
            ui.painter().rect_filled(r, unit * 0.06, Color32::from_white_alpha((alpha * 14.0) as u8));
        }
        for d in cards {
            let grow = 1.0 + d.lift * 0.18;
            let size = vec2(CARD_W * unit * d.width, CARD_H * unit) * grow * d.scale;
            let centre = at(d.at);
            let shadow = corners(centre + vec2(0.04, 0.07) * unit * (1.0 + d.lift * 4.0), size, d.lean);
            ui.painter().add(egui::Shape::convex_polygon(shadow.to_vec(), Color32::from_black_alpha((alpha * d.alpha * 70.0) as u8), Stroke::NONE));
            let four = corners(centre, size, d.lean);
            if let Some(id) = self.card_texture(d.face) {
                quad(ui, id, four, tint(d.alpha));
            }
            if d.lit {
                let ring = corners(centre, size + Vec2::splat(unit * 0.06 * d.scale.max(0.6)), d.lean);
                ui.painter().add(egui::Shape::closed_line(ring.to_vec(), Stroke::new((unit * 0.06).max(2.0), GOLD.gamma_multiply(alpha))));
            }
        }
        for &(amount, p) in chips.iter().chain(moving) {
            paint_chips(ui, art, at(p), unit, amount, alpha);
        }
        if let Some(b) = button {
            paint_button(ui, at(b), unit, alpha);
        }
    }

    /// A card's face (or back) laid over its slab in the 3D picture.
    fn paint_face_3d(&self, ui: &Ui, d: &Drawn, at: &dyn Fn(f32, f32, f32) -> Pos2) {
        if d.alpha <= 0.05 {
            return;
        }
        let Some(id) = self.card_texture(d.face) else { return };
        let (hw, hh) = (CARD_W * d.width * d.scale / 2.0, CARD_H * d.scale / 2.0);
        let h = d.lift * 0.9 + CARD_T + 0.002;
        let (x, y) = d.at;
        let (sin, cos) = d.lean.sin_cos();
        let turn = |dx: f32, dy: f32| at(x + dx * cos - dy * sin, y + dx * sin + dy * cos, h);
        let four = [turn(-hw, -hh), turn(hw, -hh), turn(hw, hh), turn(-hw, hh)];
        quad(ui, id, four, Color32::from_white_alpha((d.alpha * 255.0) as u8));
        if d.lit {
            ui.painter().add(egui::Shape::closed_line(four.to_vec(), Stroke::new(2.5, GOLD)));
        }
    }

    /// A seat's name tag by the rim, its middle at `centre`: a pill with the face, the name and
    /// the stack ("All-in" in gold); the one to act outlined gold; folded or out, dimmed, with
    /// "Folded" under it. An empty seat's tag is its Connect.
    fn paint_tag(&self, ui: &mut Ui, look: &Look, centre: Pos2, unit: f32, tag: &Tag) {
        let t = look.tokens;
        let size = vec2(TAG_W, TAG_H) * unit;
        let rect = Rect::from_center_size(centre, size);
        let fade = if tag.dim { 0.5 } else { 1.0 };
        let fill = mix(t.raised, t.bg, 0.1);
        if tag.to_act {
            ui.painter().rect_stroke(rect.expand(unit * 0.065), rect.height() / 2.0 + unit * 0.065, Stroke::new(2.0, gold(look)), egui::StrokeKind::Middle);
        }
        ui.painter().rect(rect, rect.height() / 2.0, fill.gamma_multiply(fade), Stroke::new(1.0, t.line.gamma_multiply(fade)), egui::StrokeKind::Inside);
        let face = rect.height() * 0.62;
        let face_rect = Rect::from_center_size(pos2(rect.left() + rect.height() / 2.0 + unit * 0.02, rect.center().y), Vec2::splat(face));
        if tag.empty {
            ui.painter().circle_filled(face_rect.center(), face / 2.0, mix(fill, t.accent, 0.25));
            Icon::new("plug").size(face * 0.62).paint(ui, Rect::from_center_size(face_rect.center(), Vec2::splat(face * 0.62)), t.text);
        } else {
            let avatar = if tag.person { Avatar::blob_of("the person") } else { Avatar::blob_of(&tag.name).here(tag.present) }.name(&tag.name).size(face).on(fill);
            let mut child = ui.new_child(UiBuilder::new().max_rect(face_rect));
            if tag.dim {
                child.set_opacity(0.5);
            }
            child.add(avatar);
        }
        let text_left = face_rect.right() + unit * 0.14;
        let room = rect.right() - text_left - rect.height() * 0.3;
        let name_size = (unit * 0.25).clamp(10.0, 15.0);
        let line_size = (unit * 0.23).clamp(9.5, 14.0);
        let mut bold = TextStyle::Label.font_id();
        bold.size = name_size;
        let ink = t.text.gamma_multiply(fade);
        let name = fit(ui, &tag.name, bold.clone(), room);
        let name_galley = ui.painter().layout_no_wrap(name, bold, ink);
        let mut small = TextStyle::Label.font_id();
        small.size = line_size;
        let line_ink = if tag.gold_line { gold(look) } else { t.muted }.gamma_multiply(fade);
        let line_galley = ui.painter().layout_no_wrap(tag.line.clone(), small, line_ink);
        let total = name_galley.size().y + line_galley.size().y - unit * 0.02;
        let top = rect.center().y - total / 2.0;
        ui.painter().galley(pos2(text_left, top), name_galley.clone(), ink);
        ui.painter().galley(pos2(text_left, top + name_galley.size().y - unit * 0.02), line_galley, line_ink);
        if let Some((words, gold)) = &tag.under {
            let mut font = TextStyle::Label.font_id();
            font.size = (unit * 0.24).clamp(10.0, 14.0);
            let centre = rect.center() + vec2(0.0, layout::BELOW_TAG * unit);
            // Light words on a dark ground, by night and by day.
            let colour = if *gold { GOLD } else { Color32::from_rgb(206, 212, 218) };
            let galley = ui.painter().layout_no_wrap(words.clone(), font, colour);
            // A soft dark ground keeps the words readable on the felt.
            let ground = Rect::from_center_size(centre, galley.size() + vec2(unit * 0.3, unit * 0.08));
            ui.painter().rect_filled(ground, ground.height() / 2.0, Color32::from_black_alpha(110));
            ui.painter().galley(centre - galley.size() / 2.0, galley, colour);
        }
        if tag.empty {
            // The whole tag opens the same Connect as the bar's: the message for a model, and the
            // command that connects Agon, once per computer.
            let hit = Rect::from_center_size(rect.center(), vec2(rect.width(), rect.height().max(28.0)));
            let response = ui.interact(hit, Id::unique(("agon-poker-connect", tag.seat)), Sense::click());
            let label = format!("Connect a model to seat {}", tag.seat + 1);
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &label));
            if response.hovered() {
                ui.painter().rect_stroke(rect, rect.height() / 2.0, Stroke::new(1.5, t.accent), egui::StrokeKind::Inside);
            }
            game_ui::connect_popover(&response, "poker", "Poker");
        }
    }

    // ---- the betting bar ----

    fn actions(&mut self, ui: &mut Ui, look: &Look, bar: Rect, state: &mut State, settled: bool) {
        let t = look.tokens;
        floating(ui, look, bar, 18.0, Role::Surface, 1.0);
        let inner = bar.shrink2(vec2(14.0, 10.0));
        let may = state.person_may_act() && settled;
        if !may {
            let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(inner.center(), vec2(inner.width(), 24.0))));
            let to_act = state.to_act();
            let (thinking, words) = if state.finished() || !settled {
                (false, self.shown.view.result.clone().unwrap_or_default())
            } else if let Some(seat) = to_act.filter(|s| *s != state.person) {
                let model = state.model_at(seat);
                if model.is_none_or(|m| !m.seated()) {
                    if state.players() == 2 {
                        (false, "Waiting for a model to sit down. Connect one and ask it to play poker.".to_owned())
                    } else {
                        (false, format!("Waiting for a model at seat {}: connect one from its tag.", seat + 1))
                    }
                } else {
                    (true, format!("{} is thinking", state.name_of(seat)))
                }
            } else if state.you.is_some() && to_act == Some(state.person) {
                (true, format!("{} is thinking for you", state.you_name()))
            } else if state.game.out.contains(&state.person) {
                (false, "You left the table: the models play on.".to_owned())
            } else {
                (false, String::new())
            };
            Row::new()
                .gap(Space::S8)
                .align(Align::Center)
                .add(Spacer::grow())
                .add(Egui::new(|ui| {
                    if thinking {
                        ui.add(Loader::new().size(16.0).label("Thinking"));
                    }
                }))
                .add(Text::new(&words).style(TextStyle::Label).colour(if thinking { t.muted } else { t.text }))
                .add(Spacer::grow())
                .show(&mut child);
            return;
        }

        let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
        let legal = state.game.legal();
        let hand = state.game.hand();
        let key = (hand.number, hand.actions.len());
        if key != self.raise_key {
            self.raise_key = key;
            self.raise_to = legal.raise.map_or(0.0, |r| r.0 as f32);
        }
        let me = state.person;
        let high = hand.bets.iter().copied().max().unwrap_or(0);
        let to_call = high - hand.bets[me];
        let pot = hand.total_pot();
        let chosen_cell: Cell<Option<Action>> = Cell::new(None);
        let raise_cell = Cell::new(self.raise_to);
        let (chosen, raise) = (&chosen_cell, &raise_cell);
        let range = legal.raise;
        let clamp = move |n: u32| range.map_or(n, |(lo, hi)| n.clamp(lo, hi));
        let presets: Vec<(&str, u32)> = match range {
            Some((lo, hi)) if lo < hi => vec![("Min", lo), ("½ pot", clamp(high + (pot + to_call) / 2)), ("Pot", clamp(high + pot + to_call)), ("All-in", hi)],
            _ => Vec::new(),
        };
        let raise_label = move |n: u32| match range {
            Some((_, hi)) if n >= hi => format!("All-in {hi}"),
            _ if legal.is_bet => format!("Bet {n}"),
            _ => format!("Raise to {n}"),
        };
        let mut row = Row::new().gap(Space::S8).align(Align::Center);
        if legal.fold {
            row = row.add(Egui::new(move |ui| {
                if ui.add(Button::secondary("Fold").size(ControlSize::Medium)).clicked() {
                    chosen.set(Some(Action::Fold));
                }
            }));
        }
        row = row.add(Egui::new(move |ui| {
            let (label, action) = match legal.call {
                Some(cost) => (format!("Call {cost}"), Action::Call),
                None => ("Check".to_owned(), Action::Check),
            };
            if ui.add(Button::secondary(&label).size(ControlSize::Medium)).clicked() {
                chosen.set(Some(action));
            }
        }));
        if let Some((lo, hi)) = range {
            if lo < hi {
                row = row.add(Spacer::fixed(Space::S8)).add(Egui::new(move |ui| {
                    let mut value = raise.get();
                    let step = if hi - lo >= 400 { 10.0 } else { 5.0 };
                    ui.add(Slider::new(&mut value, lo as f32..=hi as f32).step(step).length(170.0).label("Amount"));
                    raise.set(value);
                }));
                for (name, amount) in presets.clone() {
                    row = row.add(Egui::new(move |ui| {
                        let response = ui.add(Button::quiet(name).size(ControlSize::Small));
                        if response.clicked() {
                            raise.set(amount as f32);
                        }
                    }));
                }
            }
            row = row.add(Spacer::grow()).add(Egui::new(move |ui| {
                let amount = clamp(raise.get().round() as u32);
                if ui.add(Button::new(&raise_label(amount)).icon("coins").size(ControlSize::Medium).min_width(132.0)).clicked() {
                    chosen.set(Some(Action::To(amount)));
                }
            }));
        } else {
            row = row.add(Spacer::grow());
        }
        row.show(&mut child);
        // Keys: F folds, C checks or calls, R bets or raises the amount chosen.
        ui.input(|i| {
            if i.key_pressed(egui::Key::F) && legal.fold {
                chosen.set(Some(Action::Fold));
            } else if i.key_pressed(egui::Key::C) {
                chosen.set(Some(if legal.call.is_some() { Action::Call } else { Action::Check }));
            } else if i.key_pressed(egui::Key::R) && range.is_some() {
                chosen.set(Some(Action::To(clamp(raise.get().round() as u32))));
            }
        });
        self.raise_to = raise_cell.get();
        if let Some(action) = chosen_cell.get() {
            state.person_acts(action);
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let hands = state.game.history.len() + 1;
        let every_chip = format!("Every chip, in {hands} hand{}", if hands == 1 { "" } else { "s" });
        let resigned = state.game.resigned.filter(|r| state.game.out.last() == Some(r));
        let (title, line, icon) = match state.game.winner {
            Some(w) if w == state.person => (
                "You win the match".to_owned(),
                match resigned {
                    Some(r) => format!("{} resigned", state.name_of(r)),
                    None => every_chip,
                },
                "trophy",
            ),
            Some(w) => (
                format!("{} wins the match", state.name_of(w)),
                match resigned {
                    Some(r) if r == state.person => "You resigned".to_owned(),
                    Some(r) => format!("{} resigned", state.name_of(r)),
                    None => every_chip,
                },
                "trophy",
            ),
            None => ("Stopped".to_owned(), "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-poker-result"), Sense::click());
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
                        if ui.add(Button::quiet("Look at the table").size(ControlSize::Medium)).clicked() {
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
            let nanos = game_luck::fresh_seed();
            let (person, players, settings) = (state.person, state.players(), state.game.settings);
            state.new_match(person, players, settings, nanos);
        }
    }

    // ---- the panel ----

    /// Everyone at the table from the button, the one to act outlined gold, each with its state
    /// and stack; then, behind the eye, the reason the last model gave.
    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, mix(t.bg, t.surface, 0.25));
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink2(vec2(12.0, 12.0));
        let v = &self.shown.view;
        let n = v.players().min(state.players());
        let settled = self.shown.is_idle();
        let to_act = if settled { state.to_act() } else { None };
        let button = v.button.unwrap_or(0);

        // The title and the eye.
        let title = Rect::from_min_size(inner.min, vec2(inner.width(), 32.0));
        let mut font = TextStyle::Label.font_id();
        font.size = 12.0;
        ui.painter().text(pos2(title.left() + 6.0, title.center().y), egui::Align2::LEFT_CENTER, "At the table, from the button", font, t.muted);
        let eye = Rect::from_center_size(pos2(title.right() - 16.0, title.center().y), Vec2::splat(32.0));
        let reveal_now = self.reveal;
        let response = ui.put(
            eye,
            IconButton::new("eye", "Hide the models' reasons")
                .morph("eye", "Show the models' reasons", !reveal_now)
                .to_variant(benthic::icon::Variant::Slashed)
                .role(ButtonRole::Quiet)
                .size(ControlSize::Small),
        );
        if response.clicked() {
            self.reveal = !reveal_now;
        }

        let mut y = title.bottom() + 8.0;
        for seat in (0..n).map(|k| (button + k) % n) {
            let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), ROW));
            y += ROW + ROW_GAP;
            let person = seat == state.person;
            let model = state.model_at(seat);
            let empty = !person && model.is_none_or(|m| !m.seated());
            let out = v.out.get(seat).copied().unwrap_or(false);
            let folded = v.folded.get(seat).copied().unwrap_or(false) && !out;
            let acting = to_act == Some(seat);
            let all_in = v.all_in(seat) && !out && !v.over;
            let said = v.said.get(seat).cloned().flatten();
            let mut what = if state.game.winner == Some(seat) && v.over {
                "Winner".to_owned()
            } else if out {
                "Out".to_owned()
            } else if folded {
                "Folded".to_owned()
            } else if all_in {
                "All-in".to_owned()
            } else if acting && empty {
                "Waiting for a model".to_owned()
            } else if acting {
                "To act".to_owned()
            } else if let Some(said) = said {
                capital(&past(&said))
            } else if empty {
                "No model yet".to_owned()
            } else {
                "Waiting".to_owned()
            };
            if seat == button && !out {
                what = format!("Button · {}", lower(&what));
            }
            let stack = if all_in { format!("All-in {}", grouped(v.gathered[seat] + v.bets[seat])) } else { grouped(v.stacks.get(seat).copied().unwrap_or(0)) };
            let fill = surface(ui, look, row, 11.0, Role::Surface, 0.25).fill;
            if acting {
                ui.painter().rect_stroke(row, 11.0, Stroke::new(1.5, gold(look)), egui::StrokeKind::Inside);
            }
            let face = Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), Vec2::splat(26.0));
            let name = if person { "You".to_owned() } else if empty { format!("Seat {}", seat + 1) } else { state.name_of(seat) };
            if empty {
                ui.painter().circle_filled(face.center(), 13.0, mix(fill, t.accent, 0.25));
                Icon::new("plug").size(15.0).paint(ui, Rect::from_center_size(face.center(), Vec2::splat(15.0)), t.text);
            } else {
                let avatar = if person { Avatar::blob_of("the person") } else { Avatar::blob_of(&name).here(model.is_some_and(|m| m.present())) };
                ui.put(face, avatar.name(&name).size(26.0).on(fill));
            }
            let mut bold = TextStyle::Label.font_id();
            bold.size = 13.0;
            let mut small = TextStyle::Label.font_id();
            small.size = 11.5;
            let stack_w = ui.painter().layout_no_wrap(stack.clone(), bold.clone(), t.text).size().x;
            let room = row.right() - 14.0 - stack_w - 12.0 - (face.right() + 10.0);
            let shown_name = fit(ui, &name, bold.clone(), room);
            ui.painter().text(pos2(face.right() + 10.0, row.center().y - 1.0), egui::Align2::LEFT_BOTTOM, shown_name, bold.clone(), t.text);
            let what_ink = if acting { gold(look) } else { t.muted };
            let shown_what = fit(ui, &what, small.clone(), room);
            ui.painter().text(pos2(face.right() + 10.0, row.center().y + 2.0), egui::Align2::LEFT_TOP, shown_what, small, what_ink);
            ui.painter().text(pos2(row.right() - 14.0, row.center().y), egui::Align2::RIGHT_CENTER, stack, bold, t.text);
            if folded || out {
                // Dimmed: the panel's ground laid half over the row.
                ui.painter().rect_filled(row.expand(1.0), 11.0, mix(t.bg, t.surface, 0.25).gamma_multiply(0.45));
            }
        }
        // The hand, its blinds and when they go up: one quiet line under the seats.
        let number = v.hand.max(1);
        let (small, big) = state.game.blinds(number);
        let every = state.game.settings.double_every;
        let mut hand_line = format!("{n} players · hand {number} · blinds {} / {}", grouped(small), grouped(big));
        if every > 0 {
            hand_line.push_str(&format!(" · up after hand {}", number.div_ceil(every) * every));
        }
        let mut caption = TextStyle::Label.font_id();
        caption.size = 11.5;
        ui.painter().text(pos2(inner.left() + 6.0, y + 4.0), egui::Align2::LEFT_TOP, fit(ui, &hand_line, caption.clone(), inner.width() - 12.0), caption, t.muted);
        y += 30.0;
        if reveal_now {
            let area = Rect::from_min_max(pos2(inner.left(), y), pos2(inner.right(), (y + 96.0).min(inner.bottom())));
            if area.height() > 40.0 {
                surface(ui, look, area, 12.0, Role::Well, 0.0);
                let words = match state.last_reason() {
                    Some((seat, reason)) => format!("{}: {reason}", state.name_of(seat)),
                    None => "No reason given yet.".to_owned(),
                };
                let galley = ui.painter().layout(words.clone(), TextStyle::Caption.font_id(), t.text, area.width() - 20.0);
                let clip = ui.painter().with_clip_rect(area.shrink2(vec2(10.0, 8.0)));
                clip.galley(area.min + vec2(10.0, 8.0), galley, t.text);
                let response = ui.interact(area, Id::unique("agon-poker-reason"), Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, &words));
            }
        }
    }
}

/// What a seat did, as the panel says it: "call 40" becomes "called 40".
fn past(said: &str) -> String {
    let (word, rest) = said.split_once(' ').unwrap_or((said, ""));
    let word = match word {
        "call" => "called",
        "check" => "checked",
        "bet" => "bet",
        "raise" => "raised",
        "fold" => "folded",
        other => other,
    };
    if rest.is_empty() { word.to_owned() } else { format!("{word} {rest}") }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + chars.as_str())
}

fn lower(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |f| f.to_lowercase().collect::<String>() + chars.as_str())
}

/// Words cut with "…" to fit `width`.
fn fit(ui: &Ui, text: &str, font: FontId, width: f32) -> String {
    let wide = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x;
    if wide(text) <= width {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let cut: String = chars.iter().collect::<String>() + "…";
        if wide(&cut) <= width {
            return cut;
        }
    }
    "…".to_owned()
}

/// Chips for an amount in piles, their middle at `centre`.
fn paint_chips(ui: &Ui, art: &Art, centre: Pos2, unit: f32, amount: u32, alpha: f32) {
    let piles = game_cards::piles(amount, 6);
    let n = piles.len() as f32;
    let size = CHIP * unit;
    for (i, (value, count)) in piles.iter().enumerate() {
        let Some((_, texture)) = art.chips.iter().find(|(v, _)| v == value) else { continue };
        let x = centre.x + (i as f32 - (n - 1.0) / 2.0) * size * 0.98;
        // A soft shadow under the pile.
        ui.painter().circle_filled(pos2(x + size * 0.06, centre.y + size * 0.1), size * 0.5, Color32::from_black_alpha((alpha * 60.0) as u8));
        for k in 0..*count {
            let y = centre.y - k as f32 * size * 0.09;
            ui.painter().image(
                texture.id(),
                Rect::from_center_size(pos2(x, y), Vec2::splat(size)),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::from_white_alpha((alpha * 255.0) as u8),
            );
        }
    }
}

/// The dealer button.
fn paint_button(ui: &Ui, centre: Pos2, unit: f32, alpha: f32) {
    let r = unit * 0.25;
    let a = |v: f32| (v * alpha) as u8;
    ui.painter().circle_filled(centre + vec2(r * 0.12, r * 0.2), r, Color32::from_black_alpha(a(70.0)));
    ui.painter().circle(
        centre,
        r,
        Color32::from_rgba_unmultiplied(250, 246, 234, a(255.0)),
        Stroke::new((r * 0.1).max(1.0), Color32::from_rgba_unmultiplied(70, 60, 40, a(255.0))),
    );
    ui.painter().text(centre, egui::Align2::CENTER_CENTER, "D", FontId::proportional(r * 1.15), Color32::from_rgba_unmultiplied(40, 34, 28, a(255.0)));
}

/// An amount on a dark pill, or the pot line under the board in warm cream.
fn paint_words(ui: &Ui, centre: Pos2, unit: f32, words: &Words) {
    let size = if words.pot { (unit * 0.25).clamp(10.5, 16.0) } else { (unit * 0.24).clamp(10.0, 15.0) };
    let (fill, ink) = if words.pot {
        (Color32::from_rgba_unmultiplied(10, 20, 16, 192), Color32::from_rgb(244, 231, 195))
    } else {
        (Color32::from_rgba_unmultiplied(10, 20, 16, 178), Color32::from_rgb(250, 246, 234))
    };
    let mut font = TextStyle::Label.font_id();
    font.size = size;
    let galley = ui.painter().layout_no_wrap(words.text.clone(), font, ink);
    let size_of = galley.size() + vec2(size * if words.pot { 1.8 } else { 1.1 }, size * 0.5);
    let pill = Rect::from_center_size(centre, size_of);
    ui.painter().rect_filled(pill, pill.height() / 2.0, fill);
    ui.painter().galley(pill.center() - galley.size() / 2.0, galley, ink);
}

/// A suit from the deck as a small mark in the text colour: the poker sign where an icon goes.
fn suit_mark(ui: &mut Ui, suit: char, size: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "poker"));
    let Some(pixmap) = game_cards::mark(suit) else { return };
    let id = Id::unique(("agon-suit-mark", suit));
    let texture = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let handle = texture(ui, &format!("agon-suit-{suit}"), pixmap);
        ui.ctx().data_mut(|d| d.insert_temp(id, handle.clone()));
        handle
    });
    let ink = benthic::look(ui).tokens.text;
    ui.painter().image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ink);
}

fn resign_id() -> Id {
    Id::unique("agon-poker-resign")
}
