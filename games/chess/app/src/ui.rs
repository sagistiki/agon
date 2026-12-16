//! The whole screen: the bar across the top, the board, and beside it the two players with
//! the moves between them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use benthic::feedback::{Loader, Toast, Toasts};
use benthic::icon::{Icon, Variant};
use benthic::layout::{Align, Column, Egui, Row, Space, Spacer};
use benthic::navigation::{ToolButton, ToolSeparator, Toolbar};
use benthic::overlay::{self, Answer, Dialog, Menu, MenuItem, Popover, dropdown};
use benthic::palette::{Scheme, mix};
use benthic::people::Avatar;
use benthic::surface::{Role, floating, surface};
use benthic::text::{Text, TextStyle};
use benthic::theme::{Direction, Finish, Look, Mode, Theme};
use benthic::widgets::{
    Badge, Button, ButtonRole, ControlSize, IconButton, Segmented, Tone, tooltip,
};
use chess_core::{Color, DrawReason, Game, Outcome, Piece, PieceKind};
use egui::{Color32, Id, Rect, Sense, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};

use game_3d::camera::{ISOMETRIC, TOP};
use game_3d::{Camera, Renderer};

use crate::board::{self, BoardAction, BoardView};
use crate::set3d::{ChessSet, Marks, Palette, REACH, Standing, TALLEST, square_at, square_centre};
use crate::session::{Event, Opponent, Session, State};
use crate::sound::{Sound, Sounds};

/// The side the person takes in the next game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SideChoice {
    White,
    Black,
    Random,
}

/// The board in three dimensions: the renderer, the set, and the picture it draws into.
struct View3d {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: ChessSet,
    texture: Option<egui::TextureId>,
}

pub struct ChessUi {
    pub session: Session,
    pub sounds: Sounds,
    board: BoardView,
    flipped: bool,
    mode: Mode,
    /// The next game's settings, as the popover holds them.
    next_opponent: Opponent,
    next_side: SideChoice,
    /// The model's reasons are shown beside its name.
    reveal: bool,
    /// The card over the board at the game's end was closed.
    result_closed: bool,
    /// Toasts that offer to show a saved file.
    saved: HashMap<u64, PathBuf>,
    /// Glass on floating things (set by the app once the GPU is there).
    pub glass: bool,
    view3d: Option<View3d>,
    /// The 3D view is chosen (the board tilts into it and back).
    three_d: bool,
    /// How far the tilted view is turned about the board, and tilted beyond the isometric.
    spin: f32,
    tilt: f32,
    palette: Palette,
    /// The bar has a way back to the home screen, and it was pressed this frame.
    pub has_home: bool,
    pub go_home: bool,
}

const BAR: f32 = 52.0;
const PANEL: f32 = 328.0;
/// What the board gives up at the top while a model plays for the person: the banner's
/// 54 points, and 8 more between it and the board's frame (which stands 10 out of a margin of 28).
const FOR_YOU_ROOM: f32 = 44.0;

