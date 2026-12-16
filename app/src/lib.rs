//! Agon: the home of the games. One window with a home screen and the games inside it,
//! and one MCP server through which a model plays whichever game is open.

pub mod brand;
pub mod home;

use std::sync::Arc;

use game_mcp::hub::{GameInfo, Hub, Skills};
use game_mcp::records::Store;
use agon_backgammon::live::BackgammonGame;
use agon_checkers::live::CheckersGame;
use agon_sea_battle::live::SeaBattleGame;
use agon_four_in_a_row::live::FourGame;
use agon_poker::live::PokerGame;
use agon_durak::live::DurakGame;
use agon_mancala::live::MancalaGame;
use agon_bulls::live::BullsGame;
use agon_dots::live::DotsGame;
use agon_hex::live::HexGame;
use agon_go::live::GoGame;
use agon_novel::live::NovelGame;
use mcp_chess::live::ChessGame;

/// The live games, one of each. Clone it freely: the clones share the games.
#[derive(Clone, Default)]
pub struct Sessions {
    pub chess: mcp_chess::session::Session,
    pub backgammon: agon_backgammon::session::Session,
    pub checkers: agon_checkers::session::Session,
    pub sea_battle: agon_sea_battle::session::Session,
    pub four: agon_four_in_a_row::session::Session,
    pub poker: agon_poker::session::Session,
    pub durak: agon_durak::session::Session,
    pub mancala: agon_mancala::session::Session,
    pub bulls: agon_bulls::session::Session,
    pub dots: agon_dots::session::Session,
    pub hex: agon_hex::session::Session,
    pub go: agon_go::session::Session,
    pub flash: agon_flash::session::Session,
    pub novel: agon_novel::session::Session,
}

impl Sessions {
    pub fn new() -> Sessions {
        Sessions::default()
    }
}

/// The games that are listed and not built yet: none, for now.
pub const SOON: [GameInfo; 0] = [];

/// The icon that stands for a game on its tile.
pub fn game_icon(id: &str) -> &'static str {
    match id {
        "chess" => "crown",
        "backgammon" => "dice",
        "checkers" => "layers",
        "four_in_a_row" => "grid",
        "poker" => "deck",
        "durak" => "layers",
        "mancala" => "coins",
        "bulls_and_cows" => "notebook",
        "visual_novel" => "book",
        "dots_and_boxes" => "grid",
        "hex" => "shape-polygon",
        "go" => "contrast",
        "sea_battle" => "ship",
        "flash" => "bolt",
        _ => "gamepad",
    }
}

/// The games behind one hub. `store` false keeps everything in memory (tests).
pub fn hub(sessions: &Sessions, store: bool) -> Hub {
    if store {
        sessions.chess.lock().store = Some(Store::for_game("chess"));
        sessions.backgammon.lock().store = Some(Store::for_game("backgammon"));
        sessions.checkers.lock().store = Some(Store::for_game("checkers"));
        sessions.sea_battle.lock().store = Some(Store::for_game("sea_battle"));
        sessions.four.lock().store = Some(Store::for_game("four_in_a_row"));
        sessions.poker.lock().store = Some(Store::for_game("poker"));
        sessions.durak.lock().store = Some(Store::for_game("durak"));
        sessions.mancala.lock().store = Some(Store::for_game("mancala"));
        sessions.bulls.lock().store = Some(Store::for_game("bulls_and_cows"));
        sessions.dots.lock().store = Some(Store::for_game("dots_and_boxes"));
        sessions.hex.lock().store = Some(Store::for_game("hex"));
        sessions.go.lock().store = Some(Store::for_game("go"));
        sessions.novel.lock().store = Some(Store::for_game("visual_novel"));
    }
    Hub::new(
        vec![
            Arc::new(ChessGame::new(sessions.chess.clone())),
            Arc::new(BackgammonGame::new(sessions.backgammon.clone())),
            Arc::new(CheckersGame::new(sessions.checkers.clone())),
            Arc::new(SeaBattleGame::new(sessions.sea_battle.clone())),
            Arc::new(FourGame::new(sessions.four.clone())),
            Arc::new(PokerGame::new(sessions.poker.clone())),
            Arc::new(DurakGame::new(sessions.durak.clone())),
            Arc::new(MancalaGame::new(sessions.mancala.clone())),
            Arc::new(BullsGame::new(sessions.bulls.clone())),
            Arc::new(DotsGame::new(sessions.dots.clone())),
            Arc::new(HexGame::new(sessions.hex.clone())),
            Arc::new(GoGame::new(sessions.go.clone())),
            Arc::new(NovelGame::new(sessions.novel.clone())),
            Arc::new(agon_flash::live::FlashGame::new(sessions.flash.clone())),
        ],
        SOON.to_vec(),
        Skills {
            tools: include_str!("../../skills/agon/tree/tools.md"),
            study: include_str!("../../skills/agon/tree/study.md"),
        },
    )
}
