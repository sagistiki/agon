//! The Go screen (look A, kaya wood): the bar across the top, the board flat or in 3D, and
//! beside it the two players' cards, Pass and Estimate, and the moves. The person clicks a
//! point; a faint stone of their colour shows under the pointer only where a move is legal.
//! After two passes the count opens: dead stones fade, each point shows its owner's square,
//! and the panel holds the score with Accept and Play on; a click marks a chain dead or alive.

use std::cell::Cell as Shared;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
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
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_3d::camera::TOP;
use game_3d::{Camera, Renderer, Vec3};
use game_motion::settle;
use game_sound::{Sound, Sounds};
use go_core::estimate::{Ownership, estimate};
use go_core::{Board as Stones, LETTERS, Move, Outcome, Point, Stone, fmt_margin, playouts};

use crate::art;
use crate::layout::{self, Board};
use crate::motion::{Cue, Shown};
use crate::picture::{BLACK, BLACK_HI, COORD, FADED, LINE, MARK, WHITE};
use crate::session::{Event, Opponent, Session, State};
use crate::set3d::{self, GoSet, PlacedStone, STONE_H, TALLEST};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
const ANGLED: f32 = 0.85;
/// The column for Pass and Estimate when the window is too narrow for the panel.
const SIDE: f32 = 264.0;

/// Which colour the person takes in the next game against a model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColourChoice {
    Black,
    White,
    Either,
}

fn colour32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The red of the last move and the one to move, as text: a little toward the ink, so it reads.
fn mark_ink(look: &Look) -> Color32 {
    mix(colour32(MARK), look.tokens.text, 0.35)
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: GoSet,
    texture: Option<egui::TextureId>,
}

/// The board and the stones as textures, for one size on the screen.
struct Sprites {
    n: u8,
    board_px: u32,
    board: egui::TextureHandle,
    stone_px: u32,
    black: egui::TextureHandle,
    white: egui::TextureHandle,
}

/// The territory estimate, worked out off the screen's thread and kept for its position.
#[derive(Default)]
struct Estimate {
    ready: Option<(u64, Ownership)>,
    pending: Option<(u64, Receiver<Ownership>)>,
}

/// What the board shows a moment behind the game: the stones, the ones fading off, the one
/// coming down.
struct Display {
    stones: Stones,
    fading: Vec<(Point, Stone, f32)>,
    coming: Option<(Point, Stone, f32)>,
}