fn clock(time: Duration) -> String {
    let secs = time.as_secs();
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// The game's end in a few words: a title and a line under it.
fn outcome_words(state: &State) -> (&'static str, String, &'static str) {
    let name = |color: Color| match (state.opponent, state.model_color()) {
        (Opponent::Model, Some(model)) if model == color => state.model_name(),
        (Opponent::Model, _) => "You".to_owned(),
        _ => match color {
            Color::White => "White".to_owned(),
            Color::Black => "Black".to_owned(),
        },
    };
    let wins = |color: Color| {
        let who = name(color);
        if who == "You" {
            "You win".to_owned()
        } else {
            format!("{who} wins")
        }
    };
    match state.game.outcome() {
        Some(Outcome::Checkmate { winner }) => ("Checkmate", wins(winner), "trophy"),
        Some(Outcome::Resignation { winner }) => ("Resigned", wins(winner), "flag"),
        Some(Outcome::Draw(reason)) => (
            "Draw",
            match reason {
                DrawReason::Stalemate => "Stalemate",
                DrawReason::ThreefoldRepetition => "The same position three times",
                DrawReason::FiftyMoveRule => "Fifty moves with no capture or pawn move",
                DrawReason::InsufficientMaterial => "Not enough pieces left to mate",
                DrawReason::Agreement => "By agreement",
            }
            .to_owned(),
            "contrast",
        ),
        None => ("Stopped", "No result".to_owned(), "stop"),
    }
}

impl ChessUi {
    pub fn new(session: Session, sounds: Sounds) -> ChessUi {
        ChessUi {
            session,
            sounds,
            board: BoardView::default(),
            flipped: false,
            mode: Mode::System,
            next_opponent: Opponent::Model,
            next_side: SideChoice::White,
            reveal: false,
            result_closed: false,
            saved: HashMap::new(),
            glass: false,
            view3d: None,
            three_d: false,
            spin: -0.6,
            tilt: 0.0,
            palette: Palette::WOOD,
            has_home: false,
            go_home: false,
        }
    }

    /// Night, day, or as the system is, as chosen on this screen.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Gives the screen the GPU, which makes the 3D view possible.
    pub fn set_gpu(&mut self, gpu: egui_wgpu::RenderState) {
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue);
        let set = ChessSet::new(&mut renderer);
        self.view3d = Some(View3d {
            gpu,
            renderer,
            set,
            texture: None,
        });
    }

    /// Chooses the flat view or the 3D one.
    pub fn set_three_d(&mut self, on: bool) {
        self.three_d = on && self.view3d.is_some();
    }

    /// Night, day, or as the system is.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    fn theme(&self) -> Theme {
        let theme = Theme::new(Scheme::BLUE)
            .mode(self.mode)
            // The board never turns over with the language: a-file at White's left.
            .direction(Direction::Ltr);
        if self.glass {
            theme.floating_finish(Finish::Glass)
        } else {
            theme
        }
    }

    /// Draws the screen and plays what happened since the last frame.
    pub fn show(&mut self, ui: &mut Ui) {
        benthic::install(ui.ctx(), self.theme());
        let look = benthic::look(ui);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, look.tokens.bg);

        let session = self.session.clone();
        let mut state = session.lock();
        self.hear(ui, &mut state);
        if let Some(on) = state.want_three_d.take() {
            self.set_three_d(on);
        }

        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let panel_width = if body.width() >= 760.0 { PANEL } else { 0.0 };
        let (work, panel) = if look.rtl {
            (
                Rect::from_min_max(pos2(body.left() + panel_width, body.top()), body.max),
                Rect::from_min_size(body.min, vec2(panel_width, body.height())),
            )
        } else {
            (
                Rect::from_min_max(body.min, pos2(body.right() - panel_width, body.bottom())),
                Rect::from_min_max(pos2(body.right() - panel_width, body.top()), body.max),
            )
        };

        // While a model plays for the person its banner floats over the top of the work area;
        // the board steps down under it, so no square hides behind it.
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

        // The clocks tick, and a model that went quiet is noticed.
        if !state.finished() || state.opponent == Opponent::Model {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
        drop(state);

        for id in Toasts::show(ui.ctx()) {
            if let Some(path) = self.saved.remove(&id) {
                reveal_file(&path);
            }
        }
    }

    /// How long a thing of `seconds` takes on this screen: nothing where motion is reduced,
    /// longer under `AGON_SLOW`.
    fn pace(&self, ui: &Ui, seconds: f32) -> f32 {
        if benthic::look(ui).reduced_motion {
            0.0
        } else {
            seconds * game_motion::slow()
        }
    }

    fn opponent_is_person(&self, state: &State) -> bool {
        state.opponent == Opponent::Person
    }

    /// Turns the game's events into sounds, motion and messages.
    fn hear(&mut self, ui: &Ui, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        if events.is_empty() {
            return;
        }
        let now = ui.input(|i| i.time);
        let ends = events.iter().any(|e| matches!(e, Event::Ended(_)));
        let mut moved = false;
        for event in events {
            match event {
                Event::Moved(facts) => {
                    moved = true;
                    let seconds = if facts.by_model || self.opponent_is_person(state) {
                        board::pace::THEIRS
                    } else {
                        board::pace::OWN
                    };
                    self.board.moved(&facts, now, self.pace(ui, seconds));
                    self.sounds.play(if facts.check && !ends {
                        Sound::Check
                    } else if facts.promotion {
                        Sound::Promotion
                    } else if facts.castle {
                        Sound::Castle
                    } else if facts.capture {
                        Sound::Capture
                    } else {
                        Sound::Move
                    });
                }
                Event::Ended(_) | Event::Stopped => {
                    self.result_closed = false;
                    self.board.reset_choice();
                    // The last chord comes after the piece is down.
                    let pause = if moved { 380 } else { 0 };
                    self.sounds
                        .play_after(Sound::End, Duration::from_millis(pause));
                }
                Event::Started => {
                    self.board.reset();
                    self.result_closed = false;
                    self.sounds.play(Sound::Start);
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::TookBack(undone) => {
                    self.board.took_back(&undone, now, self.pace(ui, board::pace::BACK));
                    self.result_closed = false;
                    self.sounds.play(Sound::Move);
                }
                Event::DrawOffered(by) => {
                    if Some(by) == state.model_color() {
                        Toasts::push(
                            ui.ctx(),
                            Toast::info(format!("{} offers a draw", state.model_name())),
                        );
                    }
                }
                Event::DrawDeclined(by) => {
                    let who = if Some(by) == state.model_color() {
                        state.model_name()
                    } else {
                        "You".to_owned()
                    };
                    Toasts::push(ui.ctx(), Toast::info(format!("{who} declined the draw")));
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

    /// Which colour stands at the bottom of the board.
    fn white_below(&self, state: &State) -> bool {
        let own = match state.opponent {
            Opponent::Model => state.person == Color::White,
            Opponent::Person => true,
        };
        own != self.flipped
    }

    fn start_game(&mut self, state: &mut State) {
        let person = match self.next_side {
            SideChoice::White => Color::White,
            SideChoice::Black => Color::Black,
            SideChoice::Random => {
                if game_luck::coin() {
                    Color::White
                } else {
                    Color::Black
                }
            }
        };
        self.flipped = false;
        state.new_game(self.next_opponent, person, Game::new());
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, state: &mut State) {
        // The seat across from the person: Connect while empty, the model's pill with an ✕ once taken.
        let narrow = bar.width() < game_ui::NARROW;
        let seat: Option<Option<String>> = if state.opponent == Opponent::Model { Some(state.client.is_some().then(|| state.model_name())) } else { None };
        // The person's own seat: Connect while they hold it, the pill of the model playing for them.
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let has_moves = !state.game.history().is_empty();
        let live = !state.finished();
        let (mut undo, mut flip, mut save) = (false, false, false);
        let mut toggle_3d = false;
        let (has_3d, three_d) = (self.view3d.is_some(), self.three_d);
        let mut end: Option<String> = None;
        let mut start = false;
        let mut muted = self.sounds.muted;
        let mut day = match self.mode {
            Mode::Light => true,
            Mode::Dark => false,
            Mode::System => benthic::look(ui).night < 0.5,
        };
        let was_day = day;
        let (mut next_opponent, mut next_side) = (self.next_opponent, self.next_side);
        let model = state.opponent == Opponent::Model;

        let mut home = false;
        let has_home = self.has_home;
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
            .add(Icon::new("crown").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Chess").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| {
                if let Some(model) = &seat {
                    game_ui::seats(ui, "chess", "Chess", model.as_deref(), Some(you.as_deref()), narrow);
                }
            }))
            .add(Spacer::grow())
            .add(
                ToolButton::new("undo", "Take back")
                    .enabled(has_moves && !state.stopped && state.you.is_none())
                    .clicked(&mut undo),
            )
            .add(ToolButton::new("arrow-up-down", "Flip the board").clicked(&mut flip))
            .add(
                ToolButton::new("cube", if three_d { "Flat view" } else { "3D view" })
                    .chosen(three_d)
                    .enabled(has_3d)
                    .clicked(&mut toggle_3d),
            )
            .add(
                ToolButton::new("download", "Save the game")
                    .enabled(has_moves)
                    .clicked(&mut save),
            )
            .add(Egui::new(|ui| {
                let response = ui.add(ToolButton::new("flag", "End the game").enabled(live));
                let menu = Menu::new()
                    .item(MenuItem::new("Offer a draw").id("draw").icon("contrast"))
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
                        .to_variant(Variant::Slashed)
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
                                .icon_item(SideChoice::Random, "dice", "Either"),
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
        if undo {
            state.take_back();
        }
        if flip {
            self.flipped = !self.flipped;
        }
        if toggle_3d {
            self.three_d = !self.three_d;
        }
        if save {
            match state.save_record() {
                Ok(_) => {}
                Err(why) => {
                    Toasts::push(ui.ctx(), Toast::bad("Not saved").text(why));
                }
            }
        }
        if start {
            self.start_game(state);
        }
        // The side the person at the board speaks for.
        let mine = if model { state.person } else { state.game.turn() };
        match end.as_deref() {
            Some("draw") => {
                if state.offer_draw(mine).is_ok() && !state.finished() {
                    Toasts::push(
                        ui.ctx(),
                        Toast::info("Draw offered").text(format!(
                            "{} answers through its tools.",
                            state.model_name()
                        )),
                    );
                }
            }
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
        let line = if model {
            format!("{} wins this game.", state.model_name())
        } else {
            format!("{} resigns and the other side wins.", name_of(mine))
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

    fn work(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        let t = look.tokens;
        // The table the board lies on: a shade under the page.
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
        let size = room.width().min(room.height()).max(160.0);
        // On whole pixels, so the squares' edges are sharp.
        let size = (size / 8.0).floor() * 8.0;
        let board = Rect::from_center_size(room.center().round(), Vec2::splat(size));

        let white_below = self.white_below(state);
        let result = (state.finished() && !self.result_closed).then(|| result_rect(board));
        // How far the board has tilted from the flat view (0) into the 3D one (1).
        let goal = if self.three_d && self.view3d.is_some() { 1.0 } else { 0.0 };
        // A camera move wants more time than a button: three quarters of a second, at once
        // where motion is reduced.
        let seconds = if look.reduced_motion { 0.0 } else { 0.75 };
        let depth = ui
            .ctx()
            .animate_value_with_time(Id::unique("mcp-chess-depth"), goal, seconds)
            .clamp(0.0, 1.0);
        if (depth - goal).abs() > 0.001 {
            ui.ctx().request_repaint();
        }
        if depth > 0.004 && self.view3d.is_some() {
            self.work_3d(ui, look, work, board, state, depth, result);
            if let Some(card) = result {
                self.result_card(ui, look, card, state);
            }
            return;
        }
        surface(ui, look, board.expand(10.0), 22.0, Role::Surface, 0.5);
        let mut child = ui.new_child(UiBuilder::new().max_rect(board));
        match self
            .board
            .show(&mut child, look, board, state, white_below, result)
        {
            Some(BoardAction::Move {
                from,
                to,
                promotion,
            }) => {
                let _ = state.board_move(from, to, promotion);
            }
            Some(BoardAction::Refused) => self.sounds.play(Sound::Illegal),
            None => {}
        }

        if let Some(card) = result {
            self.result_card(ui, look, card, state);
        }
    }

    /// The board in 3D. At `depth` 0 it lies exactly where the flat board lies, seen from
    /// above with the flat pieces drawn on it; as `depth` grows the view tilts and turns to
    /// the isometric one, the flat pieces fade and the turned ones rise in their place.
    #[allow(clippy::too_many_arguments)]
    fn work_3d(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        work: Rect,
        board: Rect,
        state: &mut State,
        depth: f32,
        covered: Option<Rect>,
    ) {
        let ease = depth * depth * (3.0 - 2.0 * depth);
        let base_yaw = if self.white_below(state) { 0.0 } else { std::f32::consts::PI };
        let pitch = TOP + (ISOMETRIC + self.tilt - TOP) * ease;
        let mut camera = Camera {
            yaw: base_yaw + self.spin * ease,
            pitch,
            target: game_3d::vec3(0.0, 0.3 * ease, 0.0),
            half_height: 1.0,
            aspect: work.width() / work.height().max(1.0),
        };
        // From above the board fills what the flat board fills; tilted, the whole of it fits.
        let top_half = work.height() / board.height().max(1.0) * 4.0;
        camera.fit(REACH, TALLEST, 1.09);
        camera.half_height = top_half + (camera.half_height - top_half) * ease;
        let to_screen = |p: game_3d::Vec3| {
            let (x, y) = camera.project(p);
            pos2(work.left() + x * work.width(), work.top() + y * work.height())
        };
        let unit = work.height() / (2.0 * camera.half_height);

        // What is lit.
        let position = state.game.position();
        let may_move = state.board_may_move() && self.board.promotion.is_none();
        let chosen = self.board.selected.filter(|_| may_move);
        let marks = Marks {
            last_move: state.game.last_move().map(|p| (p.mv.from, p.mv.to)),
            chosen,
            targets: chosen.map_or(Vec::new(), |from| {
                let mut seen = Vec::new();
                for mv in state.game.legal_moves_from(from) {
                    if !seen.iter().any(|(sq, _)| *sq == mv.to) {
                        seen.push((mv.to, mv.is_capture()));
                    }
                }
                seen
            }),
            check: (position.in_check(position.turn)
                && (!state.finished() || state.game.outcome().is_some_and(|o| o.winner().is_some())))
            .then(|| position.king_square(position.turn))
            .flatten(),
        };
        let places = self.board.standing(ui, state);
        let standing: Vec<Standing> = places
            .iter()
            .map(|&(piece, file, rank, hop, shown)| Standing {
                piece,
                at: (file, rank),
                lift: hop * 0.32 * ease,
                // A taken piece sinks into the board; a returned one rises out of it.
                rise: ease * shown,
            })
            .collect();

        // Draw.
        let scale = ui.ctx().pixels_per_point();
        let (width, height) = (
            (work.width() * scale).round() as u32,
            (work.height() * scale).round() as u32,
        );
        let palette = self.palette;
        if let Some(view) = self.view3d.as_mut() {
            let scene = view.set.scene(&palette, &standing, &marks, camera);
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
                // Glass over the board (the card at the game's end) sees it.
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

        // From above a turned piece is only a disc: the flat pieces stand in for them, and
        // fade as the view tilts.
        let flat = 1.0 - ((depth - 0.04) / 0.5).clamp(0.0, 1.0);
        if flat > 0.01 {
            for &(piece, file, rank, hop, shown) in &places {
                let centre = to_screen(square_centre(file, rank));
                self.board.paint_piece(
                    ui,
                    piece,
                    Rect::from_center_size(
                        centre,
                        Vec2::splat(unit * (0.7 + 0.3 * shown) * (1.0 + 0.1 * hop)),
                    ),
                    flat * flat * shown,
                );
            }
        }

        // Pressing a square, and turning the view by dragging.
        let response = ui.interact(work, Id::unique("mcp-chess-board-3d"), Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Image, true, "The board, in 3D. Drag to turn it.")
        });
        if response.dragged() && depth > 0.6 {
            let by = response.drag_delta();
            self.spin -= by.x * 0.008;
            self.tilt = (self.tilt + by.y * 0.004).clamp(-0.22, 0.8);
            ui.ctx().request_repaint();
        }
        let mut action = None;
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
            && !covered.is_some_and(|card| card.contains(pointer))
        {
            let (x, y) = (
                (pointer.x - work.left()) / work.width(),
                (pointer.y - work.top()) / work.height(),
            );
            if let Some(sq) = camera.pick(x, y, 0.0).and_then(square_at) {
                action = self.board.press(state, sq);
            }
        }
        if let Some((_, to)) = self.board.promotion {
            let centre = to_screen(square_centre(f32::from(to.file()), f32::from(to.rank())));
            let side = unit.max(44.0);
            // The column of choices runs down the screen from the square, or up if there is no room.
            let at = Rect::from_center_size(centre, Vec2::splat(side));
            let at = if at.top() + side * 4.0 > work.bottom() {
                at.translate(vec2(0.0, work.bottom() - 8.0 - (at.top() + side * 4.0)))
            } else {
                at
            };
            let mut child = ui.new_child(UiBuilder::new().max_rect(work));
            if let Some(chosen) = self.board.promotion_over(&mut child, look, work, at, state) {
                action = Some(chosen);
            }
        }
        match action {
            Some(BoardAction::Move {
                from,
                to,
                promotion,
            }) => {
                let _ = state.board_move(from, to, promotion);
            }
            Some(BoardAction::Refused) => self.sounds.play(Sound::Illegal),
            None => {}
        }
    }

    /// The game's end, on a card over the middle of the board.
    fn result_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State) {
        let t = look.tokens;
        let (title, line, icon) = outcome_words(state);
        // Clicks on the card do not reach the squares under it.
        ui.interact(card, Id::unique("mcp-chess-result"), Sense::click());
        floating(ui, look, card, 24.0, Role::Surface, 1.0);
        let mut again = false;
        let mut close = false;
        let mut child = ui.new_child(UiBuilder::new().max_rect(card));
        Column::new()
            .gap(Space::S8)
            .padding(Space::S16)
            .align(Align::Center)
            .add(Egui::new(|ui| {
                // The icon on a tinted tile.
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter().add(egui::Shape::convex_polygon(
                    benthic::shape::icon_tile(tile),
                    mix(t.surface, t.accent, 0.22),
                    egui::Stroke::NONE,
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
            // The same sides again.
            let (opponent, person) = (state.opponent, state.person);
            self.flipped = false;
            state.new_game(opponent, person, Game::new());
        }
    }

    // ---- the panel ----

    fn panel(&mut self, ui: &mut Ui, look: &Look, panel: Rect, state: &mut State) {
        let t = look.tokens;
        ui.painter().rect_filled(panel, 0.0, t.bg);
        let edge = if look.rtl { panel.right() } else { panel.left() };
        ui.painter().line_segment(
            [pos2(edge, panel.top()), pos2(edge, panel.bottom())],
            egui::Stroke::new(1.0, t.line),
        );
        let inner = panel.shrink(16.0);
        let white_below = self.white_below(state);
        let (above, below) = if white_below {
            (Color::Black, Color::White)
        } else {
            (Color::White, Color::Black)
        };
        let top_height = self.card_height(state, above);
        let bottom_height = self.card_height(state, below);
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), top_height));
        let bottom = Rect::from_min_max(
            pos2(inner.left(), inner.bottom() - bottom_height),
            inner.max,
        );
        let moves = Rect::from_min_max(
            pos2(inner.left(), top.bottom() + 12.0),
            pos2(inner.right(), bottom.top() - 12.0),
        );
        self.player_card(ui, look, top, state, above);
        if moves.height() >= 80.0 {
            self.move_list(ui, look, moves, state);
        }
        self.player_card(ui, look, bottom, state, below);
    }

    fn is_model(state: &State, color: Color) -> bool {
        state.model_color() == Some(color)
    }

    fn card_height(&self, state: &State, color: Color) -> f32 {
        let mut height = 100.0;
        if Self::is_model(state, color) {
            if state.draw_offer == Some(color) {
                height += 44.0;
            }
            if self.reveal {
                height += 78.0;
            }
        }
        height
    }

    fn player_card(&mut self, ui: &mut Ui, look: &Look, card: Rect, state: &mut State, color: Color) {
        let t = look.tokens;
        let model = Self::is_model(state, color);
        let to_move = !state.finished() && state.game.turn() == color;
        let fill = surface(ui, look, card, 18.0, Role::Surface, if to_move { 0.6 } else { 0.25 }).fill;
        if to_move {
            // The side to move: a line of the accent along the card's start.
            let x = if look.rtl { card.right() - 3.0 } else { card.left() + 3.0 };
            ui.painter().line_segment(
                [pos2(x, card.top() + 20.0), pos2(x, card.top() + 62.0)],
                egui::Stroke::new(3.0, t.accent),
            );
        }
        let name = match state.opponent {
            Opponent::Model if model => state.model_name(),
            Opponent::Model => "You".to_owned(),
            Opponent::Person => name_of(color).to_owned(),
        };
        // A long model name is cut with a mark, not at the card's edge.
        let name = if name.chars().count() > 22 {
            name.chars().take(21).chain(['…']).collect()
        } else {
            name
        };
        let live = !state.finished();
        let present = state.model_present();
        let in_check = to_move && state.game.in_check();
        let status: Option<&str> = if !live {
            None
        } else if model && state.client.is_none() {
            Some("Not connected")
        } else if model && !present {
            Some("Away")
        } else if model && to_move {
            Some("Thinking")
        } else if !model && state.draw_offer == Some(color) {
            Some("Draw offered")
        } else {
            None
        };
        let time = clock(state.time_used(color));
        let lost = state.game.captured(color.other());
        let balance = state.game.material_balance() * if color == Color::White { 1 } else { -1 };
        let night = look.night > 0.5;
        let won = state.game.outcome().and_then(|o| o.winner()) == Some(color);
        let reveal_now = self.reveal;
        let reveal = std::cell::Cell::new(reveal_now);
        let answer: std::cell::Cell<Option<bool>> = std::cell::Cell::new(None);
        let board = std::cell::RefCell::new(&mut self.board);

        let mut child = ui.new_child(UiBuilder::new().max_rect(card));
        let mut column = Column::new()
            .gap(Space::S8)
            .padding(Space::S12)
            .align(Align::Stretch);
        column = column.add(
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
                                    // The colour this side plays, as its pawn.
                                    let (r, response) =
                                        ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                                    board.borrow_mut().paint_small(
                                        ui,
                                        Piece::new(color, PieceKind::Pawn),
                                        r,
                                        night,
                                    );
                                    let label = format!("plays {}", color.name());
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
                                } else if in_check {
                                    ui.add(Badge::new("Check").tone(Tone::Bad).height(18.0));
                                }
                                if let Some(status) = status {
                                    if status == "Thinking" {
                                        ui.add(Loader::new().size(14.0).label("Thinking"));
                                    }
                                    ui.add(
                                        Text::new(status)
                                            .style(TextStyle::Caption)
                                            .colour(t.muted),
                                    );
                                } else if live && !in_check {
                                    ui.add(
                                        Text::new(if to_move { "To move" } else { "Waiting" })
                                            .style(TextStyle::Caption)
                                            .colour(t.muted),
                                    );
                                } else if !live && !won {
                                    // A line the height of the others, so the card keeps its shape.
                                    ui.add(
                                        Text::new(name_of(color))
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
                                .to_variant(Variant::Slashed)
                                .role(ButtonRole::Quiet)
                                .size(ControlSize::Small),
                        );
                        if response.clicked() {
                            reveal.set(!reveal_now);
                        }
                    }
                }))
        );
        // What this side has taken, and how far ahead it is.
        column = column.add(Egui::new(|ui| {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
            // The clock at the row's end.
            let end = Rect::from_min_max(pos2(row.right() - 96.0, row.top()), row.max);
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(end)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    let response = ui.add(
                        Badge::new(&time)
                            .tone(if to_move { Tone::Accent } else { Tone::Plain })
                            .icon("clock")
                            .height(26.0),
                    );
                    tooltip(&response, "Time used", None);
                },
            );
            let row = Rect::from_min_size(row.min + vec2(0.0, 2.0), vec2(row.width(), 22.0));
            let mut x = row.left() + 2.0;
            let mut last: Option<PieceKind> = None;
            for kind in &lost {
                // The same kind again stands closer.
                if last.is_some() {
                    x += if last == Some(*kind) { 11.0 } else { 19.0 };
                }
                last = Some(*kind);
                let r = Rect::from_min_size(pos2(x, row.top()), Vec2::splat(22.0));
                board
                    .borrow_mut()
                    .paint_small(ui, Piece::new(color.other(), *kind), r, night);
            }
            if last.is_some() {
                x += 26.0;
            }
            if balance > 0 {
                ui.painter().text(
                    pos2(x, row.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("+{balance}"),
                    TextStyle::Caption.font_id(),
                    t.muted,
                );
            }
            let taken = if lost.is_empty() {
                "nothing taken".to_owned()
            } else {
                format!(
                    "taken: {}",
                    lost.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ")
                )
            };
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, &taken));
        }));
        if model && state.draw_offer == Some(color) {
            column = column.add(
                Row::new()
                    .gap(Space::S8)
                    .align(Align::Center)
                    .add(Text::new("Offers a draw").style(TextStyle::Label))
                    .add(Spacer::grow())
                    .add(Egui::new(|ui| {
                        if ui
                            .add(Button::quiet("Decline").size(ControlSize::Small))
                            .clicked()
                        {
                            answer.set(Some(false));
                        }
                    }))
                    .add(Egui::new(|ui| {
                        if ui
                            .add(Button::secondary("Accept").size(ControlSize::Small))
                            .clicked()
                        {
                            answer.set(Some(true));
                        }
                    })),
            );
        }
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
                response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &words));
            }));
        }
        column.show(&mut child);

        let (reveal, answer) = (reveal.get(), answer.get());
        self.reveal = reveal;
        if let Some(accept) = answer {
            let _ = state.answer_draw(color.other(), accept);
        }
    }

    fn move_list(&mut self, ui: &mut Ui, look: &Look, area: Rect, state: &State) {
        let t = look.tokens;
        surface(ui, look, area, 18.0, Role::Surface, 0.25);
        let history = state.game.history();
        let first_number = state.game.start_position().fullmove_number;
        // When Black made the first move of the record, the first row starts empty.
        let lead = usize::from(history.first().is_some_and(|p| p.by == Color::Black));
        let rows = (history.len() + lead).div_ceil(2);
        let head = Rect::from_min_size(area.min, vec2(area.width(), 34.0));
        let number_width = 40.0;
        let column = (area.width() - number_width - 16.0) / 2.0;
        let x_white = area.left() + number_width;
        let x_black = x_white + column;
        // The heads: a pawn of each colour over its column.
        for (x, color) in [(x_white, Color::White), (x_black, Color::Black)] {
            let r = Rect::from_min_size(pos2(x + 6.0, head.top() + 8.0), Vec2::splat(20.0));
            self.board
                .paint_small(ui, Piece::new(color, PieceKind::Pawn), r, look.night > 0.5);
        }
        ui.painter().line_segment(
            [
                pos2(area.left() + 12.0, head.bottom()),
                pos2(area.right() - 12.0, head.bottom()),
            ],
            egui::Stroke::new(1.0, t.line),
        );
        let body = Rect::from_min_max(pos2(area.left(), head.bottom() + 4.0), area.max - vec2(0.0, 8.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        if rows == 0 {
            let mut centre = child.new_child(UiBuilder::new().max_rect(Rect::from_center_size(
                body.center(),
                vec2(body.width() - 32.0, 20.0),
            )));
            centre.vertical_centered(|ui| {
                ui.add(
                    Text::new("No moves yet")
                        .style(TextStyle::Caption)
                        .colour(t.muted),
                );
            });
            return;
        }
        let row_height = 28.0;
        egui::ScrollArea::vertical()
            .id_salt("mcp-chess-moves")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    vec2(body.width(), rows as f32 * row_height),
                    Sense::hover(),
                );
                let last = history.len().checked_sub(1);
                for row in 0..rows {
                    let top = rect.top() + row as f32 * row_height;
                    let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), row_height));
                    if !ui.is_rect_visible(line) {
                        continue;
                    }
                    let number = format!("{}", first_number as usize + row);
                    put_text(
                        ui,
                        Rect::from_min_size(pos2(rect.left() + 14.0, top), vec2(number_width - 14.0, row_height)),
                        &number,
                        TextStyle::Caption,
                        t.muted,
                    );
                    for (slot, x) in [(0usize, x_white), (1, x_black)] {
                        let Some(index) = (row * 2 + slot).checked_sub(lead) else {
                            continue;
                        };
                        let Some(played) = history.get(index) else {
                            continue;
                        };
                        let cell = Rect::from_min_size(pos2(x, top + 2.0), vec2(column - 6.0, row_height - 4.0));
                        if Some(index) == last {
                            ui.painter()
                                .rect_filled(cell, 8.0, mix(t.surface, t.accent, 0.22));
                        }
                        put_text(
                            ui,
                            Rect::from_min_size(pos2(x + 8.0, top), vec2(column - 16.0, row_height)),
                            &played.san,
                            TextStyle::Label,
                            t.text,
                        );
                    }
                }
            });
    }
}

/// Where the card of the game's end lies over the board.
fn result_rect(board: Rect) -> Rect {
    Rect::from_center_size(board.center(), vec2(292.0, 196.0))
}

/// One line of the kit's text, set in the middle of a row's height.
fn put_text(ui: &mut Ui, row: Rect, words: &str, style: TextStyle, colour: Color32) {
    let height = style.size() * 1.4;
    let at = Rect::from_min_size(
        pos2(row.left(), row.center().y - height / 2.0),
        vec2(row.width(), height),
    );
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    child.add(Text::new(words).style(style).colour(colour));
}

fn name_of(color: Color) -> &'static str {
    match color {
        Color::White => "White",
        Color::Black => "Black",
    }
}

fn resign_id() -> Id {
    Id::unique("mcp-chess-resign")
}

/// Shows a saved file in the system's file browser.
fn reveal_file(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(not(target_os = "macos"))]
    let _ = path;
}
