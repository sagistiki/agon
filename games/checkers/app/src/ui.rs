//! The checkers screen: the bar across the top, the board (flat or in 3D), and beside it
//! the two players with the moves between them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use checkers_core::{Ending, Game, Move, Piece, Rules, Side, Square};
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

use crate::layout::{FRAME, OUTER, centre, square_at};
use crate::motion::{Act, Cue, Shown, seconds};
use crate::picture::{self, INK, INK_EDGE, IVORY, IVORY_EDGE, View};
use crate::session::{Event, Opponent, Session, State};
use crate::set3d::{self, CheckersSet, Marks, Moving, REACH, TALLEST, on_square};

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
/// What the board gives up at the top while a model plays for the person: the banner's
/// 54 points and a little more, so no square hides behind it.
const FOR_YOU_ROOM: f32 = 44.0;

/// The side the person takes in the next game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SideChoice {
    White,
    Black,
    Either,
}

/// The piece pictures at one size: white man, white king, black man, black king.
struct Sprites([egui::TextureHandle; 4]);

impl Sprites {
    fn of(&self, piece: Piece) -> &egui::TextureHandle {
        &self.0[piece.side as usize * 2 + usize::from(piece.king)]
    }
}

struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: CheckersSet,
    texture: Option<egui::TextureId>,
}