/// The Go screen and what it remembers between frames.
pub struct GoUi {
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
    next_colour: ColourChoice,
    next_size: u8,
    next_handicap: u8,
    reveal: bool,
    result_closed: bool,
    saved: HashMap<u64, PathBuf>,
    /// The point named beside the pointer last frame, taken or not.
    label: Option<Point>,
    /// Where the faint stone showed last frame: a legal point under the pointer.
    hover: Option<Point>,
    estimate_on: bool,
    estimate: Estimate,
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

/// The key the estimate is kept under: the position and who moves.
fn estimate_key(state: &State) -> u64 {
    state.game.board().hash() ^ (state.game.to_move().index() as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(state.game.n())
}

impl GoUi {
    pub fn new(session: Session, sounds: Sounds) -> GoUi {
        GoUi {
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
            next_colour: ColourChoice::Black,
            next_size: 19,
            next_handicap: 0,
            reveal: true,
            result_closed: false,
            saved: HashMap::new(),
            label: None,
            hover: None,
            estimate_on: false,
            estimate: Estimate::default(),
            has_home: false,
            go_home: false,
        }
    }

    /// The point named beside the pointer (a test hook as well).
    pub fn label(&self) -> Option<Point> {
        self.label
    }

    /// Where the faint stone shows: a legal point under the pointer (a test hook as well).
    pub fn hover(&self) -> Option<Point> {
        self.hover
    }

    /// The stone shown on `p` at `now` and how solid it is, the moves not yet seen held back
    /// (a test hook as well).
    pub fn shown_at(&self, p: Point, now: f64) -> Option<(Stone, f32)> {
        let state = self.session.lock();
        let display = self.display(&state, now);
        if let Some((at, colour, t)) = display.coming
            && at == p
        {
            return Some((colour, (t * 2.5).min(1.0)));
        }
        if let Some((_, colour, left)) = display.fading.iter().find(|(at, _, _)| *at == p) {
            return Some((*colour, *left));
        }
        display.stones.at(p).map(|s| (s, 1.0))
    }

    /// Whether the territory estimate is shown on the board now (a test hook as well).
    pub fn estimate_shown(&self) -> bool {
        self.estimate_on && self.estimate.ready.is_some()
    }

    /// Turns the territory estimate on or off.
    pub fn set_estimate(&mut self, on: bool) {
        self.estimate_on = on;
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Gives the screen the window's GPU, for the 3D view.
    pub fn set_gpu(&mut self, gpu: egui_wgpu::RenderState) {
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue);
        let set = GoSet::new(&mut renderer);
        self.view3d = Some(View3d { gpu, renderer, set, texture: None });
    }

    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    fn ensure_sprites(&mut self, ui: &Ui, n: u8, board: &Board) {
        let ppp = ui.ctx().pixels_per_point();
        let board_px = (board.g.size * ppp).round().max(16.0) as u32;
        let stone_px = (board.cell() * 0.47 * ppp).round().max(3.0) as u32;
        let fresh_board = !self.sprites.as_ref().is_some_and(|s| s.n == n && s.board_px == board_px);
        let fresh_stones = !self.sprites.as_ref().is_some_and(|s| s.stone_px == stone_px);
        if !fresh_board && !fresh_stones {
            return;
        }
        let board_tex = match (&self.sprites, fresh_board) {
            (Some(s), false) => s.board.clone(),
            _ => texture(ui, "agon-go-board", &art::board(n, board_px)),
        };
        let (black, white) = match (&self.sprites, fresh_stones) {
            (Some(s), false) => (s.black.clone(), s.white.clone()),
            _ => (
                texture(ui, "agon-go-black", &art::stone(Stone::Black, stone_px as f32)),
                texture(ui, "agon-go-white", &art::stone(Stone::White, stone_px as f32)),
            ),
        };
        self.sprites = Some(Sprites { n, board_px, board: board_tex, stone_px, black, white });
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
        for cue in self.shown.advance(now, &state) {
            match cue {
                Cue::Stone { .. } => self.sounds.play(Sound::Stone),
                Cue::Take { .. } => self.sounds.play(Sound::StonesTaken),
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
        // Without the panel, a column on the right keeps Pass and Estimate (or the count) off
        // the board.
        let column = if panel_width > 0.0 { 0.0 } else { SIDE };
        let area = Rect::from_min_max(work.min, pos2(work.right() - column, work.bottom()));

        self.work(ui, &look, work, area, &mut state);
        if state.you.is_some() {
            game_ui::playing_for_you(ui, area, &state.you_name());
        }
        if panel_width > 0.0 {
            self.panel(ui, &look, panel, &mut state);
        } else {
            self.floating_controls(ui, &look, Rect::from_min_max(pos2(area.right(), work.top()), work.max), &mut state);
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
        if look.reduced_motion { 0.0 } else { game_motion::slow() }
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
                    self.estimate = Estimate::default();
                    self.sounds.play(Sound::Start);
                }
                Event::Counting | Event::Resumed => {}
                Event::Ended(_) | Event::Stopped => {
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

    /// The estimate for the position on the board, started off the screen's thread when it is
    /// not there yet.
    fn estimate_for(&mut self, ctx: &egui::Context, state: &State) -> Option<&Ownership> {
        let key = estimate_key(state);
        if let Some((k, rx)) = &self.estimate.pending
            && let Ok(own) = rx.try_recv()
        {
            self.estimate.ready = Some((*k, own));
            self.estimate.pending = None;
        }
        let have = self.estimate.ready.as_ref().is_some_and(|(k, _)| *k == key);
        let coming = self.estimate.pending.as_ref().is_some_and(|(k, _)| *k == key);
        if !have && !coming {
            let (tx, rx) = channel();
            let board = state.game.board().clone();
            let (to_move, ko, n) = (state.game.to_move(), state.game.ko(), state.game.n());
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let own = estimate(&board, to_move, ko, playouts(n), key, Duration::from_millis(900));
                let _ = tx.send(own);
                ctx.request_repaint();
            });
            self.estimate.pending = Some((key, rx));
        }
        if self.estimate.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        self.estimate.ready.as_ref().filter(|(k, _)| *k == key).map(|(_, own)| own)
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, state: &mut State) {
        let narrow = bar.width() < game_ui::NARROW;
        let seat: Option<Option<String>> = if state.model_colour().is_some() { Some(state.client.is_some().then(|| state.model_name())) } else { None };
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let live = !state.finished();
        let person = state.person;
        let may_take_back = live
            && state.you.is_none()
            && match state.opponent {
                Opponent::Person => !state.game.moves().is_empty(),
                Opponent::Model => state.game.moves().iter().any(|m| m.colour == person),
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
        let (mut next_opponent, mut next_colour, mut next_size, mut next_handicap) = (self.next_opponent, self.next_colour, self.next_size, self.next_handicap);

        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Icon::new("contrast").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Go").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "go", "Go", model.as_deref(), Some(you.as_deref()), narrow);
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
                            .add(Text::new("You play").style(TextStyle::Caption))
                            .add(Segmented::new(&mut next_colour).item(ColourChoice::Black, "Black").item(ColourChoice::White, "White").icon_item(ColourChoice::Either, "dice", "Either"));
                    }
                    column
                        .add(Text::new("Board").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_size).item(9, "9").item(13, "13").item(19, "19"))
                        .add(Text::new("Handicap stones for Black").style(TextStyle::Caption))
                        .add(
                            Segmented::new(&mut next_handicap)
                                .item(0, "0")
                                .item(2, "2")
                                .item(3, "3")
                                .item(4, "4")
                                .item(5, "5")
                                .item(6, "6")
                                .item(7, "7")
                                .item(8, "8")
                                .item(9, "9"),
                        )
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
        self.next_colour = next_colour;
        self.next_size = next_size;
        self.next_handicap = next_handicap;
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
            let person = match (self.next_opponent, self.next_colour) {
                (Opponent::Person, _) | (_, ColourChoice::Black) => Stone::Black,
                (_, ColourChoice::White) => Stone::White,
                (_, ColourChoice::Either) => {
                    if game_luck::coin() {
                        Stone::Black
                    } else {
                        Stone::White
                    }
                }
            };
            state.new_game(self.next_opponent, person, self.next_size, self.next_handicap);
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
        let mine = if model { state.person } else { state.game.to_move() };
        let line = if model { format!("{} wins this game.", state.model_name()) } else { format!("{} resigns and the other side wins.", state.side_name(mine)) };
        let answer = Dialog::new(resign_id()).icon("flag").title("Resign this game?").text(&line).danger(true).confirm("Resign").cancel("Keep playing").show(ui.ctx());
        game_ui::on_top(ui.ctx(), resign_id());
        if answer == Some(Answer::Confirm) {
            state.resign(mine);
        }
    }

    // ---- the board ----

    /// The stones as they are shown: the moves not yet seen taken back off a copy of the board.
    fn display(&self, state: &State, now: f64) -> Display {
        let moves = state.game.moves();
        let mut stones = state.game.board().clone();
        let placed = self.shown.placed().min(moves.len());
        for played in moves[placed..].iter().rev() {
            if let Move::Play(p) = played.mv {
                stones.set(p, None);
            }
            for c in &played.captured {
                stones.set(*c, Some(played.colour.other()));
            }
        }
        let mut fading = Vec::new();
        for (i, played) in moves.iter().enumerate().take(placed).skip(self.shown.done().min(placed)) {
            let left = self.shown.taking(i, now).map_or(1.0, |t| 1.0 - t);
            fading.extend(played.captured.iter().map(|c| (*c, played.colour.other(), left)));
        }
        let coming = moves.get(placed).and_then(|m| match m.mv {
            Move::Play(p) => self.shown.placing(placed, now).map(|t| (p, m.colour, t)),
            Move::Pass => None,
        });
        Display { stones, fading, coming }
    }

    /// The board in `work`, its ground painted over all of `back`.
    fn work(&mut self, ui: &mut Ui, look: &Look, back: Rect, work: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(back, 0.0, mix(mix(t.bg, Color32::BLACK, 0.035), mix(t.bg, Color32::BLACK, 0.22), look.night));
        let n = state.game.n();
        let board = layout::board(work, n);
        self.ensure_sprites(ui, n, &board);
        let now = ui.input(|i| i.time);
        let settled = self.shown.is_idle();
        let middle = board.rect().center();
        let result = (state.finished() && !self.result_closed && settled).then(|| Rect::from_center_size(middle, vec2(320.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui.ctx().animate_value_with_time(Id::unique("agon-go-depth"), goal, fade).clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let counting = state.game.counting().is_some();
        let response = ui.interact(work, Id::unique("agon-go-board"), Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Image, true, if counting { "The board: click a chain to mark it dead or alive" } else { "The board: click a point to play there" })
        });

        let ease = depth * depth * (3.0 - 2.0 * depth);
        let reach = set3d::reach(n);
        let unit = board.cell();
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
            camera.fit_box(reach, TALLEST, reach, 1.06);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            camera
        });
        let to_point = |p: Pos2| -> Option<Point> {
            match camera {
                Some(cam) => cam.pick((p.x - work.left()) / work.width(), (p.y - work.top()) / work.height(), 0.0).and_then(|w| set3d::point_under(n, w)),
                None => board.point_at(p),
            }
        };

        // The faint stone under the pointer: a legal point, on the person's move.
        let pointer = response.hover_pos().filter(|p| !result.is_some_and(|r| r.contains(*p)));
        let turn = state.game.turn();
        let hover = pointer
            .filter(|_| settled && state.board_may_play())
            .and_then(to_point)
            .filter(|p| turn.is_some_and(|c| state.game.stone(*p).is_none() && state.game.legal(c, *p).is_ok()));
        self.hover = hover;
        // The chain a click would mark, during the count.
        let chain: Vec<Point> = pointer
            .filter(|_| settled && state.board_may_count())
            .and_then(to_point)
            .and_then(|p| state.game.board().chain(p))
            .map(|c| c.stones)
            .unwrap_or_default();
        let named = pointer.and_then(to_point);
        self.label = named;

        let display = self.display(state, now);
        let dead: BTreeSet<Point> = state.game.count().map(|c| c.dead.clone()).unwrap_or_default();
        let score = state.game.count().map(|_| state.game.score());
        let own = (self.estimate_on && score.is_none() && !state.finished()).then(|| self.estimate_for(ui.ctx(), state).cloned()).flatten();

        if let Some(cam) = camera {
            let mut placed: Vec<PlacedStone> = Vec::new();
            for p in display.stones.points() {
                if let Some(colour) = display.stones.at(p) {
                    placed.push(PlacedStone { at: p, colour, fade: if dead.contains(&p) { 0.62 } else { 0.0 }, lift: 0.0 });
                }
            }
            for (p, colour, left) in &display.fading {
                placed.push(PlacedStone { at: *p, colour: *colour, fade: 1.0 - left, lift: 0.0 });
            }
            if let Some((p, colour, t)) = display.coming {
                placed.push(PlacedStone { at: p, colour, fade: 0.0, lift: (1.0 - settle(t)) * 0.8 });
            }
            let scale = ui.ctx().pixels_per_point();
            let (w, h) = ((work.width() * scale).round() as u32, (work.height() * scale).round() as u32);
            if let Some(v) = self.view3d.as_mut() {
                let scene = v.set.scene(n, &placed, cam);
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
                self.paint_flat(ui, &board, state, &display, &dead, flat);
            }
            // The flat view's cues, laid on the set: owner squares, the estimate, the faint
            // stone, the chain a click would mark, the last move's ring.
            let screen = |w: Vec3| -> Pos2 {
                let (px, py) = cam.project(w);
                pos2(work.left() + px * work.width(), work.top() + py * work.height())
            };
            let ring = |p: Point, h: f32, r: f32| -> Vec<Pos2> {
                let centre = set3d::world(n, p, h);
                (0..28).map(|i| {
                    let a = i as f32 / 28.0 * std::f32::consts::TAU;
                    screen(centre + game_3d::vec3(r * a.cos(), 0.0, r * a.sin()))
                })
                .collect()
            };
            let square = |p: Point, side: f32| -> Vec<Pos2> {
                let c = set3d::world(n, p, 0.01);
                let s = side / 2.0;
                [(-s, -s), (s, -s), (s, s), (-s, s)].iter().map(|(dx, dz)| screen(c + game_3d::vec3(*dx, 0.0, *dz))).collect()
            };
            let painter = ui.painter();
            let owner_of = |p: Point| -> Option<(Stone, f32)> {
                if let Some(score) = &score {
                    let bare = state.game.stone(p).is_none() || dead.contains(&p);
                    return bare.then(|| score.owner(p)).flatten().map(|s| (s, 1.0));
                }
                own.as_ref().and_then(|o| estimate_square(o.at(p), state.game.stone(p)))
            };
            for p in display.stones.points() {
                if let Some((s, a)) = owner_of(p) {
                    let (fill, edge) = square_colours(s, a);
                    painter.add(egui::Shape::convex_polygon(square(p, 0.28), fill, Stroke::new(1.0, edge)));
                }
            }
            if let (Some(p), Some(c)) = (hover, turn) {
                let fill = if c == Stone::Black { colour32(BLACK) } else { colour32(WHITE) };
                painter.add(egui::Shape::convex_polygon(ring(p, STONE_H * 0.5, 0.45), fill.gamma_multiply(0.5), Stroke::NONE));
            }
            for p in &chain {
                painter.add(egui::Shape::closed_line(ring(*p, STONE_H, 0.4), Stroke::new(2.0, colour32(MARK))));
            }
            if settled && let Some(p) = state.game.last() {
                painter.add(egui::Shape::closed_line(ring(p, STONE_H + 0.002, 0.24), Stroke::new(crate::picture::ring_width(unit), colour32(MARK))));
            }
            if response.dragged() && depth > 0.6 {
                let by = response.drag_delta();
                self.spin -= by.x * 0.008;
                self.tilt = (self.tilt + by.y * 0.004).clamp(-0.3, 0.5);
                ui.ctx().request_repaint();
            }
        } else {
            self.paint_flat(ui, &board, state, &display, &dead, 1.0);
            let painter = ui.painter();
            let cell = board.cell();
            // The count's owners, or the estimate when it is on.
            for p in display.stones.points() {
                let owner = match &score {
                    Some(score) => {
                        let bare = state.game.stone(p).is_none() || dead.contains(&p);
                        bare.then(|| score.owner(p)).flatten().map(|s| (s, 1.0))
                    }
                    None => own.as_ref().and_then(|o| estimate_square(o.at(p), state.game.stone(p))),
                };
                if let Some((s, a)) = owner {
                    let (fill, edge) = square_colours(s, a);
                    let r = Rect::from_center_size(board.centre(p), Vec2::splat(cell * 0.28));
                    painter.rect_filled(r, 0.0, fill);
                    if s == Stone::White {
                        painter.rect_stroke(r, 0.0, Stroke::new((cell * 0.036).max(0.8), edge), StrokeKind::Inside);
                    }
                }
            }
            if let (Some(p), Some(c), Some(sprites)) = (hover, turn, &self.sprites) {
                let tex = if c == Stone::Black { &sprites.black } else { &sprites.white };
                let size = tex.resolution_vec2() / ui.ctx().pixels_per_point();
                painter.image(tex.id(), Rect::from_center_size(board.centre(p), size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(115));
            }
            for p in &chain {
                painter.circle_stroke(board.centre(*p), cell * 0.5, Stroke::new(2.0, colour32(MARK)));
            }
            if settled && let Some(p) = state.game.last() {
                painter.circle_stroke(board.centre(p), cell * 0.24, Stroke::new(crate::picture::ring_width(cell), colour32(MARK)));
            }
        }
        // Who passed last, while play goes on.
        if settled && turn.is_some() && state.game.moves().last().is_some_and(|m| m.mv == Move::Pass) {
            let who = state.game.moves().last().map(|m| m.colour).unwrap_or(Stone::Black);
            let words = format!("{} passed", state.side_name(who));
            // In the gap above the board, clear of the coordinates.
            let galley = ui.painter().layout_no_wrap(words, TextStyle::Caption.font_id(), t.text);
            let size = galley.size() + vec2(20.0, 8.0);
            let y = ((work.top() + board.rect().top()) / 2.0).max(work.top() + size.y / 2.0 + 1.0);
            let r = Rect::from_center_size(pos2(board.rect().center().x, y), size);
            floating(ui, look, r, r.height() / 2.0, Role::Surface, 0.5);
            ui.painter().galley(r.min + vec2(10.0, 4.0), galley, t.text);
        }
        if let (Some(c), Some(p)) = (named, pointer) {
            let galley = ui.painter().layout_no_wrap(c.to_string(), FontId::proportional(12.0), Color32::WHITE);
            let r = Rect::from_min_size(p + vec2(14.0, 12.0), galley.size() + vec2(12.0, 6.0));
            ui.painter().rect_filled(r, r.height() / 2.0, Color32::from_rgba_unmultiplied(20, 22, 26, 210));
            ui.painter().galley(r.min + vec2(6.0, 3.0), galley, Color32::WHITE);
        }
        if response.clicked() {
            if let Some(p) = hover {
                state.board_play(Move::Play(p));
            } else if let Some(p) = chain.first() {
                state.board_mark(*p);
            }
        }
        if let Some(r) = result {
            self.result_card(ui, look, r, state);
        }
    }

    /// The board flat: the kaya with its coordinates, the stones, those fading off, the one
    /// coming down.
    fn paint_flat(&self, ui: &Ui, board: &Board, state: &State, display: &Display, dead: &BTreeSet<Point>, alpha: f32) {
        let Some(sprites) = &self.sprites else { return };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = |a: f32| Color32::from_white_alpha((alpha * a * 255.0).round() as u8);
        let ppp = ui.ctx().pixels_per_point();
        let painter = ui.painter();
        painter.image(sprites.board.id(), board.rect(), uv, tint(1.0));
        let n = state.game.n();
        let cell = board.cell();
        let ink = colour32(COORD).gamma_multiply(alpha);
        for i in 0..n {
            let x = board.centre(Point { col: i, row: 0 }).x;
            painter.text(pos2(x, board.g.y0 + cell * 0.4), Align2::CENTER_CENTER, (LETTERS[usize::from(i)] as char).to_string(), FontId::proportional((cell * 0.36).clamp(8.0, 15.0)), ink);
            let y = board.centre(Point { col: 0, row: i }).y;
            painter.text(pos2(board.g.x0 + cell * 0.38, y), Align2::CENTER_CENTER, (i + 1).to_string(), FontId::proportional((cell * 0.34).clamp(8.0, 14.0)), ink);
        }
        let draw = |c: Pos2, colour: Stone, scale: f32, a: f32| {
            let tex = if colour == Stone::Black { &sprites.black } else { &sprites.white };
            let size = tex.resolution_vec2() / ppp * scale;
            painter.image(tex.id(), Rect::from_center_size(c, size), uv, tint(a));
        };
        for p in display.stones.points() {
            if let Some(colour) = display.stones.at(p) {
                draw(board.centre(p), colour, 1.0, if dead.contains(&p) { FADED } else { 1.0 });
            }
        }
        for (p, colour, left) in &display.fading {
            draw(board.centre(*p), *colour, 1.0, *left);
        }
        if let Some((p, colour, t)) = display.coming {
            draw(board.centre(p), colour, 1.12 - 0.12 * settle(t), (t * 2.5).min(1.0));
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let wins = |who: String| if who == "You" { "You win".to_owned() } else { format!("{who} wins") };
        let (title, line, icon) = match state.game.outcome() {
            Some(Outcome::Counted { winner, by }) => {
                let score = state.game.score();
                (
                    format!("{} by {}", wins(state.side_name(winner)), fmt_margin(by)),
                    format!("Black {} · White {} + {}", score.area(Stone::Black), score.area(Stone::White), score.komi),
                    "trophy",
                )
            }
            Some(Outcome::Resigned(c)) => (wins(state.side_name(c.other())), "By resignation".to_owned(), "flag"),
            None => ("Stopped".to_owned(), "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-go-result"), Sense::click());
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
            let (opponent, person, n, h) = (state.opponent, state.person, state.game.n(), state.game.handicap());
            state.new_game(opponent, person, n, h);
        }
    }

    // ---- the panel ----

    /// The side on the upper card: the model's (or White between two people).
    fn upper(state: &State) -> Stone {
        match state.opponent {
            Opponent::Model => state.person.other(),
            Opponent::Person => Stone::White,
        }
    }

    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, t.line));
        let inner = panel.shrink(16.0);
        let upper = Self::upper(state);
        let reveal = self.reveal && state.model_colour() == Some(upper);
        let first = Rect::from_min_size(inner.min, vec2(inner.width(), if reveal { 178.0 } else { 100.0 }));
        let second = Rect::from_min_size(pos2(inner.left(), first.bottom() + 12.0), vec2(inner.width(), 100.0));
        self.player_card(ui, look, first, state, upper);
        self.player_card(ui, look, second, state, upper.other());
        let mut top = second.bottom() + 12.0;
        if state.game.count().is_some() {
            let card = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), count_height(state)));
            self.count_card(ui, look, card, state);
            top = card.bottom() + 12.0;
        } else if !state.finished() {
            let row = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), 44.0));
            self.play_buttons(ui, row, state, ControlSize::Large);
            let line = Rect::from_min_size(pos2(inner.left(), row.bottom() + 8.0), vec2(inner.width(), 24.0));
            self.status_line(ui, look, line, state);
            top = line.bottom() + 12.0;
        }
        let moves = Rect::from_min_max(pos2(inner.left(), top), inner.max);
        if moves.height() >= 80.0 {
            self.move_list(ui, look, moves, state);
        }
    }

    /// Pass and the Estimate toggle, side by side in `row`.
    fn play_buttons(&mut self, ui: &mut Ui, row: Rect, state: &mut State, size: ControlSize) {
        let may = state.board_may_play() && self.shown.is_idle();
        let half = (row.width() - 8.0) / 2.0;
        let left = Rect::from_min_size(row.min, vec2(half, row.height()));
        let right = Rect::from_min_size(pos2(row.left() + half + 8.0, row.top()), vec2(half, row.height()));
        if put(ui, left, Button::secondary("Pass").icon("skip-next").size(size).min_width(half).enabled(may)).clicked() {
            state.board_play(Move::Pass);
        }
        let on = self.estimate_on;
        let button = if on { Button::new("Estimate") } else { Button::secondary("Estimate") };
        let response = put(ui, right, button.icon("chart-heatmap").size(size).min_width(half));
        if response.clicked() {
            self.estimate_on = !on;
        }
    }

    /// Who is thinking, or whose move it is.
    fn status_line(&self, ui: &mut Ui, look: &Look, line: Rect, state: &State) {
        let t = look.tokens;
        let Some(turn) = state.game.turn() else { return };
        let model = state.model_colour() == Some(turn);
        let words = if model {
            format!("{} is thinking", state.model_name())
        } else if state.you.is_some() && turn == state.person {
            format!("{} is thinking for you", state.you_name())
        } else if state.opponent == Opponent::Model {
            "Your move".to_owned()
        } else {
            format!("{} to move", turn.title())
        };
        let thinking = model || (state.you.is_some() && turn == state.person);
        let mut child = ui.new_child(UiBuilder::new().max_rect(line));
        child.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if thinking {
                ui.add(Loader::new().size(14.0).label("Thinking"));
            }
            ui.add(Text::new(&words).style(TextStyle::Label).colour(t.muted));
        });
    }

    /// The count: the score with this marking, who wins, how to change it, Accept and Play on.
    fn count_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        surface(ui, look, card, 18.0, Role::Surface, 0.5);
        let score = state.game.score();
        let line = format!("Black {} · White {} + {}", score.area(Stone::Black), score.area(Stone::White), score.komi);
        let who = state.side_name(score.winner());
        let wins = if who == "You" { format!("You win by {}", fmt_margin(score.margin())) } else { format!("{who} wins by {}", fmt_margin(score.margin())) };
        let open = state.game.counting().is_some();
        let may = state.board_may_count();
        let accepted = state.board_accepted();
        let model_accepted = state.model_colour().is_some_and(|m| state.game.counting().is_some_and(|c| c.accepted[m.index()]));
        let hint = if !open {
            "The final count".to_owned()
        } else if state.you.is_some() {
            format!("{} is counting for you", state.you_name())
        } else {
            "Click a group to mark it dead or alive".to_owned()
        };
        let (mut accept, mut resume) = (false, false);
        let model_name = state.model_name();
        let mut child = ui.new_child(UiBuilder::new().max_rect(card));
        let mut column = Column::new()
            .gap(Space::S8)
            .padding(Space::S16)
            .align(Align::Stretch)
            .add(Text::new(&line).style(TextStyle::Label))
            .add(Text::new(&wins).style(TextStyle::Label).colour(mark_ink(look)))
            .add(Text::new(&hint).style(TextStyle::Caption).colour(t.muted));
        if open && model_accepted {
            let words = format!("{model_name} accepts this count");
            column = column.add(Egui::new(move |ui| {
                ui.add(Badge::new(&words).tone(Tone::Good).icon("check").height(22.0));
            }));
        }
        if open {
            column = column.add(Egui::new(|ui| {
                let half = (ui.available_width() - 8.0) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let label = if accepted { "Accepted" } else { "Accept" };
                    if ui.add(Button::new(label).icon("check").size(ControlSize::Medium).min_width(half).enabled(may && !accepted)).clicked() {
                        accept = true;
                    }
                    if ui.add(Button::secondary("Play on").icon("play").size(ControlSize::Medium).min_width(half).enabled(may)).clicked() {
                        resume = true;
                    }
                });
            }));
        }
        column.show(&mut child);
        if accept {
            state.board_accept();
        }
        if resume {
            state.board_resume();
        }
    }

    /// Without the panel, Pass and Estimate (or the count) stand in the `column` beside the
    /// board.
    fn floating_controls(&mut self, ui: &mut Ui, look: &Look, column: Rect, state: &mut State) {
        let width = column.width() - 16.0;
        if state.game.count().is_some() {
            let card = Rect::from_min_size(pos2(column.left(), column.top() + 24.0), vec2(width, count_height(state)));
            floating(ui, look, card, 18.0, Role::Surface, 1.0);
            self.count_card(ui, look, card, state);
        } else if !state.finished() {
            let row = Rect::from_min_size(pos2(column.left(), column.top() + 24.0), vec2(width, 40.0));
            self.play_buttons(ui, row, state, ControlSize::Medium);
            let line = Rect::from_min_size(pos2(column.left(), row.bottom() + 8.0), vec2(width, 24.0));
            self.status_line(ui, look, line, state);
        }
    }

    fn player_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State, colour: Stone) {
        let t = look.tokens;
        let model = state.model_colour() == Some(colour);
        let live = !state.finished();
        let to_move = live && state.game.turn() == Some(colour);
        let fill = surface(ui, look, card, 18.0, Role::Surface, if to_move { 0.6 } else { 0.25 }).fill;
        if to_move {
            ui.painter().rect_stroke(card, 18.0, Stroke::new(2.0, colour32(MARK)), StrokeKind::Inside);
        }
        let name = state.side_name(colour);
        let name = if name.chars().count() > 18 { name.chars().take(17).chain(['…']).collect() } else { name };
        let present = state.model_present();
        let won = match state.game.outcome() {
            Some(Outcome::Counted { winner, .. }) => winner == colour,
            Some(Outcome::Resigned(r)) => r != colour,
            None => false,
        };
        let status: &str = if !live {
            ""
        } else if model && state.client.is_none() {
            "Not connected"
        } else if model && !present {
            "Away"
        } else if state.game.counting().is_some() {
            let accepted = state.game.counting().is_some_and(|c| c.accepted[colour.index()]);
            if accepted { "Accepts the count" } else { "Counting" }
        } else if model && to_move {
            "Thinking"
        } else if to_move {
            "To move"
        } else {
            "Waiting"
        };
        let captured = format!("Captured {}", state.game.captures(colour));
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
                            .add(Row::new().gap(Space::S8).align(Align::Center).add(Text::new(&name).style(TextStyle::Label)).add(Egui::new(|ui| {
                                let (r, response) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                paint_dot(ui.painter(), r.center(), 6.5, colour, look);
                                let label = if colour == Stone::Black { "plays black" } else { "plays white" };
                                response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, label));
                            })))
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
                    .add(Badge::new(&captured).icon("contrast").height(24.0))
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
        egui::ScrollArea::vertical().id_salt("agon-go-moves").auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(body.width(), moves.len() as f32 * row_height), Sense::hover());
            for (i, played) in moves.iter().enumerate() {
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
                put(ui, text_at(line.left() + 18.0, 30.0, 11.5), Text::new(&(i + 1).to_string()).style(TextStyle::Caption).colour(quiet));
                paint_dot(ui.painter(), pos2(line.left() + 56.0, mid), 5.5, played.colour, look);
                let who = state.side_name(played.colour);
                let who: String = if who.chars().count() > 10 { who.chars().take(9).chain(['…']).collect() } else { who };
                put(ui, text_at(line.left() + 68.0, 82.0, 13.0), Text::new(&who).style(TextStyle::Caption).colour(quiet));
                put(ui, text_at(line.left() + 152.0, 56.0, 13.0), Text::new(&played.mv.to_string()).style(TextStyle::Label));
                if !played.captured.is_empty() {
                    let taken = format!("takes {}", played.captured.len());
                    put(ui, text_at(line.left() + 212.0, line.width() - 222.0, 11.5), Text::new(&taken).style(TextStyle::Caption).colour(quiet));
                }
            }
        });
    }
}

