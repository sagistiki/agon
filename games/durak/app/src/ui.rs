//! The durak screen: the bar across the top, the felt table (flat or in 3D) with a bar of
//! words and buttons under it, and beside it the players and the trump. At two players the
//! other's hand lies across the table, as ever. At three or four (look A, around the table)
//! each opponent sits at their own side with a name tag, a soft gold arrow shows where the
//! attack goes, and the place beside the attack is marked while the person may pass it on.
//! Every card has a place (a hand, the bout, the talon, the discard pile) and glides there,
//! turning over when it is shown; the person plays by clicking cards.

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
use durak_core::{Card, Move, TableHappening, TableOutcome, Variant};
use egui::{Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_3d::camera::TOP;
use game_3d::{Camera, Renderer};
use game_cards::set3d::{self, CARD_H, CARD_T, CARD_W, CardTable, Lying, REACH_X, REACH_Z, TALLEST};
use game_motion::slow;
use game_sound::{Sound, Sounds};

use crate::layout::{self, Felt, HEIGHT, Place, Seat, WIDTH};
use crate::motion::{Cue, Shown};
use crate::session::{Event, PERSON, Session, State};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
const ACTIONS: f32 = 60.0;
const ANGLED: f32 = 0.9;
const GOLD: Color32 = Color32::from_rgb(240, 200, 96);
/// The name tags on the felt: dark in day and night, as the counts are.
const TAG: Color32 = Color32::from_rgb(29, 35, 40);
const TAG_INK: Color32 = Color32::from_rgb(232, 237, 241);
const TAG_COUNT: Color32 = Color32::from_rgb(43, 51, 58);
const TAG_MUTED: Color32 = Color32::from_rgb(214, 226, 218);

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: CardTable,
    texture: Option<egui::TextureId>,
}

struct Art {
    faces: HashMap<String, egui::TextureHandle>,
    back: egui::TextureHandle,
    table: egui::TextureHandle,
    marks: HashMap<char, egui::TextureHandle>,
}

/// Where a card is drawn now, and how far it has turned over (0 back, 1 face).
#[derive(Clone, Copy, Debug)]
struct Anim {
    x: f32,
    y: f32,
    turn: f32,
    size: f32,
    face: f32,
    lift: f32,
}

/// Where a card belongs now.
#[derive(Clone, Copy, Debug)]
struct Target {
    place: Place,
    up: bool,
    layer: i32,
    /// The person's card that may be played now, or a card picked.
    mark: Mark,
    mine: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    None,
    Playable,
    Picked,
    /// An unbeaten card on the table that the picked card beats.
    Target,
}

/// A card to draw.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    face: Option<Card>,
    place: Place,
    width: f32,
    lift: f32,
    mark: Mark,
}

/// A piece of a line of words: words, or a card written short with its suit's mark ("7♣").
enum Part {
    Words(String),
    Card(Card),
}

/// An opponent's name tag, as it is shown.
struct TagShown {
    seat: usize,
    name: String,
    count: usize,
    taken: bool,
    words: String,
    /// The icon before the word, for a role (attacks, defends, takes).
    icon: Option<&'static str>,
    gold: bool,
}

pub struct DurakUi {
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
    anims: HashMap<Card, Anim>,
    snap: bool,
    picked: Option<Card>,
    next_variant: Variant,
    next_players: usize,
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

fn suit_letter(card: Card) -> char {
    card.suit.letter()
}

/// A card for the person to read: "the 6 of spades", "the queen of hearts".
fn pretty(card: Card) -> String {
    let rank = match card.rank {
        11 => "jack".to_owned(),
        12 => "queen".to_owned(),
        13 => "king".to_owned(),
        14 => "ace".to_owned(),
        r => r.to_string(),
    };
    format!("the {rank} of {}", card.suit.name())
}

/// A card's rank written short, as on its corner: "7", "10", "Q".
fn rank_short(card: Card) -> String {
    match card.rank {
        11 => "J".to_owned(),
        12 => "Q".to_owned(),
        13 => "K".to_owned(),
        14 => "A".to_owned(),
        r => r.to_string(),
    }
}

/// "a", "b and c", "a, b and c".
fn and_list<T: Clone>(items: &[T], sep: impl Fn() -> T, and: impl Fn() -> T) -> Vec<T> {
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(if i + 1 == items.len() { and() } else { sep() });
        }
        out.push(item.clone());
    }
    out
}

/// The corners of a card at a place, in table units: top-left, top-right, bottom-right, bottom-left.
fn corners(place: Place, width: f32, grow: f32) -> [(f32, f32); 4] {
    let (hw, hh) = (CARD_W * place.size * width * grow / 2.0, CARD_H * place.size * grow / 2.0);
    let (s, c) = place.turn.sin_cos();
    let at = |dx: f32, dy: f32| (place.x + dx * c - dy * s, place.y + dx * s + dy * c);
    [at(-hw, -hh), at(hw, -hh), at(hw, hh), at(-hw, hh)]
}