pub struct CheckersUi {
    pub session: Session,
    pub sounds: Sounds,
    mode: Mode,
    /// The squares of the move being made by hand: the piece's square, then each landing chosen.
    chosen: Vec<Square>,
    /// The game as it is shown: a moment behind, so every move is seen happening.
    shown: Shown,
    /// Whether the screen has caught up with the game it opened on (what happened before it
    /// opened is not replayed).
    caught_up: bool,
    /// The game ended: its last chord waits until the last piece is down.
    end_waits: bool,
    sprites: Option<(u32, Sprites)>,
    /// The flat board's picture, and what it was drawn for.
    flat: Option<((u64, u32), egui::TextureHandle)>,
    view3d: Option<View3d>,
    three_d: bool,
    spin: f32,
    tilt: f32,
    next_opponent: Opponent,
    next_side: SideChoice,
    next_rules: Rules,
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
fn small_piece(ui: &Ui, centre: Pos2, radius: f32, side: Side) {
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

impl CheckersUi {
    pub fn new(session: Session, sounds: Sounds) -> CheckersUi {
        CheckersUi {
            session,
            sounds,
            mode: Mode::System,
            chosen: Vec::new(),
            shown: Shown::new(),
            end_waits: false,
            caught_up: false,
            sprites: None,
            flat: None,
            view3d: None,
            three_d: false,
            spin: -0.55,
            tilt: 0.1,
            next_opponent: Opponent::Model,
            next_side: SideChoice::White,
            next_rules: Rules::Flying,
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
        let set = CheckersSet::new(&mut renderer);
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
    /// The side whose first row is at the bottom.
    fn below(state: &State) -> Side {
        match state.opponent {
            Opponent::Model => state.person,
            Opponent::Person => Side::White,
        }
    }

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
        for cue in self.shown.advance(now, below, &state.game) {
            match cue {
                Cue::Lands { took, after } => self.sounds.play_after(
                    if took { Sound::Capture } else { Sound::Move },
                    Duration::from_secs_f32(after.max(0.0)),
                ),
                Cue::Crowned { after } => self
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
        if let Some(square) = state.want_press.take() {
            self.press(&mut state, square);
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

    /// Turns what the game did into things to show and hear, in order.
    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        for event in events {
            match event {
                Event::Moved(moved) => {
                    self.chosen.clear();
                    // What the other side did is shown slower, to be followed.
                    let own = !moved.by_model && state.opponent == Opponent::Model;
                    let act = Act::Move(moved);
                    let time = Self::pace(look, seconds(&act, own));
                    self.shown.push(act, time);
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::Started(board) => {
                    self.chosen.clear();
                    self.result_closed = false;
                    self.end_waits = false;
                    self.shown.restart(board);
                    self.sounds.play(Sound::Start);
                }
                Event::Ended(_) | Event::Stopped => {
                    self.chosen.clear();
                    self.result_closed = false;
                    self.end_waits = true;
                }
                Event::TookBack(undone) => {
                    self.chosen.clear();
                    for moved in undone {
                        let act = Act::Back(moved);
                        let time = Self::pace(look, seconds(&act, true));
                        self.shown.push(act, time);
                    }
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

    /// The piece pictures at `unit` pixels a square, drawn once per size.
    fn sprites(&mut self, ui: &Ui, unit: f32) -> &Sprites {
        let scale = ui.ctx().pixels_per_point();
        let px = (unit * scale).round().max(4.0) as u32;
        if self.sprites.as_ref().is_none_or(|(at, _)| *at != px) {
            let load = |piece: Piece| {
                let pixmap = picture::piece_sprite(piece, px as f32);
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [pixmap.width() as usize, pixmap.height() as usize],
                    pixmap.data(),
                );
                ui.ctx().load_texture("agon-checkers-piece", image, egui::TextureOptions::LINEAR)
            };
            let sprites = Sprites([
                load(Piece::man(Side::White)),
                load(Piece::king(Side::White)),
                load(Piece::man(Side::Black)),
                load(Piece::king(Side::Black)),
            ]);
            self.sprites = Some((px, sprites));
        }
        &self.sprites.as_ref().expect("just made").1
    }

    /// The pieces leaving and the piece in the air, over the flat board whose squares start
    /// at `origin`, `alpha` of their full strength.
    fn paint_moving_flat(&mut self, ui: &Ui, origin: Pos2, unit: f32, below: Side, alpha: f32, now: f64) {
        if alpha <= 0.0 {
            return;
        }
        let leaving = self.shown.leaving(now);
        let flying = self.shown.flying(now);
        let sprites = self.sprites(ui, unit);
        let painter = ui.painter();
        let at = |x: f32, y: f32| origin + vec2(x * unit, y * unit);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for gone in &leaving {
            let (x, y) = centre(gone.square, below);
            let size = unit * picture::SPRITE * (0.7 + 0.3 * gone.shown);
            painter.image(
                sprites.of(gone.piece).id(),
                Rect::from_center_size(at(x, y), Vec2::splat(size)),
                uv,
                Color32::from_white_alpha((alpha * gone.shown * 255.0) as u8),
            );
        }
        if let Some(f) = flying {
            // Higher in its hop: a little larger, its shadow further below.
            painter.add(egui::Shape::ellipse_filled(
                at(f.x, f.y) + vec2(unit * 0.04, unit * (0.06 + 0.06 * f.height)),
                vec2(unit * 0.38, unit * 0.36),
                Color32::from_black_alpha((alpha * (56.0 - 14.0 * f.height)) as u8),
            ));
            // Lifted only a little, as a chess piece glides: it slides to its place.
            let size = unit * picture::SPRITE * (1.0 + 0.10 * f.height);
            painter.image(
                sprites.of(f.piece).id(),
                Rect::from_center_size(at(f.x, f.y) - vec2(0.0, unit * 0.08 * f.height), Vec2::splat(size)),
                uv,
                Color32::from_white_alpha((alpha * 255.0) as u8),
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
        // Something of the person's own to take back.
        let may_take_back = live
            && state.you.is_none()
            && match state.opponent {
                Opponent::Person => !state.game.history().is_empty(),
                Opponent::Model => state.game.history().iter().any(|p| p.side == state.person),
            };
        let has_turns = !state.game.history().is_empty();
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
        let (mut next_opponent, mut next_side, mut next_rules) =
            (self.next_opponent, self.next_side, self.next_rules);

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
            .add(Icon::new("layers").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Checkers").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "checkers", "Checkers", model.as_deref(), Some(you.as_deref()), narrow);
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
                                .item(SideChoice::White, "White")
                                .item(SideChoice::Black, "Black")
                                .icon_item(SideChoice::Either, "dice", "Either"),
                        )
                        .add(Text::new("Kings").style(TextStyle::Caption))
                        .add(
                            Segmented::new(&mut next_rules)
                                .item(Rules::Flying, "Flying")
                                .item(Rules::English, "Short"),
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
        self.next_rules = next_rules;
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
        state.new_game(self.next_opponent, person, Game::new(self.next_rules));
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

    // ---- the board ----

    /// The legal moves that begin with the squares chosen so far.
    fn following(&self, state: &State) -> Vec<Move> {
        if self.chosen.is_empty() {
            return Vec::new();
        }
        state
            .game
            .legal_moves()
            .into_iter()
            .filter(|m| m.path.len() > self.chosen.len() && m.path.starts_with(&self.chosen))
            .collect()
    }

    /// Where the chosen piece may land next, and whether that hop takes.
    fn targets(&self, state: &State) -> Vec<(Square, bool)> {
        let mut out: Vec<(Square, bool)> = Vec::new();
        for m in self.following(state) {
            let next = m.path[self.chosen.len()];
            if !out.iter().any(|(sq, _)| *sq == next) {
                out.push((next, m.is_capture()));
            }
        }
        out
    }

    /// A press on a square: pick a piece up, choose where it lands (hop by hop for a capture of
    /// several pieces), or let go of it.
    fn press(&mut self, state: &mut State, square: Square) {
        if !state.board_may_move() {
            return;
        }
        let turn = state.game.turn();
        if !self.chosen.is_empty() {
            if self.chosen.len() == 1 && self.chosen[0] == square {
                self.chosen.clear();
                return;
            }
            if self.targets(state).iter().any(|(sq, _)| *sq == square) {
                self.chosen.push(square);
                let done = state.game.legal_moves().into_iter().find(|m| m.path == self.chosen);
                if let Some(mv) = done {
                    self.chosen.clear();
                    state.board_move(&mv);
                }
                return;
            }
        }
        let own = state.game.board().at(square).is_some_and(|p| p.side == turn);
        let movable = state.game.legal_moves().iter().any(|m| m.from() == square);
        if movable && (self.chosen.len() <= 1) {
            self.chosen = vec![square];
        } else if own || !self.chosen.is_empty() {
            // A piece that may not move now (another must take), or a square it cannot reach.
            self.sounds.play(Sound::Illegal);
            if self.chosen.len() <= 1 {
                self.chosen.clear();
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
        let unit = (room.width().min(room.height()) / OUTER).max(8.0);
        let board = Rect::from_center_size(room.center().round(), Vec2::splat(OUTER * unit));
        let result = (state.finished() && !self.result_closed && self.shown.is_idle())
            .then(|| Rect::from_center_size(board.center(), vec2(300.0, 196.0)));
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        let fade_seconds = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui
            .ctx()
            .animate_value_with_time(Id::unique("agon-checkers-depth"), goal, fade_seconds)
            .clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        let below = Self::below(state);
        let now = ui.input(|i| i.time);
        // The marks only once everything shown has come to rest: they belong to the game's board.
        let settled = self.shown.is_idle();
        if !settled || !state.board_may_move() {
            self.chosen.clear();
        }
        let targets = if settled { self.targets(state) } else { Vec::new() };

        let response = ui.interact(work, Id::unique("agon-checkers-board"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "The checkers board"));
        let mut pressed: Option<(f32, f32)> = None;

        // The flat board: drawn into a picture whenever what rests on it changes.
        let pixels = (board.width() * ui.ctx().pixels_per_point()).round().clamp(64.0, 4096.0) as u32;
        let key = (self.shown.revision, pixels);
        if self.flat.as_ref().is_none_or(|(k, _)| *k != key) {
            let view = View {
                last: self.shown.last,
                hidden: self.shown.hidden(),
            };
            let pixmap = picture::draw(&self.shown.board, below, &view, pixels, false);
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            let texture = ui.ctx().load_texture("agon-checkers", image, egui::TextureOptions::LINEAR);
            self.flat = Some((key, texture));
        }
        let origin = board.min + vec2(FRAME * unit, FRAME * unit);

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
            camera.fit(REACH, TALLEST, 1.07);
            camera.half_height = top_half + (camera.half_height - top_half) * ease;
            let marks = Marks {
                last: self.shown.last,
                chosen: self.chosen.first().copied(),
                targets: targets.clone(),
            };
            let moving = Moving {
                hidden: self.shown.hidden(),
                flying: self.shown.flying(now).map(|f| vec![(f.piece, f.solid)]).unwrap_or_default(),
                leaving: self
                    .shown
                    .leaving(now)
                    .iter()
                    .map(|l| (l.piece, on_square(l.square, below), l.shown))
                    .collect(),
            };
            let scale = ui.ctx().pixels_per_point();
            let (width, height) = (
                (work.width() * scale).round() as u32,
                (work.height() * scale).round() as u32,
            );
            if let Some(view) = self.view3d.as_mut() {
                let scene = view.set.scene(&self.shown.board, below, &moving, &marks, camera);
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
                    unit * 0.32 + grow,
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
            self.paint_moving_flat(ui, origin, unit, below, 1.0, now);
            let at = |sq: Square| {
                let (x, y) = centre(sq, below);
                origin + vec2(x * unit, y * unit)
            };
            // The chosen piece: a ring of the accent; the landings chosen so far: small dots.
            if let Some(&from) = self.chosen.first() {
                ui.painter().circle_stroke(
                    at(from),
                    unit * 0.43,
                    Stroke::new((unit * 0.07).max(2.0), t.accent),
                );
            }
            for &sq in self.chosen.iter().skip(1) {
                ui.painter().circle_filled(at(sq), unit * 0.12, t.accent);
            }
            for &(sq, takes) in &targets {
                let centre = at(sq);
                ui.painter().circle_filled(
                    centre,
                    unit * 0.17,
                    Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 210),
                );
                ui.painter()
                    .circle_stroke(centre, unit * 0.17, Stroke::new(1.5, Color32::WHITE));
                if takes {
                    ui.painter().circle_stroke(
                        centre,
                        unit * 0.4,
                        Stroke::new((unit * 0.06).max(2.0), t.accent),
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
            match square_at(x, y, below) {
                Some(square) => self.press(state, square),
                None => self.chosen.clear(),
            }
        }
        if let Some(card) = result {
            self.result_card(ui, look, card, state);
        }
    }

    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = match state.game.outcome() {
            Some(outcome) => match outcome.winner {
                Some(winner) => {
                    let who = Self::name_of(state, winner);
                    let wins = if who == "You" { "You win".to_owned() } else { format!("{who} wins") };
                    match outcome.ending {
                        Ending::Resignation => ("Resigned", wins, "flag"),
                        _ => ("Game over", wins, "trophy"),
                    }
                }
                None => (
                    "Draw",
                    match outcome.ending {
                        Ending::Repetition => "The same position a third time".to_owned(),
                        _ => "Forty moves each with nothing taken".to_owned(),
                    },
                    "contrast",
                ),
            },
            None => ("Stopped", "No result".to_owned(), "stop"),
        };
        ui.interact(card, Id::unique("agon-checkers-result"), Sense::click());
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
            let (opponent, person, rules) = (state.opponent, state.person, state.game.rules());
            state.new_game(opponent, person, Game::new(rules));
        }
    }

    // ---- the panel ----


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
            self.move_list(ui, look, turns, state);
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
        let won = state.game.outcome().is_some_and(|o| o.winner == Some(side));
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
        let (men, kings) = state.game.board().count(side);
        let pips = format!("{} pieces", men + kings);
        let off = kings;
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
                                        small_piece(ui, r.center(), 8.0, side);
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
        let history = state.game.history();
        let body = area.shrink2(vec2(0.0, 8.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        if history.is_empty() {
            let mut centre = child.new_child(UiBuilder::new().max_rect(Rect::from_center_size(
                body.center(),
                vec2(body.width() - 32.0, 20.0),
            )));
            centre.vertical_centered(|ui| {
                ui.add(Text::new("No moves yet").style(TextStyle::Caption).colour(t.muted));
            });
            return;
        }
        let row_height = 30.0;
        egui::ScrollArea::vertical()
            .id_salt("agon-checkers-moves")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    vec2(body.width(), history.len() as f32 * row_height),
                    Sense::hover(),
                );
                for (i, played) in history.iter().enumerate() {
                    let top = rect.top() + i as f32 * row_height;
                    let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                    if !ui.is_rect_visible(line) {
                        continue;
                    }
                    if i + 1 == history.len() {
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
                        Text::new(&format!("{}", i + 1)).style(TextStyle::Caption).colour(t.muted),
                    );
                    small_piece(ui, pos2(line.left() + 56.0, mid), 7.0, played.side);
                    put(
                        ui,
                        text_at(line.left() + 74.0, line.width() - 120.0, 13.0),
                        Text::new(&played.mv.to_string()).style(TextStyle::Label),
                    );
                    if played.mv.crowns {
                        Icon::new("crown").size(14.0).paint(
                            ui,
                            Rect::from_center_size(pos2(line.right() - 30.0, mid), Vec2::splat(14.0)),
                            mix(t.accent, t.text, 0.35),
                        );
                    }
                }
            });
    }
}

fn resign_id() -> Id {
    Id::unique("agon-checkers-resign")
}


#[cfg(test)]
mod tests {
    use super::*;

    fn sq(name: &str) -> Square {
        Square::parse(name).unwrap()
    }

    fn screen(board: checkers_core::Board, turn: Side, person: Side) -> CheckersUi {
        let session = Session::new();
        session.lock().new_game(
            Opponent::Model,
            person,
            Game::from_board(board, turn, Rules::Flying),
        );
        CheckersUi::new(session, Sounds::silent())
    }

    #[test]
    fn a_press_picks_a_piece_up_and_the_next_puts_it_down() {
        let mut ui = screen(checkers_core::Board::start(), Side::White, Side::White);
        let session = ui.session.clone();
        let mut state = session.lock();
        // A piece that cannot move chooses nothing.
        ui.press(&mut state, sq("a1"));
        assert!(ui.chosen.is_empty());
        ui.press(&mut state, sq("c3"));
        assert_eq!(ui.chosen, [sq("c3")]);
        let targets: Vec<Square> = ui.targets(&state).iter().map(|t| t.0).collect();
        assert_eq!(targets, [sq("d4"), sq("b4")]);
        // The same square again lets go of it; then pick it again and put it down.
        ui.press(&mut state, sq("c3"));
        assert!(ui.chosen.is_empty());
        ui.press(&mut state, sq("c3"));
        ui.press(&mut state, sq("d4"));
        assert_eq!(state.game.history().len(), 1);
        assert_eq!(state.game.history()[0].mv.to_string(), "c3-d4");
        // Now it is the model's move: presses do nothing.
        ui.press(&mut state, sq("e3"));
        assert!(ui.chosen.is_empty());
    }

    #[test]
    fn a_capture_of_several_pieces_is_made_hop_by_hop() {
        let mut board = checkers_core::Board::empty();
        board.put(sq("c3"), Some(Piece::man(Side::White)));
        board.put(sq("g3"), Some(Piece::man(Side::White)));
        for name in ["d4", "d6", "f6", "a7"] {
            board.put(sq(name), Some(Piece::man(Side::Black)));
        }
        let mut ui = screen(board, Side::White, Side::White);
        let session = ui.session.clone();
        let mut state = session.lock();
        // The piece that must not move (g3) is refused; c3 must take.
        ui.press(&mut state, sq("g3"));
        assert!(ui.chosen.is_empty());
        ui.press(&mut state, sq("c3"));
        assert_eq!(ui.targets(&state), [(sq("e5"), true)]);
        ui.press(&mut state, sq("e5"));
        assert_eq!(ui.chosen, [sq("c3"), sq("e5")]);
        let mut next: Vec<Square> = ui.targets(&state).iter().map(|t| t.0).collect();
        next.sort();
        assert_eq!(next, [sq("c7"), sq("g7")]);
        ui.press(&mut state, sq("g7"));
        assert_eq!(state.game.history()[0].mv.to_string(), "c3xe5xg7");
        assert!(ui.chosen.is_empty());
    }
}
