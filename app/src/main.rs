//! Agon's window. It opens on the home screen, holds the live games, and serves them to MCP
//! clients on loopback: `http://127.0.0.1:7878/mcp` (`AGON_PORT` changes the port).

use std::sync::Arc;

use agon::home::{Home, HomeAction};
use benthic::motion::Pages;
use benthic::palette::Scheme;
use benthic::theme::{Direction, Finish, Mode, Theme};
use eframe::egui;
use game_mcp::hub::{Hub, HubHost};
use agon_backgammon::ui::BackgammonUi;
use agon_checkers::ui::CheckersUi;
use agon_sea_battle::ui::SeaBattleUi;
use agon_four_in_a_row::ui::FourUi;
use agon_poker::ui::PokerUi;
use agon_durak::ui::DurakUi;
use agon_mancala::ui::MancalaUi;
use agon_bulls::ui::BullsUi;
use agon_dots::ui::DotsUi;
use agon_hex::ui::HexUi;
use agon_go::ui::GoUi;
use agon_flash::ui::FlashUi;
use agon_novel::ui::NovelUi;
use mcp_chess::sound::Sounds;
use mcp_chess::ui::ChessUi;

/// What the window shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Place {
    Home,
    Chess,
    Backgammon,
    Checkers,
    SeaBattle,
    Four,
    Poker,
    Durak,
    Mancala,
    Bulls,
    Dots,
    Hex,
    Go,
    Novel,
    Flash,
}

struct App {
    hub: Hub,
    home: Home,
    chess: ChessUi,
    backgammon: BackgammonUi,
    checkers: CheckersUi,
    sea: SeaBattleUi,
    four: FourUi,
    poker: PokerUi,
    durak: DurakUi,
    mancala: MancalaUi,
    bulls: BullsUi,
    dots: DotsUi,
    hex: HexUi,
    go: GoUi,
    novel: NovelUi,
    flash: FlashUi,
    place: Place,
    /// Why the MCP server is not up, when it is not.
    server_error: Option<String>,
    told: bool,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        benthic::window::resize_edges(ui.ctx());
        benthic::window::place_lights(ui.ctx(), frame, 52.0);
        if let Some(error) = &self.server_error
            && !std::mem::replace(&mut self.told, true)
        {
            benthic::feedback::Toasts::push(
                ui.ctx(),
                benthic::feedback::Toast::bad("The MCP server did not start")
                    .text(error.clone())
                    .seconds(0.0),
            );
        }
        // The same look on every screen, in the mode chosen on any of them.
        let mode = self.chess.mode();
        self.backgammon.set_mode(mode);
        self.checkers.set_mode(mode);
        self.sea.set_mode(mode);
        self.four.set_mode(mode);
        self.poker.set_mode(mode);
        self.durak.set_mode(mode);
        self.mancala.set_mode(mode);
        self.bulls.set_mode(mode);
        self.dots.set_mode(mode);
        self.hex.set_mode(mode);
        self.go.set_mode(mode);
        self.novel.set_mode(mode);
        self.flash.set_mode(mode);
        let mut theme = Theme::new(Scheme::BLUE)
            .mode(mode)
            .direction(Direction::Ltr);
        if self.chess.glass {
            theme = theme.floating_finish(Finish::Glass);
        }
        benthic::install(ui.ctx(), theme);
        let day = match mode {
            Mode::Light => true,
            Mode::Dark => false,
            Mode::System => benthic::look(ui).night < 0.5,
        };