/// How tall the count's card stands.
fn count_height(state: &State) -> f32 {
    let open = state.game.counting().is_some();
    let model_accepted = state.model_colour().is_some_and(|m| state.game.counting().is_some_and(|c| c.accepted[m.index()]));
    let mut h = 16.0 + 18.0 + 8.0 + 18.0 + 8.0 + 16.0 + 16.0;
    if open {
        h += 8.0 + 40.0;
    }
    if open && model_accepted {
        h += 8.0 + 22.0;
    }
    h
}

/// The estimate's faint square on a point: on an empty point its likely owner's; on a stone,
/// only when the other side likely owns it (a stone likely to die). None when unclear.
fn estimate_square(value: f32, stone: Option<Stone>) -> Option<(Stone, f32)> {
    let owner = if value > 0.0 { Stone::Black } else { Stone::White };
    let strength = value.abs();
    match stone {
        None if strength > 0.2 => Some((owner, 0.25 + 0.4 * strength)),
        Some(s) if s != owner && strength > 0.35 => Some((owner, 0.25 + 0.4 * strength)),
        _ => None,
    }
}

/// A small stone of `colour` beside a name, lit from the upper left like the board's: slate
/// with its sheen (which shows it on a dark card), or shell with a thin rim by day.
fn paint_dot(painter: &egui::Painter, centre: Pos2, r: f32, colour: Stone, look: &Look) {
    match colour {
        Stone::Black => {
            painter.circle_filled(centre, r, mix(colour32(BLACK), colour32(BLACK_HI), 0.25 + 0.35 * look.night));
            painter.circle_filled(centre - vec2(r * 0.3, r * 0.35), r * 0.45, colour32(BLACK_HI).gamma_multiply(0.55));
        }
        Stone::White => {
            painter.circle(centre, r, colour32(WHITE), Stroke::new(1.0, colour32(LINE).gamma_multiply(0.55 * (1.0 - look.night))));
        }
    }
}

/// An owner square's fill and edge at `alpha`.
fn square_colours(owner: Stone, alpha: f32) -> (Color32, Color32) {
    match owner {
        Stone::Black => (colour32(BLACK).gamma_multiply(alpha), Color32::TRANSPARENT),
        Stone::White => (colour32(WHITE).gamma_multiply(alpha), colour32(LINE).gamma_multiply(alpha)),
    }
}

fn resign_id() -> Id {
    Id::unique("agon-go-resign")
}