/// A textured quad (or a solid one with no texture) through four screen points.
fn quad(ui: &Ui, texture: Option<egui::TextureId>, points: [Pos2; 4], colour: Color32) {
    let mut mesh = match texture {
        Some(id) => egui::Mesh::with_texture(id),
        None => egui::Mesh::default(),
    };
    let uvs = [pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)];
    for (pos, uv) in points.iter().zip(uvs) {
        let uv = if texture.is_some() { uv } else { egui::epaint::WHITE_UV };
        mesh.vertices.push(egui::epaint::Vertex { pos: *pos, uv, color: colour });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// The table's rectangle in the work area, and how many points a table unit takes.
pub fn table_rect(work: Rect) -> (Rect, f32) {
    let room = Rect::from_min_max(work.min + vec2(24.0, 18.0), pos2(work.right() - 24.0, work.bottom() - ACTIONS - 30.0));
    let unit = (room.width() / WIDTH).min(room.height() / HEIGHT).max(8.0);
    (Rect::from_center_size(room.center(), vec2(WIDTH * unit, HEIGHT * unit)), unit)
}

/// The work area of a window of `size`: below the bar, left of the panel when there is one.
pub fn work_rect(size: Vec2) -> Rect {
    let panel = if size.x >= 820.0 { PANEL } else { 0.0 };
    Rect::from_min_max(pos2(0.0, BAR), pos2(size.x - panel, size.y))
}

/// Whether the person may pass the attack now: they defend, and a card of theirs may be laid
/// beside it.
pub fn pass_offered(state: &State) -> bool {
    let g = &state.game;
    state.person_may_move() && g.defender == PERSON && !g.table.is_empty() && !g.transfers().is_empty()
}

impl DurakUi {
    pub fn new(session: Session, sounds: Sounds) -> DurakUi {
        DurakUi {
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
            picked: None,
            next_variant: Variant::ThrowIn,
            next_players: 2,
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
        let set = CardTable::new(&mut renderer);
        self.view3d = Some(View3d { gpu, renderer, set, texture: None });
    }

    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    /// The card picked to choose what it beats or where it goes, if any.
    pub fn picked(&self) -> Option<Card> {
        self.picked
    }

    fn ensure_art(&mut self, ui: &Ui) {
        if self.art.is_some() {
            return;
        }
        let mut faces = HashMap::new();
        for s in ['s', 'h', 'd', 'c'] {
            for r in "6789TJQKA".chars() {
                let name = format!("{r}{s}");
                if let Some(p) = game_cards::face(&name) {
                    faces.insert(name.clone(), texture(ui, &format!("agon-durak-{name}"), p));
                }
            }
        }
        let marks = ['s', 'h', 'd', 'c']
            .into_iter()
            .filter_map(|s| game_cards::mark(s).map(|p| (s, texture(ui, &format!("agon-durak-mark-{s}"), p))))
            .collect();
        self.art = Some(Art {
            faces,
            back: texture(ui, "agon-durak-back", game_cards::back()),
            table: texture(ui, "agon-durak-table", game_cards::table()),
            marks,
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
            self.shown.catch_up(&state.game);
            self.snap = true;
            self.next_players = state.players();
            self.next_variant = state.game.variant;
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        for cue in self.shown.advance(now) {
            match cue {
                Cue::Shuffle => self.sounds.play(Sound::Shuffle),
                Cue::Slide => self.sounds.play(Sound::CardSlide),
                Cue::Place => self.sounds.play(Sound::CardPlace),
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
        if !state.person_may_move() {
            self.picked = None;
        }

        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let panel_width = if body.width() >= 820.0 { PANEL } else { 0.0 };
        let work = Rect::from_min_max(body.min, pos2(body.right() - panel_width, body.bottom()));
        let panel = Rect::from_min_max(pos2(body.right() - panel_width, body.top()), body.max);

        self.work(ui, &look, work, &mut state);
        if state.you.is_some() {
            game_ui::playing_for_you(ui, work, &state.you_name());
        }
        if panel_width > 0.0 {
            if state.players() == 2 {
                self.panel(ui, &look, panel, &mut state);
            } else {
                self.table_panel(ui, &look, panel, &mut state);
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

    /// What each seat is called on the screen: "You", then the models' names.
    fn names(state: &State) -> Vec<String> {
        (0..state.players()).map(|s| if s == PERSON { "You".to_owned() } else { state.model_name_at(s - 1) }).collect()
    }

    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        let names = Self::names(state);
        for event in events {
            match event {
                Event::Table { happening, .. } => {
                    if matches!(happening, TableHappening::Over(_)) {
                        self.end_waits = true;
                        self.result_closed = false;
                    }
                    self.shown.hear(&happening, &state.game, PERSON, &names, Self::pace(look));
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started => {
                    self.result_closed = false;
                    self.end_waits = false;
                    self.picked = None;
                    self.shown.restart(state.players());
                    self.anims.clear();
                    self.sounds.play(Sound::Start);
                }
                Event::Stopped => {
                    self.result_closed = false;
                    self.end_waits = true;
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
        let narrow = bar.width() < game_ui::NARROW;
        let n = state.players();
        // The seat across from the person: Connect while empty, the model's pill with an ✕ once
        // taken. At three or four, the models at the table together, their seats on the felt.
        let against: Option<String> = if n == 2 {
            state.client.is_some().then(|| state.model_name())
        } else {
            let seated: Vec<String> = (0..state.models.len()).filter(|k| state.models[*k].client.is_some()).map(|k| state.model_name_at(k)).collect();
            (!seated.is_empty()).then(|| and_list(&seated, || ", ".to_owned(), || " and ".to_owned()).concat())
        };
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let has_moves = !state.game.moves.is_empty();
        let caption = (n > 2 && !narrow).then(|| {
            format!("{n} players · {}", if state.game.variant == Variant::Transfer { "passing on" } else { "throw-in" })
        });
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
        let mut next_variant = self.next_variant;
        let mut next_players = self.next_players;
        let club = self.art.as_ref().and_then(|a| a.marks.get(&'c')).map(egui::TextureHandle::id);

        let mut toolbar = Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home
                    && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked()
                {
                    home = true;
                }
            }))
            .add(Egui::new(|ui| mark(ui, club, 18.0, benthic::look(ui).tokens.text)))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Durak").style(TextStyle::Label));
        if let Some(caption) = &caption {
            let muted = benthic::look(ui).tokens.muted;
            toolbar = toolbar.add(Spacer::fixed(Space::S8)).add(Text::new(caption).style(TextStyle::Caption).colour(muted));
        }
        toolbar
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                // At three or four the names are on the felt: the seats here keep to their faces.
                game_ui::seats(ui, "durak", "Durak", against.as_deref(), Some(you.as_deref()), narrow || n > 2);
            }))
            .add(Spacer::grow())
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
                let response = ui.add(
                    IconButton::new("moon", "Switch to day").morph("sun", "Switch to night", day).role(ButtonRole::Quiet).size(ControlSize::Small),
                );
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
                        .add(Text::new("Players").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_players).item(2, "2").item(3, "3").item(4, "4"))
                        .add(Text::new("Way of playing").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_variant).item(Variant::ThrowIn, "Throw-in").item(Variant::Transfer, "Passing"))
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
        self.next_variant = next_variant;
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
            state.new_game(self.next_players, self.next_variant, game_luck::fresh_seed());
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
        let line = if state.players() == 2 { format!("{} wins the game.", state.model_name()) } else { "You are the fool, and the game ends for everyone.".to_owned() };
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
            state.resign(PERSON);
        }
    }

    // ---- the table ----

    /// Whether the place beside the attack is marked now: the person may pass it on, and the
    /// table shows the game as it is.
    fn pass_on(&self, state: &State, settled: bool) -> bool {
        settled && state.players() > 2 && pass_offered(state)
    }

    /// Where every card belongs now, seen from the person's seat.
    fn targets(&self, state: &State, hovered: Option<Card>, settled: bool) -> HashMap<Card, Target> {
        let v = &self.shown.view;
        let n = v.players();
        let felt = Felt::of(n);
        let mut out = HashMap::new();
        let my_turn = settled && state.person_may_move();
        let g = &state.game;
        let playable: Vec<Card> = if my_turn {
            g.legal()
                .iter()
                .filter_map(|m| match m {
                    Move::Attack(c) | Move::Transfer(c) => Some(*c),
                    Move::Beat { with, .. } => Some(*with),
                    _ => None,
                })
                .collect()
        } else {
            Vec::new()
        };
        for (k, c) in v.discard.iter().enumerate() {
            out.insert(*c, Target { place: felt.discard(k), up: false, layer: 0, mark: Mark::None, mine: false });
        }
        if let (Some(t), true) = (v.trump, v.trump_under) {
            out.insert(t, Target { place: felt.trump(), up: true, layer: 1, mark: Mark::None, mine: false });
        }
        let targets_of_pick: Vec<Card> = match self.picked {
            Some(p) if my_turn => g.table.iter().filter(|(a, b)| b.is_none() && g.beats(p, *a)).map(|(a, _)| *a).collect(),
            _ => Vec::new(),
        };
        // While the person may pass, the bout makes room for the place beside it.
        let slots = v.table.len() + usize::from(self.pass_on(state, settled));
        for (i, (a, b)) in v.table.iter().enumerate() {
            let mark = if targets_of_pick.contains(a) { Mark::Target } else { Mark::None };
            out.insert(*a, Target { place: felt.bout(i, slots, false), up: true, layer: 3, mark, mine: false });
            if let Some(b) = b {
                out.insert(*b, Target { place: felt.bout(i, slots, true), up: true, layer: 4, mark: Mark::None, mine: false });
            }
        }
        for (seat, hand) in v.hands.iter().enumerate() {
            let mine = seat == PERSON;
            let side = Seat::of(seat, PERSON, n);
            for (i, c) in hand.iter().enumerate() {
                let mut place = felt.hand(side, i, hand.len());
                let mut mark = Mark::None;
                if mine && playable.contains(c) {
                    mark = Mark::Playable;
                    if hovered == Some(*c) {
                        place.y -= 0.28;
                    }
                }
                if mine && self.picked == Some(*c) {
                    mark = Mark::Picked;
                    place.y -= 0.42;
                }
                out.insert(*c, Target { place, up: mine || v.over, layer: 10 + i as i32, mark, mine });
            }
        }
        out
    }

    /// Moves every card toward its place; returns whether anything is still moving.
    fn ease(&mut self, targets: &HashMap<Card, Target>, dt: f32) -> bool {
        self.anims.retain(|c, _| targets.contains_key(c));
        let k = 1.0 - (-dt * 15.0).exp();
        let kf = 1.0 - (-dt * 13.0).exp();
        let talon = Felt::of(self.shown.view.players()).talon();
        let mut moving = false;
        for (card, t) in targets {
            let face_goal = if t.up { 1.0 } else { 0.0 };
            let a = self.anims.entry(*card).or_insert(if self.snap {
                Anim { x: t.place.x, y: t.place.y, turn: t.place.turn, size: t.place.size, face: face_goal, lift: 0.0 }
            } else {
                // A card seen for the first time comes off the talon, face down.
                Anim { x: talon.x, y: talon.y, turn: 0.0, size: talon.size, face: 0.0, lift: 0.0 }
            });
            let (dx, dy) = (t.place.x - a.x, t.place.y - a.y);
            let dist = (dx * dx + dy * dy).sqrt();
            a.x += dx * k;
            a.y += dy * k;
            a.turn += (t.place.turn - a.turn) * k;
            a.size += (t.place.size - a.size) * k;
            a.face += (face_goal - a.face) * kf;
            a.lift = (dist * 0.18).min(0.35);
            if dist > 0.004 || (a.face - face_goal).abs() > 0.004 || (a.turn - t.place.turn).abs() > 0.002 || (a.size - t.place.size).abs() > 0.003 {
                moving = true;
            } else {
                a.x = t.place.x;
                a.y = t.place.y;
                a.turn = t.place.turn;
                a.size = t.place.size;
                a.face = face_goal;
                a.lift = 0.0;
            }
        }
        self.snap = false;
        moving
    }

    /// The cards to draw, bottom first: the talon's backs, then every card at its place now.
    fn drawn(&self, targets: &HashMap<Card, Target>) -> Vec<Drawn> {
        let v = &self.shown.view;
        let talon = Felt::of(v.players()).talon();
        let mut out = Vec::new();
        let backs = v.talon.saturating_sub(usize::from(v.trump_under));
        let mut list: Vec<(&Card, &Anim, &Target)> = self.anims.iter().filter_map(|(c, a)| targets.get(c).map(|t| (c, a, t))).collect();
        // Moving cards above all, then by layer.
        list.sort_by_key(|(_, a, t)| (a.lift > 0.02, t.layer));
        let (low, high): (Vec<_>, Vec<_>) = list.into_iter().partition(|(_, a, t)| t.layer <= 1 && a.lift <= 0.02);
        for (c, a, t) in low {
            out.push(self.drawn_card(*c, a, t));
        }
        for k in 0..backs.min(6) {
            let d = k as f32 * 0.03;
            out.push(Drawn {
                face: None,
                place: Place { x: talon.x - d, y: talon.y - d, turn: 0.0, size: talon.size },
                width: 1.0,
                lift: k as f32 * 0.012,
                mark: Mark::None,
            });
        }
        for (c, a, t) in high {
            out.push(self.drawn_card(*c, a, t));
        }
        out
    }

    fn drawn_card(&self, card: Card, a: &Anim, t: &Target) -> Drawn {
        Drawn {
            face: (a.face > 0.5).then_some(card),
            place: Place { x: a.x, y: a.y, turn: a.turn, size: a.size },
            width: (1.0 - 2.0 * a.face).abs().max(0.03),
            lift: a.lift,
            mark: t.mark,
        }
    }

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(work, 0.0, mix(mix(t.bg, Color32::BLACK, 0.035), mix(t.bg, Color32::BLACK, 0.22), look.night));
        let (table, unit) = table_rect(work);
        let actions = Rect::from_center_size(pos2(work.center().x, table.bottom() + 12.0 + ACTIONS / 2.0), vec2((work.width() - 32.0).min(880.0), ACTIONS));
        let settled = self.shown.is_idle();
        let result = (state.finished() && !self.result_closed && settled).then(|| Rect::from_center_size(table.center(), vec2(320.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui.ctx().animate_value_with_time(Id::unique("agon-durak-depth"), goal, fade).clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let response = ui.interact(table.expand(12.0), Id::unique("agon-durak-table"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The durak table"));

        let ease = depth * depth * (3.0 - 2.0 * depth);
        let camera = (depth > 0.004 && self.view3d.is_some()).then(|| {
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
            camera
        });
        // From the screen to the table and back.
        let to_table = |p: Pos2| -> Option<(f32, f32)> {
            match camera {
                Some(cam) => {
                    let hit = cam.pick((p.x - work.left()) / work.width(), (p.y - work.top()) / work.height(), 0.0)?;
                    Some(set3d::field(hit))
                }
                None => Some(((p.x - table.left()) / unit, (p.y - table.top()) / unit)),
            }
        };
        let to_screen = |x: f32, y: f32, h: f32| -> Pos2 {
            match camera {
                Some(cam) => {
                    let (px, py) = cam.project(set3d::world(x, y, h));
                    pos2(work.left() + px * work.width(), work.top() + py * work.height())
                }
                None => table.min + vec2(x * unit, y * unit),
            }
        };

        // The card under the pointer: the person's own, or an unbeaten one on the table.
        let pointer = response.hover_pos().and_then(to_table);
        let under = |anims: &HashMap<Card, Anim>, targets: &HashMap<Card, Target>, at: (f32, f32)| -> Option<Card> {
            let mut best: Option<(i32, Card)> = None;
            for (c, a) in anims {
                let Some(t) = targets.get(c) else { continue };
                let pickable = t.mine || (t.layer == 3 && state.game.table.iter().any(|(x, b)| x == c && b.is_none()));
                if pickable && layout::on_card(Place { x: a.x, y: a.y, turn: a.turn, size: a.size }, at.0, at.1) && best.is_none_or(|(l, _)| t.layer > l) {
                    best = Some((t.layer, *c));
                }
            }
            best.map(|(_, c)| c)
        };
        let first_targets = self.targets(state, None, settled);
        let hovered = pointer.and_then(|p| under(&self.anims, &first_targets, p));
        let targets = self.targets(state, hovered, settled);
        let dt = ui.input(|i| i.stable_dt).clamp(0.0, 0.05);
        if self.ease(&targets, dt) {
            ui.ctx().request_repaint();
        }
        let cards = self.drawn(&targets);

        if let Some(cam) = camera {
            let lying: Vec<Lying> = cards
                .iter()
                .map(|d| Lying { at: (d.place.x, d.place.y), height: d.lift, turn: d.place.turn, width: d.width, scale: d.place.size, alpha: 1.0 })
                .collect();
            let scale = ui.ctx().pixels_per_point();
            let (w, h) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(v) = self.view3d.as_mut() {
                let scene = v.set.scene(&lying, &[], None, cam);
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
            for d in &cards {
                let h = d.lift + CARD_T + 0.002;
                let pts = corners(d.place, d.width, 1.0).map(|(x, y)| to_screen(x, y, h));
                self.paint_card_quad(ui, d, pts, 1.0, false);
            }
            let flat = (1.0 - depth * 3.5).clamp(0.0, 1.0);
            if flat > 0.0 {
                self.paint_flat(ui, table, unit, &cards, flat);
            }
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.35, 0.5);
                ui.ctx().request_repaint();
            }
        } else {
            self.paint_flat(ui, table, unit, &cards, 1.0);
        }
        self.paint_counts(ui, unit, &to_screen);
        let pass_place = self.pass_on(state, settled).then(|| Felt::AROUND.pass_place(state.game.table.len()));
        let on_pass_place = |p: Pos2| pass_place.is_some_and(|place| to_table(p).is_some_and(|(x, y)| layout::on_card(place, x, y)));
        if state.players() > 2 {
            let _ = !state.finished();
            if let Some(place) = pass_place {
                let lit = self.picked.is_some_and(|p| state.game.transfers().contains(&p)) || response.hover_pos().is_some_and(on_pass_place);
                self.paint_pass_place(ui, unit, place, &state.seat_name(state.game.passes_to()), lit, &to_screen);
            }
            self.paint_tags(ui, unit, state, settled, &to_screen);
        }

        // A click on a card, or on the place beside the attack.
        if response.clicked()
            && settled
            && state.person_may_move()
            && let Some(p) = response.interact_pointer_pos()
            && !result.is_some_and(|r| r.contains(p))
        {
            if on_pass_place(p) {
                self.click_pass_place(state);
            } else if let Some(at) = to_table(p)
                && let Some(card) = under(&self.anims, &targets, at)
            {
                self.click(state, card);
            }
        }
        self.actions(ui, look, actions, state, settled);
        if let Some(r) = result {
            self.result_card(ui, look, r, state);
        }
    }

    /// What a click on a card does: lay it, beat with it, pass with it, or pick it to choose what
    /// it beats or where it goes.
    fn click(&mut self, state: &mut State, card: Card) {
        let g = &state.game;
        let mine = g.hands[PERSON].contains(&card);
        if g.defender != PERSON {
            if mine && g.attacks().contains(&card) {
                state.person_plays(Move::Attack(card));
            } else {
                self.sounds.play(Sound::Illegal);
            }
            return;
        }
        if !mine {
            // An unbeaten card on the table: beat it with the card picked.
            match self.picked {
                Some(with) if g.beats(with, card) => {
                    self.picked = None;
                    state.person_plays(Move::Beat { attack: card, with });
                }
                _ => self.sounds.play(Sound::Illegal),
            }
            return;
        }
        if self.picked == Some(card) {
            self.picked = None;
            return;
        }
        let open: Vec<Card> = g.table.iter().filter(|(a, b)| b.is_none() && g.beats(card, *a)).map(|(a, _)| *a).collect();
        let transfer = g.transfers().contains(&card);
        match (open.as_slice(), transfer) {
            ([attack], false) => {
                self.picked = None;
                state.person_plays(Move::Beat { attack: *attack, with: card });
            }
            ([], true) => {
                self.picked = None;
                state.person_plays(Move::Transfer(card));
            }
            ([], false) => self.sounds.play(Sound::Illegal),
            _ => self.picked = Some(card),
        }
    }

    /// A click on the place beside the attack: the card picked goes there, or the only card that
    /// may.
    fn click_pass_place(&mut self, state: &mut State) {
        let transfers = state.game.transfers();
        let card = match self.picked {
            Some(p) => transfers.contains(&p).then_some(p),
            None if transfers.len() == 1 => Some(transfers[0]),
            None => None,
        };
        match card {
            Some(c) => {
                self.picked = None;
                state.person_plays(Move::Transfer(c));
            }
            None => self.sounds.play(Sound::Illegal),
        }
    }

    /// A card drawn through four screen points: its shadow, its face or back, its mark.
    fn paint_card_quad(&self, ui: &Ui, d: &Drawn, pts: [Pos2; 4], alpha: f32, shadow: bool) {
        let Some(art) = &self.art else { return };
        let a = |v: f32| (v * alpha * 255.0).round() as u8;
        if shadow {
            let off = vec2(0.04, 0.07) * (pts[1] - pts[0]).length() / CARD_W.max(0.01) * (1.0 + d.lift * 4.0) / d.width.max(0.2);
            quad(ui, None, pts.map(|p| p + off), Color32::from_black_alpha(a(0.27)));
        }
        let id = match d.face {
            Some(c) => art.faces.get(&c.to_string()).map(egui::TextureHandle::id),
            None => Some(art.back.id()),
        };
        quad(ui, id, pts, Color32::from_white_alpha(a(1.0)));
        let ring = match d.mark {
            Mark::Playable => Some(Stroke::new(1.5, GOLD.gamma_multiply(0.55 * alpha))),
            Mark::Picked | Mark::Target => Some(Stroke::new(2.5, GOLD.gamma_multiply(alpha))),
            Mark::None => None,
        };
        if let Some(stroke) = ring {
            let mut line = pts.to_vec();
            line.push(pts[0]);
            ui.painter().add(egui::Shape::line(line, stroke));
        }
    }

    /// The table drawn flat: the felt, then every card at its place.
    fn paint_flat(&self, ui: &Ui, table: Rect, unit: f32, cards: &[Drawn], alpha: f32) {
        let Some(art) = &self.art else { return };
        ui.painter().image(art.table.id(), table, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha((alpha * 255.0) as u8));
        for d in cards {
            let grow = 1.0 + d.lift * 0.18;
            let pts = corners(d.place, d.width, grow).map(|(x, y)| table.min + vec2(x * unit, y * unit));
            self.paint_card_quad(ui, d, pts, alpha, true);
        }
    }

    /// The counts of the talon and the discard pile, and, at two players, the words of each side.
    fn paint_counts(&self, ui: &Ui, unit: f32, to_screen: &dyn Fn(f32, f32, f32) -> Pos2) {
        let v = &self.shown.view;
        let felt = Felt::of(v.players());
        let size = (unit * 0.27).clamp(10.0, 18.0);
        let pill = |text: String, at: Pos2, light: bool| {
            let (fill, ink) = if light {
                (Color32::from_rgba_unmultiplied(250, 244, 228, 235), Color32::from_rgb(40, 34, 28))
            } else {
                (Color32::from_black_alpha(150), Color32::from_rgb(250, 246, 234))
            };
            let galley = ui.painter().layout_no_wrap(text, FontId::proportional(size), ink);
            let r = Rect::from_center_size(at, galley.size() + vec2(size * 1.1, size * 0.5));
            ui.painter().rect_filled(r, r.height() / 2.0, fill);
            ui.painter().galley(r.center() - galley.size() / 2.0, galley, ink);
        };
        if v.talon > 0 {
            let (x, y) = felt.talon_count();
            pill(format!("{}", v.talon), to_screen(x, y, 0.0), false);
        }
        if !v.discard.is_empty() {
            let (x, y) = felt.discard_count();
            pill(format!("{}", v.discard.len()), to_screen(x, y, 0.0), false);
        }
        if v.players() == 2 {
            for (seat, said) in v.said.iter().enumerate() {
                if let Some(said) = said {
                    let (x, y) = layout::words(Seat::of(seat, PERSON, 2));
                    pill(said.clone(), to_screen(x, y, 0.0), true);
                }
            }
        }
    }

    /// Who the gold marks: the one whose turn it is now (Sagi, 15.12: no arrow, no "next").
    fn gold_seat(&self, state: &State, _settled: bool) -> Option<usize> {
        state.to_move().filter(|_| !state.finished())
    }


    /// The place beside the attack, dashed gold, with "pass" and who it goes to.
    fn paint_pass_place(&self, ui: &Ui, unit: f32, place: Place, to: &str, lit: bool, to_screen: &dyn Fn(f32, f32, f32) -> Pos2) {
        let pts = corners(place, 1.0, 1.0).map(|(x, y)| to_screen(x, y, CARD_T));
        quad(ui, None, pts, Color32::from_rgba_unmultiplied(242, 195, 91, if lit { 46 } else { 20 }));
        let s = (unit / 45.0).clamp(0.6, 1.2);
        let stroke = Stroke::new(if lit { 2.2 } else { 1.6 } * s, GOLD.gamma_multiply(if lit { 1.0 } else { 0.9 }));
        let mut line = pts.to_vec();
        line.push(pts[0]);
        for shape in egui::Shape::dashed_line(&line, stroke, 5.0 * s, 4.0 * s) {
            ui.painter().add(shape);
        }
        let middle = to_screen(place.x, place.y, CARD_T);
        let pass = ui.painter().layout_no_wrap("pass".to_owned(), FontId::proportional(12.5 * s), GOLD);
        ui.painter().galley(middle - vec2(pass.size().x / 2.0, pass.size().y + 1.0 * s), pass, GOLD);
        // "→ <name>": a small arrow drawn, then the name.
        let name: String = if to.chars().count() > 10 { to.chars().take(9).chain(['…']).collect() } else { to.to_owned() };
        let words = ui.painter().layout_no_wrap(name, FontId::proportional(11.5 * s), GOLD);
        let arrow_w = 10.0 * s;
        let width = arrow_w + 4.0 * s + words.size().x;
        let left = middle.x - width / 2.0;
        let y = middle.y + 2.0 * s + words.size().y / 2.0;
        let line_stroke = Stroke::new(1.4 * s, GOLD);
        ui.painter().line_segment([pos2(left, y), pos2(left + arrow_w, y)], line_stroke);
        ui.painter().line_segment([pos2(left + arrow_w - 3.5 * s, y - 3.0 * s), pos2(left + arrow_w, y)], line_stroke);
        ui.painter().line_segment([pos2(left + arrow_w - 3.5 * s, y + 3.0 * s), pos2(left + arrow_w, y)], line_stroke);
        ui.painter().galley(pos2(left + arrow_w + 4.0 * s, middle.y + 2.0 * s), words, GOLD);
    }

    /// The name tags (look A): face, name and card count beside each fan and under the person's
    /// hand; the one whose turn it is glows gold; under each, its role as an icon and one word
    /// (Attacks, Defends, Takes). An empty seat offers Connect.
    fn paint_tags(&self, ui: &mut Ui, unit: f32, state: &State, settled: bool, to_screen: &dyn Fn(f32, f32, f32) -> Pos2) {
        let v = &self.shown.view;
        let n = v.players();
        if n != state.players() {
            return;
        }
        let felt = Felt::AROUND;
        let gold = self.gold_seat(state, settled);
        let live = !state.finished();
        let s = (unit / 45.0).clamp(0.62, 1.15);
        // Every seat has its tag, the person's too (under their hand), so the gold always shows
        // whose turn it is.
        for seat in 0..n {
            let mine = seat == PERSON;
            let taken = mine || state.models[seat - 1].client.is_some();
            let to_move = live && state.to_move() == Some(seat);
            let out = v.out.contains(&seat);
            // One word with an icon: the seat's role in this bout.
            let (words, icon) = if !live {
                match &state.game.outcome {
                    Some(TableOutcome::Fool(f) | TableOutcome::Resigned(f)) if *f == seat => ("Fool".to_owned(), None),
                    Some(_) => ("Safe".to_owned(), None),
                    None => (String::new(), None),
                }
            } else if out {
                ("Safe".to_owned(), None)
            } else if !taken && to_move {
                ("Waiting for a model".to_owned(), None)
            } else if v.defender == Some(seat) && !v.table.is_empty() {
                if v.taking { ("Takes".to_owned(), Some("download")) } else { ("Defends".to_owned(), Some("shield")) }
            } else if v.leader == Some(seat) {
                ("Attacks".to_owned(), Some("target"))
            } else {
                (String::new(), None)
            };
            let shown = TagShown {
                seat,
                name: if mine { "You".to_owned() } else { state.model_name_at(seat - 1) },
                count: v.hands[seat].len(),
                taken,
                words,
                icon,
                gold: live && gold == Some(seat),
            };
            let ((x, y), reach) = felt.tag(Seat::of(seat, PERSON, n));
            self.tag(ui, to_screen(x, y, 0.0), reach, s, &shown);
        }
    }

    fn tag(&self, ui: &mut Ui, at: Pos2, reach: f32, s: f32, t: &TagShown) {
        let height = 28.0 * s;
        let place = |width: f32| {
            let left = at.x - width * (1.0 - reach) / 2.0;
            Rect::from_min_size(pos2(left, at.y - height / 2.0), vec2(width, height))
        };
        let rect = if t.taken {
            let name: String = if t.name.chars().count() > 14 { t.name.chars().take(13).chain(['…']).collect() } else { t.name.clone() };
            let name = ui.painter().layout_no_wrap(name, FontId::proportional(12.5 * s), TAG_INK);
            let count = ui.painter().layout_no_wrap(t.count.to_string(), FontId::proportional(11.0 * s), TAG_INK);
            let face = 20.0 * s;
            // The person sees their own hand: their tag has no count.
            let counted = t.seat != PERSON;
            let pill = if counted { vec2((count.size().x + 14.0 * s).max(26.0 * s), 18.0 * s) } else { vec2(0.0, 0.0) };
            let width = 5.0 * s + face + 7.0 * s + name.size().x + if counted { 9.0 * s + pill.x + 5.0 * s } else { 9.0 * s };
            let rect = place(width);
            if t.gold {
                ui.painter().rect_stroke(rect.expand(3.0 * s), height / 2.0 + 3.0 * s, Stroke::new(2.0 * s, GOLD.gamma_multiply(0.9)), egui::StrokeKind::Middle);
            }
            ui.painter().rect(rect, height / 2.0, TAG, Stroke::new(1.0, Color32::from_white_alpha(26)), egui::StrokeKind::Inside);
            let face_rect = Rect::from_center_size(pos2(rect.left() + 5.0 * s + face / 2.0, rect.center().y), Vec2::splat(face));
            let blob = if t.seat == PERSON { Avatar::blob_of("the person") } else { Avatar::blob_of(&t.name) };
            ui.put(face_rect, blob.name(&t.name).size(face).on(TAG));
            ui.painter().galley(pos2(face_rect.right() + 7.0 * s, rect.center().y - name.size().y / 2.0), name, TAG_INK);
            if counted {
                let pill_rect = Rect::from_center_size(pos2(rect.right() - 5.0 * s - pill.x / 2.0, rect.center().y), pill);
                ui.painter().rect_filled(pill_rect, pill.y / 2.0, TAG_COUNT);
                ui.painter().galley(pill_rect.center() - count.size() / 2.0, count, TAG_INK);
            }
            let words = format!("{}, {} card{}", t.name, t.count, if t.count == 1 { "" } else { "s" });
            ui.interact(rect, Id::unique("agon-durak-tag").with(t.seat), Sense::hover()).widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, &words));
            rect
        } else {
            // An empty seat: its own Connect, with the message and command for a model.
            let layout = if reach > 0.5 {
                egui::Layout::left_to_right(egui::Align::Center)
            } else if reach < -0.5 {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::top_down(egui::Align::Center)
            };
            let mut child = ui.new_child(UiBuilder::new().max_rect(place(200.0)).layout(layout));
            let response = child.add(Button::new("Connect").icon("plug").role(ButtonRole::Secondary).size(ControlSize::Small));
            game_ui::connect_popover(&response, "durak", "Durak");
            if t.gold {
                ui.painter().rect_stroke(response.rect.expand(3.0), response.rect.height() / 2.0 + 3.0, Stroke::new(2.0, GOLD.gamma_multiply(0.9)), egui::StrokeKind::Middle);
            }
            response.rect
        };
        if !t.words.is_empty() {
            let ink = if t.gold { GOLD } else { TAG_MUTED };
            let words = ui.painter().layout_no_wrap(t.words.clone(), FontId::proportional(11.5 * s), ink);
            let icon = if t.icon.is_some() { 12.0 * s } else { 0.0 };
            let gap = if t.icon.is_some() { 4.0 * s } else { 0.0 };
            let width = icon + gap + words.size().x;
            let below = pos2(rect.center().x - width / 2.0, rect.bottom() + 4.0 * s);
            let back = Rect::from_min_size(below, vec2(width, words.size().y)).expand2(vec2(6.0 * s, 1.5 * s));
            ui.painter().rect_filled(back, back.height() / 2.0, Color32::from_black_alpha(if t.gold { 120 } else { 90 }));
            if let Some(name) = t.icon {
                let at = Rect::from_center_size(pos2(below.x + icon / 2.0, below.y + words.size().y / 2.0), Vec2::splat(icon));
                ui.put(at, benthic::icon::Icon::new(name).size(icon).colour(ink));
            }
            ui.painter().galley(pos2(below.x + icon + gap, below.y), words, ink);
        }
    }

    // ---- the words and buttons under the table ----

    /// A line of words with cards written short, each with its suit's mark, laid left to right in
    /// `ui`.
    fn rich(&self, ui: &mut Ui, parts: &[Part], ink: Color32) {
        let marks: HashMap<char, egui::TextureId> = self.art.as_ref().map(|a| a.marks.iter().map(|(k, v)| (*k, v.id())).collect()).unwrap_or_default();
        ui.spacing_mut().item_spacing.x = 0.0;
        // Words next to each other are one piece of text.
        let mut words = String::new();
        let flush = |ui: &mut Ui, words: &mut String| {
            if !words.is_empty() {
                ui.add(Text::new(words).style(TextStyle::Label).colour(ink));
                words.clear();
            }
        };
        for part in parts {
            match part {
                Part::Words(w) => words.push_str(w),
                Part::Card(c) => {
                    words.push_str(&rank_short(*c));
                    flush(ui, &mut words);
                    let red = matches!(c.suit, durak_core::Suit::Hearts | durak_core::Suit::Diamonds);
                    let colour = if red { Color32::from_rgb(214, 70, 64) } else { ink };
                    ui.add_space(1.0);
                    mark(ui, marks.get(&suit_letter(*c)).copied(), 13.0, colour);
                    // A little air, so the words after it do not sit on the mark.
                    ui.add_space(1.5);
                }
            }
        }
        flush(ui, &mut words);
    }

    /// The hint at a table of three or four, when the person is to move.
    fn hint(&self, state: &State) -> Vec<Part> {
        let g = &state.game;
        let w = |s: &str| Part::Words(s.to_owned());
        if g.defender != PERSON {
            let defender = state.seat_name(g.defender);
            return vec![w(&if g.table.is_empty() {
                format!("Your attack on {defender}: lay a card")
            } else if g.taking {
                format!("{defender} takes. Throw in more, or done")
            } else {
                "Beaten. Throw in a card of a rank on the table, or done".to_owned()
            })];
        }
        let to = state.seat_name(g.passes_to());
        let passing = !g.transfers().is_empty();
        if let Some(p) = self.picked {
            let mut out = vec![w("The "), Part::Card(p)];
            out.push(w(if g.transfers().contains(&p) { ": click the card it beats, or the marked place to pass the attack to " } else { ": click the card it beats" }));
            if g.transfers().contains(&p) {
                out.push(Part::Words(to));
            }
            return out;
        }
        let open: Vec<Card> = g.table.iter().filter(|(_, b)| b.is_none()).map(|(a, _)| *a).collect();
        let mut out = vec![w("Beat ")];
        for (i, c) in open.iter().enumerate() {
            if i > 0 {
                out.push(w(if i + 1 == open.len() { " and " } else { ", " }));
            }
            out.push(w("the "));
            out.push(Part::Card(*c));
        }
        if passing {
            let rank = open.first().map(|c| rank_short(*c)).unwrap_or_default();
            out.push(Part::Words(format!(", or lay a {rank} beside {} to pass the attack to {to}", if open.len() == 1 { "it" } else { "them" })));
        } else {
            out.push(w(", or take"));
        }
        out
    }

    fn actions(&mut self, ui: &mut Ui, look: &Look, bar: Rect, state: &mut State, settled: bool) {
        let t = look.tokens;
        floating(ui, look, bar, 18.0, Role::Surface, 1.0);
        let inner = bar.shrink2(vec2(14.0, 10.0));
        let two = state.players() == 2;
        let may = state.person_may_move() && settled;
        let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(inner.center(), vec2(inner.width(), 40.0))));
        if !may {
            let (thinking, words) = if state.finished() || !settled {
                (false, self.shown.view.result.clone().unwrap_or_default())
            } else if let Some(seat) = state.to_move().filter(|s| *s != PERSON) {
                if state.models[seat - 1].client.is_none() {
                    if two {
                        (false, "Waiting for a model to sit down. Connect one and ask it to play durak.".to_owned())
                    } else {
                        let side = match Seat::of(seat, PERSON, state.players()) {
                            Seat::Left => "on your left",
                            Seat::Top => "across from you",
                            _ => "on your right",
                        };
                        (false, format!("Waiting for a model {side}. Connect one there and ask it to play durak."))
                    }
                } else {
                    (true, format!("{} is thinking", state.model_name_at(seat - 1)))
                }
            } else if state.you.is_some() && state.to_move() == Some(PERSON) {
                (true, format!("{} is thinking for you", state.you_name()))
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
        let g = &state.game;
        let attacking = g.defender != PERSON;
        let words = if attacking {
            if g.table.is_empty() {
                "Your attack: lay a card".to_owned()
            } else if g.taking {
                format!("{} takes. Throw in more, or done", state.model_name())
            } else {
                "Beaten. Throw in a card of a rank on the table, or done".to_owned()
            }
        } else if let Some(p) = self.picked {
            let transfer = g.transfers().contains(&p);
            let picked = pretty(p);
            let picked = picked.strip_prefix("the ").unwrap_or(&picked);
            if transfer { format!("The {picked}: click the card it beats, or pass the attack back") } else { format!("The {picked}: click the card it beats") }
        } else {
            let open: Vec<String> = g.table.iter().filter(|(_, b)| b.is_none()).map(|(a, _)| pretty(*a)).collect();
            let open = match open.as_slice() {
                [one] => one.clone(),
                [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
                [] => String::new(),
            };
            format!("Beat {open}, or take")
        };
        let parts = if two { vec![Part::Words(words)] } else { self.hint(state) };
        let (done, take, transfer) = (Cell::new(false), Cell::new(false), Cell::new(false));
        let can_done = attacking && !g.table.is_empty();
        let can_transfer = two && !attacking && self.picked.is_some_and(|p| g.transfers().contains(&p));
        let row = child.max_rect();
        let mut buttons = child.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        buttons.spacing_mut().item_spacing.x = 8.0;
        if !attacking && buttons.add(Button::new("Take").icon("download").size(ControlSize::Medium).min_width(110.0)).clicked() {
            take.set(true);
        }
        if can_done && buttons.add(Button::new("Done").icon("check").size(ControlSize::Medium).min_width(110.0)).clicked() {
            done.set(true);
        }
        if can_transfer && buttons.add(Button::secondary("Pass it back").icon("redo").size(ControlSize::Medium)).clicked() {
            transfer.set(true);
        }
        let used = buttons.min_rect().width();
        let words = Rect::from_min_max(pos2(row.left() + 8.0, row.top()), pos2(row.right() - used - 16.0, row.bottom()));
        let mut line = child.new_child(UiBuilder::new().max_rect(words).layout(egui::Layout::left_to_right(egui::Align::Center)));
        self.rich(&mut line, &parts, t.text);
        // Keys: D for done, T to take.
        ui.input(|i| {
            if i.key_pressed(egui::Key::D) && can_done {
                done.set(true);
            }
            if i.key_pressed(egui::Key::T) && !attacking {
                take.set(true);
            }
        });
        if done.get() {
            state.person_plays(Move::Done);
        } else if take.get() {
            self.picked = None;
            state.person_plays(Move::Take);
        } else if transfer.get()
            && let Some(p) = self.picked.take()
        {
            state.person_plays(Move::Transfer(p));
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = if state.players() == 2 {
            let model = state.model_name();
            match &state.game.outcome {
                Some(TableOutcome::Fool(s)) if *s == PERSON => ("You are the fool".to_owned(), format!("{model} got rid of every card"), "flag"),
                Some(TableOutcome::Fool(_)) => ("You win".to_owned(), format!("{model} is left holding cards"), "trophy"),
                Some(TableOutcome::Draw) => ("A draw".to_owned(), "Both out of cards together".to_owned(), "contrast"),
                Some(TableOutcome::Resigned(s)) if *s == PERSON => (format!("{model} wins"), "You resigned".to_owned(), "flag"),
                Some(TableOutcome::Resigned(_)) => ("You win".to_owned(), format!("{model} resigned"), "trophy"),
                None => ("Stopped".to_owned(), "No result".to_owned(), "stop"),
            }
        } else {
            match &state.game.outcome {
                Some(TableOutcome::Fool(s)) if *s == PERSON => ("You are the fool".to_owned(), "The others got rid of every card".to_owned(), "flag"),
                Some(TableOutcome::Fool(s)) => ("You are safe".to_owned(), format!("{} is left holding cards", state.seat_name(*s)), "trophy"),
                Some(TableOutcome::Draw) => ("No fool".to_owned(), "The last ones ran out together".to_owned(), "contrast"),
                Some(TableOutcome::Resigned(s)) if *s == PERSON => ("You resigned".to_owned(), "You are the fool".to_owned(), "flag"),
                Some(TableOutcome::Resigned(s)) => ("You are safe".to_owned(), format!("{} resigned", state.seat_name(*s)), "trophy"),
                None => ("Stopped".to_owned(), "No result".to_owned(), "stop"),
            }
        };
        ui.interact(card, Id::unique("agon-durak-result"), Sense::click());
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
            let (players, variant) = (state.players(), state.game.variant);
            state.new_game(players, variant, game_luck::fresh_seed());
        }
    }

    // ---- the panel ----

    /// Two players: the model at the top, the trump in the middle, the person at the bottom.
    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink(16.0);
        let top_height = if self.reveal { 178.0 } else { 100.0 };
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), top_height));
        let bottom = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 100.0), inner.max);
        let middle = Rect::from_min_size(pos2(inner.left(), top.bottom() + 12.0), vec2(inner.width(), 148.0));
        self.player_card(ui, look, top, state, 1);
        if middle.bottom() <= bottom.top() - 12.0 {
            self.trump_card(ui, look, middle, state);
        }
        self.player_card(ui, look, bottom, state, PERSON);
    }

    /// The trump, the talon and the discard pile: what everyone at the table can see.
    fn trump_card(&mut self, ui: &mut Ui, look: &Look, area: Rect, state: &State) {
        let t = look.tokens;
        surface(ui, look, area, 18.0, Role::Surface, 0.25);
        let v = &self.shown.view;
        let trump = v.trump.unwrap_or(state.game.trump);
        let red = matches!(trump.suit, durak_core::Suit::Hearts | durak_core::Suit::Diamonds);
        let ink = if red { Color32::from_rgb(196, 52, 48) } else { t.text };
        let mark_id = self.art.as_ref().and_then(|a| a.marks.get(&suit_letter(trump))).map(egui::TextureHandle::id);
        let trump_words = format!("Trump {}", trump.suit.name());
        let talon = format!("Talon {}", v.talon);
        let discard = format!("Discard pile {}", v.discard.len());
        let variant = match state.game.variant {
            Variant::ThrowIn => "Throw-in",
            Variant::Transfer => "Passing on",
        };
        let mut child = ui.new_child(UiBuilder::new().max_rect(area.shrink(16.0)));
        Column::new()
            .gap(Space::S12)
            .align(Align::Stretch)
            .add(Row::new().gap(Space::S8).align(Align::Center).add(Egui::new(|ui| mark(ui, mark_id, 16.0, ink))).add(Text::new(&trump_words).style(TextStyle::Label)))
            .add(Row::new().gap(Space::S8).align(Align::Center).add(Icon::new("layers").size(16.0).colour(t.muted)).add(Text::new(&talon).style(TextStyle::Label)))
            .add(Row::new().gap(Space::S8).align(Align::Center).add(Icon::new("archive").size(16.0).colour(t.muted)).add(Text::new(&discard).style(TextStyle::Label)))
            .add(Text::new(variant).style(TextStyle::Caption).colour(t.muted))
            .show(&mut child);
    }

    fn player_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State, seat: usize) {
        let t = look.tokens;
        let model = seat != PERSON;
        let live = !state.finished();
        let to_move = live && state.to_move() == Some(seat);
        let fill = surface(ui, look, card, 18.0, Role::Surface, if to_move { 0.6 } else { 0.25 }).fill;
        if to_move {
            let x = card.left() + 3.0;
            ui.painter().line_segment([pos2(x, card.top() + 20.0), pos2(x, card.top() + 62.0)], Stroke::new(3.0, t.accent));
        }
        let name = if model { state.model_name() } else { "You".to_owned() };
        let name = if name.chars().count() > 22 { name.chars().take(21).chain(['…']).collect() } else { name };
        let present = state.model_present();
        let won = match &state.game.outcome {
            Some(TableOutcome::Fool(s) | TableOutcome::Resigned(s)) => *s != seat,
            _ => false,
        };
        let attacking = self.shown.view.leader == Some(seat);
        let status: &str = if !live {
            ""
        } else if model && state.client.is_none() {
            "Not connected"
        } else if model && !present {
            "Away"
        } else if model && to_move {
            "Thinking"
        } else if to_move {
            "Your move"
        } else {
            "Waiting"
        };
        let held = self.shown.view.hands.get(seat).map_or(0, Vec::len);
        let held = format!("{held} card{}", if held == 1 { "" } else { "s" });
        let role = if attacking { "Attacking" } else { "Defending" };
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
                        let avatar = if model { Avatar::blob_of(&name).here(present) } else { Avatar::blob_of("the person") };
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
                    .add(Badge::new(&held).icon("layers").tone(if to_move { Tone::Accent } else { Tone::Plain }).height(24.0))
                    .add(Egui::new(|ui| {
                        if live {
                            ui.add(Text::new(role).style(TextStyle::Caption).colour(t.muted));
                        }
                    }))
                    .add(Spacer::grow()),
            );
        if model && reveal_now {
            let reason = state.last_reason(seat).map(str::to_owned);
            column = column.add(Egui::new(move |ui| reason_well(ui, look, reason.clone())));
        }
        column.show(&mut child);
        self.reveal = reveal.get();
    }

    /// Three or four players (look A): everyone in turn order, the person first, the one the
    /// attack goes to outlined gold; then the trump, the talon, the discard pile and the rule.
    fn table_panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink2(vec2(12.0, 16.0));
        let settled = self.shown.is_idle();
        let gold = self.gold_seat(state, settled);
        let reveal_now = self.reveal;
        // The heading, with the eye that shows the models' reasons.
        let head = Rect::from_min_size(inner.min, vec2(inner.width(), 28.0));
        ui.painter().text(pos2(head.left() + 6.0, head.center().y), egui::Align2::LEFT_CENTER, "At the table, in turn", TextStyle::Caption.font_id(), t.muted);
        let eye = Rect::from_center_size(pos2(head.right() - 16.0, head.center().y), Vec2::splat(28.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(eye));
        let response = child.add(
            IconButton::new("eye", "Hide the models' reasons")
                .morph("eye", "Show the models' reasons", !reveal_now)
                .to_variant(benthic::icon::Variant::Slashed)
                .role(ButtonRole::Quiet)
                .size(ControlSize::Small),
        );
        if response.clicked() {
            self.reveal = !reveal_now;
        }
        let mut y = head.bottom() + 8.0;
        let n = state.players();
        let live = !state.finished();
        let pass_on = self.pass_on(state, settled);
        let v = &self.shown.view;
        for seat in 0..n {
            let model = seat != PERSON;
            let reason = (model && reveal_now).then(|| state.last_reason(seat).map(str::to_owned));
            let height = if reason.is_some() { 60.0 + 58.0 } else { 60.0 };
            let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), height));
            y += height + 10.0;
            if row.bottom() > inner.bottom() - 4.0 {
                break;
            }
            let lit = live && gold == Some(seat);
            let to_move = live && state.to_move() == Some(seat);
            let fill = surface(ui, look, row, 14.0, Role::Surface, if to_move { 0.6 } else { 0.25 }).fill;
            if lit {
                ui.painter().rect_stroke(row, 14.0, Stroke::new(1.5, GOLD), egui::StrokeKind::Inside);
            }
            let name = if model { state.model_name_at(seat - 1) } else { "You".to_owned() };
            let taken = !model || state.models[seat - 1].client.is_some();
            let present = !model || state.models[seat - 1].present();
            let out = v.out.contains(&seat);
            let thinking = model && to_move && present;
            let words = if !live {
                match &state.game.outcome {
                    Some(TableOutcome::Fool(f) | TableOutcome::Resigned(f)) if *f == seat => "The fool",
                    Some(_) => "Safe",
                    None => "",
                }
                .to_owned()
            } else if out {
                "Out, safe".to_owned()
            } else if !taken {
                if to_move { "Waiting for a model".to_owned() } else { "Not connected".to_owned() }
            } else if model && !present {
                "Away".to_owned()
            } else if !model && v.defender == Some(PERSON) && to_move {
                if pass_on { "Defending: pass or beat".to_owned() } else { "Defending: beat or take".to_owned() }
            } else if !model && to_move {
                "Your move".to_owned()
            } else if v.taking && v.defender == Some(seat) {
                "Takes".to_owned()
            } else if v.defender == Some(seat) {
                "Defends".to_owned()
            } else if v.leader == Some(seat) {
                "Attacks".to_owned()
            } else if thinking {
                "Throwing in".to_owned()
            } else {
                "Waiting".to_owned()
            };
            let top = Rect::from_min_size(row.min, vec2(row.width(), 60.0));
            let face = Rect::from_center_size(pos2(top.left() + 26.0, top.center().y), Vec2::splat(30.0));
            let avatar = if model { Avatar::blob_of(&name).here(present && taken) } else { Avatar::blob_of("the person") };
            ui.put(face, avatar.name(&name).size(30.0).on(fill));
            let shown_name: String = if name.chars().count() > 18 { name.chars().take(17).chain(['…']).collect() } else { name.clone() };
            ui.painter().text(pos2(face.right() + 12.0, top.top() + 22.0), egui::Align2::LEFT_CENTER, shown_name, TextStyle::Label.font_id(), t.text);
            let mut word_x = face.right() + 12.0;
            if thinking {
                let spot = Rect::from_min_size(pos2(word_x, top.top() + 33.0), vec2(16.0, 16.0));
                ui.put(spot, Loader::new().size(14.0).label("Thinking"));
                word_x += 20.0;
            }
            ui.painter().text(pos2(word_x, top.top() + 41.0), egui::Align2::LEFT_CENTER, &words, TextStyle::Caption.font_id(), if lit { mix(GOLD, t.text, 0.25) } else { t.muted });
            let held = v.hands.get(seat).map_or(0, Vec::len);
            let held = format!("{held} card{}", if held == 1 { "" } else { "s" });
            let badge = Rect::from_min_max(pos2(top.right() - 96.0, top.center().y - 12.0), pos2(top.right() - 12.0, top.center().y + 12.0));
            let mut child = ui.new_child(UiBuilder::new().max_rect(badge).layout(egui::Layout::right_to_left(egui::Align::Center)));
            child.add(Badge::new(&held).icon("layers").tone(if to_move { Tone::Accent } else { Tone::Plain }).height(24.0));
            if let Some(reason) = reason {
                let well = Rect::from_min_max(pos2(row.left() + 12.0, top.bottom()), pos2(row.right() - 12.0, row.bottom() - 10.0));
                let mut child = ui.new_child(UiBuilder::new().max_rect(well));
                reason_well(&mut child, look, reason);
            }
        }
        // The trump, the talon and the discard pile, and the rule.
        let area = Rect::from_min_size(pos2(inner.left(), y + 2.0), vec2(inner.width(), 100.0));
        if area.bottom() <= inner.bottom() {
            surface(ui, look, area, 14.0, Role::Surface, 0.25);
            let trump = v.trump.unwrap_or(state.game.trump);
            let red = matches!(trump.suit, durak_core::Suit::Hearts | durak_core::Suit::Diamonds);
            let ink = if red { Color32::from_rgb(196, 52, 48) } else { t.text };
            let mark_id = self.art.as_ref().and_then(|a| a.marks.get(&suit_letter(trump))).map(egui::TextureHandle::id);
            let trump_words = format!("Trump {}", trump.suit.name());
            let piles = format!("Talon {} · Discard {}", v.talon, v.discard.len());
            let rule = if state.game.variant == Variant::Transfer { "Passing on" } else { "Throw-in" };
            let mut child = ui.new_child(UiBuilder::new().max_rect(area.shrink2(vec2(16.0, 14.0))));
            Column::new()
                .gap(Space::S8)
                .align(Align::Stretch)
                .add(Row::new().gap(Space::S8).align(Align::Center).add(Egui::new(|ui| mark(ui, mark_id, 16.0, ink))).add(Text::new(&trump_words).style(TextStyle::Label)))
                .add(Text::new(&piles).colour(t.muted))
                .add(Text::new(rule).colour(t.muted))
                .show(&mut child);
        }
    }
}

/// A model's last reason in a well, or that it gave none yet.
fn reason_well(ui: &mut Ui, look: &Look, reason: Option<String>) {
    let t = look.tokens;
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0_f32.max(ui.available_height().min(66.0))), Sense::hover());
    surface(ui, look, area, 12.0, Role::Well, 0.0);
    let words = reason.clone().unwrap_or_else(|| "No reason given yet.".to_owned());
    let galley = ui.painter().layout(words.clone(), TextStyle::Caption.font_id(), if reason.is_some() { t.text } else { t.muted }, area.width() - 20.0);
    let clip = ui.painter().with_clip_rect(area.shrink2(vec2(10.0, 8.0)));
    clip.galley(area.min + vec2(10.0, 8.0), galley, t.text);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, &words));
}

/// A suit from the deck as a small mark in a colour.
fn mark(ui: &mut Ui, texture: Option<egui::TextureId>, size: f32, ink: Color32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "suit"));
    if let Some(id) = texture {
        ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ink);
    }
}

fn resign_id() -> Id {
    Id::unique("agon-durak-resign")
}