        // The model opens a game through its tools; the person through a tile.
        self.place = match self.hub.opened() {
            Some("chess") => Place::Chess,
            Some("backgammon") => Place::Backgammon,
            Some("checkers") => Place::Checkers,
            Some("sea_battle") => Place::SeaBattle,
            Some("four_in_a_row") => Place::Four,
            Some("poker") => Place::Poker,
            Some("durak") => Place::Durak,
            Some("mancala") => Place::Mancala,
            Some("bulls_and_cows") => Place::Bulls,
            Some("dots_and_boxes") => Place::Dots,
            Some("hex") => Place::Hex,
            Some("go") => Place::Go,
            Some("visual_novel") => Place::Novel,
            Some("flash") => Place::Flash,
            _ => Place::Home,
        };
        let mut asked = None;
        let mut go_home = false;
        let (home, chess, backgammon, checkers, sea, four, poker, durak, mancala, bulls, dots, hex, go, novel, flash, hub) = (
            &mut self.home,
            &mut self.chess,
            &mut self.backgammon,
            &mut self.checkers,
            &mut self.sea,
            &mut self.four,
            &mut self.poker,
            &mut self.durak,
            &mut self.mancala,
            &mut self.bulls,
            &mut self.dots,
            &mut self.hex,
            &mut self.go,
            &mut self.novel,
            &mut self.flash,
            &self.hub,
        );
        Pages::new(&self.place)
            .order(|place| *place as i64)
            .id_salt("agon-places")
            .show(ui, |ui, place| match place {
                Place::Home => {
                    if let Some(action) = home.show(ui, hub, day) {
                        asked = Some(action);
                    }
                }
                Place::Chess => {
                    chess.show(ui);
                    go_home |= chess.go_home;
                }
                Place::Backgammon => {
                    backgammon.show(ui);
                    go_home |= backgammon.go_home;
                }
                Place::Checkers => {
                    checkers.show(ui);
                    go_home |= checkers.go_home;
                }
                Place::SeaBattle => {
                    sea.show(ui);
                    go_home |= sea.go_home;
                }
                Place::Four => {
                    four.show(ui);
                    go_home |= four.go_home;
                }
                Place::Poker => {
                    poker.show(ui);
                    go_home |= poker.go_home;
                }
                Place::Durak => {
                    durak.show(ui);
                    go_home |= durak.go_home;
                }
                Place::Mancala => {
                    mancala.show(ui);
                    go_home |= mancala.go_home;
                }
                Place::Bulls => {
                    bulls.show(ui);
                    go_home |= bulls.go_home;
                }
                Place::Dots => {
                    dots.show(ui);
                    go_home |= dots.go_home;
                }
                Place::Hex => {
                    hex.show(ui);
                    go_home |= hex.go_home;
                }
                Place::Go => {
                    go.show(ui);
                    go_home |= go.go_home;
                }
                Place::Novel => {
                    novel.show(ui);
                    go_home |= novel.go_home;
                }
                Place::Flash => {
                    flash.show(ui);
                    go_home |= flash.go_home;
                }
            });
        // Day or night and the sounds are one choice for the whole window.
        // Chess keeps the choice; the screen shown may have changed it.
        let (shown_mode, shown_muted) = match self.place {
            Place::Backgammon => (self.backgammon.mode(), self.backgammon.sounds.muted),
            Place::Checkers => (self.checkers.mode(), self.checkers.sounds.muted),
            Place::SeaBattle => (self.sea.mode(), self.sea.sounds.muted),
            Place::Four => (self.four.mode(), self.four.sounds.muted),
            Place::Poker => (self.poker.mode(), self.poker.sounds.muted),
            Place::Durak => (self.durak.mode(), self.durak.sounds.muted),
            Place::Mancala => (self.mancala.mode(), self.mancala.sounds.muted),
            Place::Bulls => (self.bulls.mode(), self.bulls.sounds.muted),
            Place::Dots => (self.dots.mode(), self.dots.sounds.muted),
            Place::Hex => (self.hex.mode(), self.hex.sounds.muted),
            Place::Go => (self.go.mode(), self.go.sounds.muted),
            Place::Novel => (self.novel.mode(), self.novel.sounds.muted),
            Place::Flash => (self.flash.mode(), self.flash.muted),
            _ => (self.chess.mode(), self.chess.sounds.muted),
        };
        if shown_mode != mode {
            self.chess.set_mode(shown_mode);
        }
        self.chess.sounds.muted = shown_muted;
        self.backgammon.sounds.muted = shown_muted;
        self.checkers.sounds.muted = shown_muted;
        self.sea.sounds.muted = shown_muted;
        self.four.sounds.muted = shown_muted;
        self.poker.sounds.muted = shown_muted;
        self.durak.sounds.muted = shown_muted;
        self.mancala.sounds.muted = shown_muted;
        self.bulls.sounds.muted = shown_muted;
        self.dots.sounds.muted = shown_muted;
        self.hex.sounds.muted = shown_muted;
        self.go.sounds.muted = shown_muted;
        self.novel.sounds.muted = shown_muted;
        self.flash.muted = shown_muted;
        match asked {
            Some(HomeAction::Open(id)) => {
                // Entered from the menu: the seat is empty until a model opens the game.
                self.hub.enter(id);
            }
            Some(HomeAction::Mode(mode)) => self.chess.set_mode(mode),
            None => {}
        }
        if go_home {
            self.hub.close();
        }
        // The person let the model go (the ✕ beside "Connected", confirmed).
        if game_ui::take_disconnect(ui.ctx()) {
            self.hub.unseat();
        }
        // The person took their seat back from the model playing for them.
        if game_ui::take_disconnect_you(ui.ctx()) {
            self.hub.unseat_you();
        }

        // A picture of the window, when one was asked for (a test hook).
        if let Some(path) = self.hub.take_screenshot() {
            ui.ctx().request_screenshot(move |image| {
                let [w, h] = image.resolution();
                let bytes: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
                if let Some(size) = tiny_skia::IntSize::from_wh(w as u32, h as u32)
                    && let Some(pixmap) = tiny_skia::Pixmap::from_vec(bytes, size)
                {
                    let _ = pixmap.save_png(&path);
                }
            });
            ui.ctx().request_repaint();
        }
        // A game's screen shows the toasts itself (it answers their buttons).
        if self.place == Place::Home {
            benthic::feedback::Toasts::show(ui.ctx());
        }
    }
}

