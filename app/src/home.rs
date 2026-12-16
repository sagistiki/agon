//! The home screen: the games as tiles, and the games played lately.

use std::time::{Duration, Instant};

use benthic::data::{Column as TableColumn, Table, TableLook};
use benthic::icon::Icon;
use benthic::layout::{Egui, Space, Spacer};
use benthic::navigation::Toolbar;
use benthic::palette::mix;
use benthic::surface::{Role, surface};
use benthic::text::{Text, TextStyle};
use benthic::theme::{Look, Mode};
use benthic::widgets::{Badge, ButtonRole, ControlSize, IconButton, Tone};
use egui::{Color32, Id, Rect, Sense, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_3d::camera::ISOMETRIC;
use game_3d::{Camera, Renderer, vec3};
use game_mcp::hub::{GameInfo, Hub};
use mcp_chess::set3d::{ChessSet, Marks, Palette, REACH, Standing, TALLEST};

use crate::game_icon;

const BAR: f32 = 52.0;

/// One game played, as the list shows it.
struct Played {
    game: &'static str,
    icon: &'static str,
    day: String,
    players: String,
    result: String,
    moves: String,
    analysed: bool,
}

/// The picture on the chess tile: the real set, drawn once.
struct Art {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: ChessSet,
    texture: Option<egui::TextureId>,
}

/// What the person asked for on the home screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HomeAction {
    Open(&'static str),
    Mode(Mode),
}

/// The picture on the backgammon tile, the same way.
struct BackgammonArt {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: agon_backgammon::set3d::BackgammonSet,
    texture: Option<egui::TextureId>,
}

/// The picture on the checkers tile, the same way.
struct CheckersArt {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: agon_checkers::set3d::CheckersSet,
    texture: Option<egui::TextureId>,
}

/// The picture on the sea battle tile, the same way.
struct SeaArt {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: agon_sea_battle::set3d::SeaSet,
    texture: Option<egui::TextureId>,
}

/// The picture on the four in a row tile, the same way.
struct FourArt {
    gpu: egui_wgpu::RenderState,
    renderer: Renderer,
    set: agon_four_in_a_row::set3d::FourSet,
    texture: Option<egui::TextureId>,
}

#[derive(Default)]
pub struct Home {
    poker_art: Option<egui::TextureHandle>,
    durak_art: Option<egui::TextureHandle>,
    mancala_art: Option<egui::TextureHandle>,
    bulls_art: Option<egui::TextureHandle>,
    novel_art: Option<egui::TextureHandle>,
    dots_art: Option<egui::TextureHandle>,
    hex_art: Option<egui::TextureHandle>,
    go_art: Option<egui::TextureHandle>,
    four_art: Option<FourArt>,
    checkers_art: Option<CheckersArt>,
    sea_art: Option<SeaArt>,
    played: Vec<Played>,
    read: Option<Instant>,
    art: Option<Art>,
    backgammon_art: Option<BackgammonArt>,
    mark: Option<egui::TextureHandle>,
}

/// "black: Claude, white: Person" as "Person v Claude", the first side first.
/// In Go Black moves first: "black: Person, white: Claude" as "Person v Claude".
fn versus(players: &str, black_first: bool) -> String {
    let mut sides: Vec<(&str, &str)> = players
        .split(", ")
        .filter_map(|p| p.split_once(": "))
        .collect();
    let leads = if black_first { "black" } else { "white" };
    sides.sort_by_key(|(side, _)| if *side == leads || *side == "first" { 0 } else { 1 });
    sides.iter().map(|(_, name)| *name).collect::<Vec<_>>().join(" v ")
}

/// "2026-12-14T22:13:30Z" as "14.12.2026".
fn day(started: &str) -> String {
    match (started.get(0..4), started.get(5..7), started.get(8..10)) {
        (Some(y), Some(m), Some(d)) => format!("{d}.{m}.{y}"),
        _ => started.to_owned(),
    }
}

fn put(ui: &mut Ui, at: Rect, piece: impl egui::Widget) -> egui::Response {
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    child.add(piece)
}

impl Home {
    /// Gives the home screen the GPU, for the picture of the chess set on its tile.
    pub fn set_gpu(&mut self, gpu: egui_wgpu::RenderState) {
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue);
        let set = ChessSet::new(&mut renderer);
        // A renderer of its own for each picture: a renderer keeps one picture at a time.
        let mut second = Renderer::new(&gpu.device, &gpu.queue);
        let backgammon = agon_backgammon::set3d::BackgammonSet::new(&mut second);
        let mut third = Renderer::new(&gpu.device, &gpu.queue);
        let checkers = agon_checkers::set3d::CheckersSet::new(&mut third);
        let mut fifth = Renderer::new(&gpu.device, &gpu.queue);
        let four = agon_four_in_a_row::set3d::FourSet::new(&mut fifth);
        self.four_art = Some(FourArt {
            gpu: gpu.clone(),
            renderer: fifth,
            set: four,
            texture: None,
        });
        let mut fourth = Renderer::new(&gpu.device, &gpu.queue);
        let sea = agon_sea_battle::set3d::SeaSet::new(&mut fourth);
        self.sea_art = Some(SeaArt {
            gpu: gpu.clone(),
            renderer: fourth,
            set: sea,
            texture: None,
        });
        self.checkers_art = Some(CheckersArt {
            gpu: gpu.clone(),
            renderer: third,
            set: checkers,
            texture: None,
        });
        self.backgammon_art = Some(BackgammonArt {
            gpu: gpu.clone(),
            renderer: second,
            set: backgammon,
            texture: None,
        });
        self.art = Some(Art {
            gpu,
            renderer,
            set,
            texture: None,
        });
    }

    /// Draws the poker tile once: a royal flush on the felt.
    fn poker_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.poker_art.is_none() {
            let pixmap = agon_poker::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            let options = egui::TextureOptions {
                mipmap_mode: Some(egui::TextureFilter::Linear),
                ..egui::TextureOptions::LINEAR
            };
            self.poker_art = Some(ui.ctx().load_texture("agon-poker-tile", image, options));
        }
        self.poker_art.as_ref().map(egui::TextureHandle::id)
    }

    /// Draws the durak tile once: the talon and a bout on the felt.
    fn durak_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.durak_art.is_none() {
            let pixmap = agon_durak::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            self.durak_art = Some(ui.ctx().load_texture("agon-durak-tile", image, options));
        }
        self.durak_art.as_ref().map(egui::TextureHandle::id)
    }

    /// Draws the Hex tile once: the ceramic rhombus in the middle of a game.
    fn hex_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.hex_art.is_none() {
            let pixmap = agon_hex::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            self.hex_art = Some(ui.ctx().load_texture("agon-hex-tile", image, options));
        }
        self.hex_art.as_ref().map(egui::TextureHandle::id)
    }

    /// Draws the Go tile once: the kaya board in the middle of a game.
    fn go_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.go_art.is_none() {
            let pixmap = agon_go::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            self.go_art = Some(ui.ctx().load_texture("agon-go-tile", image, options));
        }
        self.go_art.as_ref().map(egui::TextureHandle::id)
    }

    /// Draws the Dots and Boxes tile once: the pegboard in the middle of a game.
    fn dots_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.dots_art.is_none() {
            let pixmap = agon_dots::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            self.dots_art = Some(ui.ctx().load_texture("agon-dots-tile", image, options));
        }
        self.dots_art.as_ref().map(egui::TextureHandle::id)
    }

    /// Draws the Bulls and Cows tile once: a notebook page in the middle of a game.
    /// Draws the visual novel's tile once: the lighthouse glowing on the CRT.
    fn novel_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.novel_art.is_none() {
            let pixmap = agon_novel::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            self.novel_art = Some(ui.ctx().load_texture("agon-novel-tile", image, egui::TextureOptions::LINEAR));
        }
        self.novel_art.as_ref().map(egui::TextureHandle::id)
    }

    fn bulls_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.bulls_art.is_none() {
            let pixmap = agon_bulls::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            let options = egui::TextureOptions::LINEAR;
            self.bulls_art = Some(ui.ctx().load_texture("agon-bulls-tile", image, options));
        }
        self.bulls_art.as_ref().map(egui::TextureHandle::id)
    }

    /// Draws the mancala tile once: the carved board in the middle of a game.
    fn mancala_art(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.mancala_art.is_none() {
            let pixmap = agon_mancala::picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            self.mancala_art = Some(ui.ctx().load_texture("agon-mancala-tile", image, options));
        }
        self.mancala_art.as_ref().map(egui::TextureHandle::id)
    }

    /// Draws the four in a row frame once, for its tile: a game under way.
    fn four_art(&mut self) -> Option<egui::TextureId> {
        let art = self.four_art.as_mut()?;
        if let Some(id) = art.texture {
            return Some(id);
        }
        let mut game = four_in_a_row_core::Game::new();
        for c in "44533621527".chars() {
            let _ = game.play_text(&c.to_string());
        }
        let mut camera = Camera {
            yaw: -0.5,
            pitch: 0.36,
            target: vec3(0.3, agon_four_in_a_row::picture::HEIGHT * 0.5, 0.0),
            half_height: 1.0,
            aspect: 2.4,
        };
        camera.fit_box(agon_four_in_a_row::set3d::REACH_X, 0.0, agon_four_in_a_row::set3d::REACH_Z, 1.0);
        camera.half_height = agon_four_in_a_row::picture::HEIGHT * 0.5;
        let scene = art.set.scene(game.board(), &agon_four_in_a_row::set3d::Moving::default(), camera);
        let (picture, _) = art.renderer.render(1200, 500, &scene);
        let id = art.gpu.renderer.write().register_native_texture(&art.gpu.device, picture, wgpu::FilterMode::Linear);
        art.texture = Some(id);
        Some(id)
    }

    /// Draws the sea battle cases once, for its tile: a game under way, seen from the side of
    /// the person's fleet.
    fn sea_art(&mut self) -> Option<egui::TextureId> {
        use sea_battle_core::{Fleet, Game, Side};
        let art = self.sea_art.as_mut()?;
        if let Some(id) = art.texture {
            return Some(id);
        }
        let mut game = Game::new(Fleet::Classic, 21);
        game.set_ready(Side::One);
        game.set_ready(Side::Two);
        let mut i = 0;
        while game.shots().len() < 40 {
            let side = game.turn();
            let open = game.open_squares(side);
            let _ = game.shoot(side, open[(i * 13) % open.len()]);
            i += 1;
        }
        let mut camera = Camera {
            yaw: -0.4,
            pitch: ISOMETRIC + 0.05,
            target: vec3(4.2, 0.1, 0.6),
            half_height: 1.0,
            aspect: 2.4,
        };
        camera.fit_box(agon_sea_battle::set3d::REACH_X, agon_sea_battle::set3d::TALLEST, agon_sea_battle::set3d::REACH_Z, 1.0);
        camera.half_height *= 0.5;
        let scene = art.set.scene(
            game.waters(Side::Two),
            game.waters(Side::One),
            &agon_sea_battle::set3d::Moving::default(),
            camera,
        );
        let (picture, _) = art.renderer.render(1200, 500, &scene);
        let id = art.gpu.renderer.write().register_native_texture(&art.gpu.device, picture, wgpu::FilterMode::Linear);
        art.texture = Some(id);
        Some(id)
    }

    /// Draws the checkers set once, for its tile: a game under way, a king among the men.
    fn checkers_art(&mut self) -> Option<egui::TextureId> {
        use checkers_core::{Game, Piece, Rules, Side, Square};
        let art = self.checkers_art.as_mut()?;
        if let Some(id) = art.texture {
            return Some(id);
        }
        let mut game = Game::new(Rules::Flying);
        for mv in ["c3-d4", "f6-e5", "d4xf6", "g7xe5", "e3-f4", "e5xg3", "h2xf4"] {
            let _ = game.play_text(mv);
        }
        let mut board = game.board().clone();
        board.put(Square::new(4, 4), Some(Piece::king(Side::White)));
        let mut camera = Camera {
            yaw: -0.6,
            pitch: ISOMETRIC + 0.08,
            target: vec3(0.0, 0.1, 0.0),
            half_height: 1.0,
            aspect: 2.4,
        };
        camera.fit(agon_checkers::set3d::REACH, agon_checkers::set3d::TALLEST, 1.0);
        camera.half_height *= 0.56;
        let scene = art.set.scene(
            &board,
            Side::White,
            &agon_checkers::set3d::Moving::default(),
            &agon_checkers::set3d::Marks::default(),
            camera,
        );
        let (picture, _) = art.renderer.render(1200, 500, &scene);
        let id = art.gpu.renderer.write().register_native_texture(
            &art.gpu.device,
            picture,
            wgpu::FilterMode::Linear,
        );
        art.texture = Some(id);
        Some(id)
    }

    /// Draws the backgammon set once, for its tile.
    fn backgammon_art(&mut self) -> Option<egui::TextureId> {
        use agon_backgammon::set3d::{Marks as NoMarks, REACH_X, REACH_Z, TALLEST as TALL};
        let art = self.backgammon_art.as_mut()?;
        if let Some(id) = art.texture {
            return Some(id);
        }
        let mut camera = Camera {
            yaw: -0.5,
            pitch: ISOMETRIC + 0.1,
            target: vec3(0.6, 0.1, 0.0),
            half_height: 1.0,
            aspect: 2.4,
        };
        camera.fit_box(REACH_X, TALL, REACH_Z, 1.0);
        camera.half_height *= 0.52;
        let extras = agon_backgammon::picture::Extras {
            dice: Some((6, 4, 2)),
            roller: Some(backgammon_core::Side::White),
        };
        let scene = art.set.scene(
            &backgammon_core::Board::start(),
            backgammon_core::Side::White,
            &agon_backgammon::set3d::Moving::at_rest(&extras, backgammon_core::Side::White),
            &NoMarks::default(),
            0.0,
            camera,
        );
        let (picture, _) = art.renderer.render(1200, 500, &scene);
        let id = art.gpu.renderer.write().register_native_texture(
            &art.gpu.device,
            picture,
            wgpu::FilterMode::Linear,
        );
        art.texture = Some(id);
        Some(id)
    }

    /// The games played, read again every few seconds.
    fn refresh(&mut self, hub: &Hub) {
        if self.read.is_some_and(|at| at.elapsed() < Duration::from_secs(3)) {
            return;
        }
        self.read = Some(Instant::now());
        let mut rows: Vec<(String, Played)> = Vec::new();
        for game in hub.games() {
            let info = game.info();
            let Some(store) = game.store() else { continue };
            for saved in store.list().into_iter().take(40) {
                rows.push((
                    saved.started.clone(),
                    Played {
                        game: info.title,
                        icon: game_icon(info.id),
                        day: day(&saved.started),
                        players: versus(&saved.players, info.id == "go"),
                        result: match saved.status.as_str() {
                            "finished" => saved.result.clone(),
                            "stopped" => "Stopped".to_owned(),
                            _ => "Open".to_owned(),
                        },
                        moves: saved.moves.to_string(),
                        analysed: saved.analysed,
                    },
                ));
            }
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0));
        self.played = rows.into_iter().map(|(_, row)| row).take(12).collect();
    }

    /// Draws the chess set once, for its tile.
    fn chess_art(&mut self) -> Option<egui::TextureId> {
        let art = self.art.as_mut()?;
        if let Some(id) = art.texture {
            return Some(id);
        }
        let standing: Vec<Standing> = chess_core::Position::start()
            .pieces()
            .map(|(sq, piece)| Standing {
                piece,
                at: (f32::from(sq.file()), f32::from(sq.rank())),
                lift: 0.0,
                rise: 1.0,
            })
            .collect();
        let mut camera = Camera {
            yaw: -0.62,
            pitch: ISOMETRIC,
            target: vec3(0.0, 0.3, 0.0),
            half_height: 1.0,
            aspect: 2.4,
        };
        camera.fit(REACH, TALLEST, 1.0);
        // Closer than the whole board: the tile shows its middle.
        camera.half_height *= 0.6;
        let scene = art
            .set
            .scene(&Palette::WOOD, &standing, &Marks::default(), camera);
        let (picture, _) = art.renderer.render(1200, 500, &scene);
        let id = art.gpu.renderer.write().register_native_texture(
            &art.gpu.device,
            picture,
            wgpu::FilterMode::Linear,
        );
        art.texture = Some(id);
        Some(id)
    }

    /// Draws the home screen. Returns what was asked for.
    pub fn show(&mut self, ui: &mut Ui, hub: &Hub, day_mode: bool) -> Option<HomeAction> {
        let look = benthic::look(ui);
        let t = look.tokens;
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, t.bg);
        self.refresh(hub);
        let mut action = None;

        // The bar.
        let mark = self
            .mark
            .get_or_insert_with(|| {
                let pixmap = crate::brand::mark(96);
                ui.ctx().load_texture(
                    "agon-mark",
                    egui::ColorImage::from_rgba_premultiplied([96, 96], pixmap.data()),
                    egui::TextureOptions::LINEAR,
                )
            })
            .id();
        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let mut day = day_mode;
        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                let (r, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                ui.painter().image(
                    mark,
                    r,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "Agon"));
            }))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Agon").style(TextStyle::Label))
            .add(Spacer::grow())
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
            .add(Spacer::fixed(Space::S4))
            .show(ui, bar);
        if day != day_mode {
            action = Some(HomeAction::Mode(if day { Mode::Light } else { Mode::Dark }));
        }

        // The page under it, scrolling when the window is short.
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let width = (body.width() - 64.0).clamp(280.0, 1040.0);
        let columns = if width >= 760.0 { 3 } else { 2 };
        let gap = 16.0;
        let tile = vec2((width - gap * (columns as f32 - 1.0)) / columns as f32, 214.0);
        let games = hub.catalogue();
        let rows = games.len().div_ceil(columns);
        let tiles_height = rows as f32 * tile.y + (rows as f32 - 1.0) * gap;
        let table_rows = self.played.len().min(6);
        let table_height = if table_rows == 0 { 44.0 } else { 44.0 + table_rows as f32 * 44.0 };
        let height = 32.0 + 28.0 + 16.0 + tiles_height + 40.0 + 28.0 + 12.0 + table_height + 32.0;
        let chess_art = self.chess_art();
        let backgammon_art = self.backgammon_art();
        let checkers_art = self.checkers_art();
        let sea_art = self.sea_art();
        let four_art = self.four_art();
        let poker_art = self.poker_art(ui);
        let durak_art = self.durak_art(ui);
        let mancala_art = self.mancala_art(ui);
        let bulls_art = self.bulls_art(ui);
        let novel_art = self.novel_art(ui);
        let dots_art = self.dots_art(ui);
        let hex_art = self.hex_art(ui);
        let go_art = self.go_art(ui);

        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical()
            .id_salt("agon-home")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let (page, _) =
                    ui.allocate_exact_size(vec2(body.width(), height.max(body.height())), Sense::hover());
                let left = page.center().x - width / 2.0;
                let mut y = page.top() + 32.0;

                put(
                    ui,
                    Rect::from_min_size(pos2(left, y), vec2(width, 28.0)),
                    Text::new("Games").style(TextStyle::Heading),
                );
                y += 28.0 + 16.0;
                for (i, info) in games.iter().enumerate() {
                    let at = pos2(
                        left + (i % columns) as f32 * (tile.x + gap),
                        y + (i / columns) as f32 * (tile.y + gap),
                    );
                    let art = match info.id {
                        "chess" => chess_art,
                        "backgammon" => backgammon_art,
                        "checkers" => checkers_art,
                        "sea_battle" => sea_art,
                        "four_in_a_row" => four_art,
                        "poker" => poker_art,
                        "durak" => durak_art,
                        "mancala" => mancala_art,
                        "bulls_and_cows" => bulls_art,
                        "visual_novel" => novel_art,
                        "dots_and_boxes" => dots_art,
                        "hex" => hex_art,
                        "go" => go_art,
                        _ => None,
                    };
                    if game_tile(ui, &look, Rect::from_min_size(at, tile), info, art) {
                        action = Some(HomeAction::Open(info.id));
                    }
                }
                y += tiles_height + 40.0;

                put(
                    ui,
                    Rect::from_min_size(pos2(left, y), vec2(width, 28.0)),
                    Text::new("Played lately").style(TextStyle::Heading),
                );
                y += 28.0 + 12.0;
                let area = Rect::from_min_size(pos2(left, y), vec2(width, table_height));
                if self.played.is_empty() {
                    put(
                        ui,
                        area,
                        Text::new("No games yet. Yours will be kept here, move by move.")
                            .colour(t.muted),
                    );
                } else {
                    let played = &self.played;
                    let mut table = ui.new_child(UiBuilder::new().max_rect(area));
                    Table::new("agon-played", played.len().min(6))
                        .look(TableLook::Hollow)
                        .column(TableColumn::text("Game").width(140.0))
                        .column(TableColumn::text("Day").width(110.0))
                        .column(TableColumn::text("Players").grow())
                        .column(TableColumn::badge("Result").width(100.0))
                        .column(TableColumn::number("Moves").width(70.0))
                        .column(TableColumn::badge("Review").width(110.0))
                        .show(&mut table, |cell| {
                            let row = &played[cell.item];
                            match cell.column {
                                0 => {
                                    cell.icon_text(row.icon, row.game);
                                }
                                1 => {
                                    cell.text(&row.day);
                                }
                                2 => {
                                    cell.text(&row.players);
                                }
                                3 => {
                                    cell.badge(&row.result, Tone::Plain);
                                }
                                4 => {
                                    cell.number(&row.moves);
                                }
                                _ => {
                                    if row.analysed {
                                        cell.badge("Analysed", Tone::Good);
                                    }
                                }
                            }
                        });
                }
            });
        action
    }
}