/// The mark as the window's own icon.
fn window_icon() -> egui::IconData {
    let pixmap = agon::brand::mark(256);
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    egui::IconData {
        rgba,
        width: 256,
        height: 256,
    }
}

fn main() -> eframe::Result {
    let sessions = agon::Sessions::new();
    let hub = agon::hub(&sessions, true);

    let port = game_mcp::hub::port();
    let server_error = match game_mcp::http::serve(Arc::new(HubHost::new(hub.clone())), port) {
        Ok(server) => {
            eprintln!("agon: MCP server at {}", server.url());
            None
        }
        Err(e) => {
            eprintln!("agon: could not listen on 127.0.0.1:{port}: {e}");
            Some(format!("Port {port} is taken: {e}. Is another Agon open?"))
        }
    };

    // The window's GPU device, with what Ruffle draws Flash games with.
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(new) = &mut wgpu_options.wgpu_setup {
        new.device_descriptor = Arc::new(agon_flash::movie::device_descriptor);
    }
    let options = eframe::NativeOptions {
        wgpu_options,
        viewport: benthic::window::unified(
            egui::ViewportBuilder::default()
                .with_title("Agon")
                .with_icon(window_icon())
                .with_inner_size([1120.0, 760.0])
                .with_min_inner_size([760.0, 560.0]),
        ),
        ..Default::default()
    };
    eframe::run_native(
        "Agon",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            sessions.chess.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.backgammon.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.checkers.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.sea_battle.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.four.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.poker.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.durak.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.mancala.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.bulls.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.dots.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.hex.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.go.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            sessions.novel.on_change(move || ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            hub.on_change(move || ctx.request_repaint());
            let mut chess = ChessUi::new(sessions.chess, Sounds::new());
            chess.has_home = true;
            let mut backgammon = BackgammonUi::new(sessions.backgammon, Sounds::new());
            backgammon.has_home = true;
            let mut checkers = CheckersUi::new(sessions.checkers, Sounds::new());
            checkers.has_home = true;
            let mut sea = SeaBattleUi::new(sessions.sea_battle, Sounds::new());
            sea.has_home = true;
            let mut four = FourUi::new(sessions.four, Sounds::new());
            four.has_home = true;
            let mut poker = PokerUi::new(sessions.poker, Sounds::new());
            poker.has_home = true;
            let mut durak = DurakUi::new(sessions.durak, Sounds::new());
            durak.has_home = true;
            let mut mancala = MancalaUi::new(sessions.mancala, Sounds::new());
            mancala.has_home = true;
            let mut bulls = BullsUi::new(sessions.bulls, Sounds::new());
            bulls.has_home = true;
            let mut dots = DotsUi::new(sessions.dots, Sounds::new());
            dots.has_home = true;
            let mut hex = HexUi::new(sessions.hex, Sounds::new());
            hex.has_home = true;
            let mut go = GoUi::new(sessions.go, Sounds::new());
            go.has_home = true;
            let mut novel = NovelUi::new(sessions.novel, Sounds::new());
            novel.has_home = true;
            let ctx = cc.egui_ctx.clone();
            sessions.flash.on_change(move || ctx.request_repaint());
            let mut flash = FlashUi::new(sessions.flash.clone(), agon_flash::ui::games_folder());
            flash.has_home = true;
            // AGON_FLASH_OPEN=<file.swf> opens Agon on that Flash game.
            if let Some(path) = std::env::var_os("AGON_FLASH_OPEN").map(std::path::PathBuf::from) {
                flash.open_later(path);
                hub.enter("flash");
            }
            let mut home = Home::default();
            // Glass on the floating things and the 3D boards, where the GPU is there for them.
            if let Some(state) = cc.wgpu_render_state.as_ref() {
                benthic::glass::install(&cc.egui_ctx, state);
                chess.glass = true;
                chess.set_gpu(state.clone());
                backgammon.set_gpu(state.clone());
                checkers.set_gpu(state.clone());
                sea.set_gpu(state.clone());
                four.set_gpu(state.clone());
                poker.set_gpu(state.clone());
                durak.set_gpu(state.clone());
                mancala.set_gpu(state.clone());
                dots.set_gpu(state.clone());
                hex.set_gpu(state.clone());
                go.set_gpu(state.clone());
                flash.set_gpu(state.clone(), cc.egui_ctx.clone());
                home.set_gpu(state.clone());
            }
            Ok(Box::new(App {
                hub,
                home,
                chess,
                backgammon,
                checkers,
                sea,
                four,
                poker,
                durak,
                mancala,
                bulls,
                dots,
                hex,
                go,
                novel,
                flash,
                place: Place::Home,
                server_error,
                told: false,
            }))
        }),
    )
}