/// One game as a tile: its picture, its name, a line on what it is. True when it was chosen.
fn game_tile(ui: &mut Ui, look: &Look, rect: Rect, info: &GameInfo, art: Option<egui::TextureId>) -> bool {
    let t = look.tokens;
    let sense = if info.ready { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, Id::unique("agon-tile").with(info.id), sense);
    let (ready, title) = (info.ready, info.title);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ready, title));
    let lit = ui
        .ctx()
        .animate_bool(response.id, info.ready && (response.hovered() || response.has_focus()));
    let fill = surface(ui, look, rect, 20.0, Role::Surface, 0.3 + 0.55 * lit).fill;

    // The picture.
    let frame = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(rect.width() - 20.0, 128.0));
    let ground = mix(fill, t.accent, if info.ready { 0.10 + 0.06 * lit } else { 0.05 });
    ui.painter().rect_filled(frame, 12.0, ground);
    match art {
        Some(texture) => {
            // The picture is wider than tall: its middle band fills the frame.
            let shown = (frame.height() / frame.width()) / (500.0 / 1200.0);
            let uv = Rect::from_min_max(
                pos2(0.0, 0.5 - shown.min(1.0) / 2.0),
                pos2(1.0, 0.5 + shown.min(1.0) / 2.0),
            );
            ui.painter().add(
                egui::epaint::RectShape::filled(frame, 12.0, Color32::WHITE).with_texture(texture, uv),
            );
        }
        None => {
            let ink = if info.ready {
                mix(t.accent, t.text, 0.3)
            } else {
                mix(t.muted, ground, 0.35)
            };
            Icon::new(game_icon(info.id)).size(44.0).paint(
                ui,
                Rect::from_center_size(frame.center(), Vec2::splat(44.0)),
                ink,
            );
        }
    }

    // The words.
    let words = Rect::from_min_max(
        pos2(rect.left() + 16.0, frame.bottom() + 12.0),
        pos2(rect.right() - 16.0, rect.bottom() - 10.0),
    );
    put(
        ui,
        Rect::from_min_size(words.min, vec2(words.width() - 70.0, 20.0)),
        Text::new(info.title)
            .style(TextStyle::Label)
            .colour(if info.ready { t.text } else { t.muted }),
    );
    if !info.ready {
        let mut corner = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    pos2(words.right() - 70.0, words.top() - 1.0),
                    pos2(words.right(), words.top() + 21.0),
                ))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        corner.add(Badge::new("Soon").height(20.0));
    }
    put(
        ui,
        Rect::from_min_size(words.min + vec2(0.0, 26.0), vec2(words.width(), 18.0)),
        Text::new(info.about).style(TextStyle::Caption).colour(t.muted),
    );
    response.clicked()
}
