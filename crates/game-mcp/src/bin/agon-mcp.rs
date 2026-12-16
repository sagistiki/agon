//! Headless MCP stdio server for Agon.
//!
//! Serves Agon's full MCP protocol surface (`initialize`, `tools/list`, `game_list`, `game_help`,
//! and all tool schemas) without opening a macOS GPU window. Useful for headless MCP inspectors,
//! registry health checks (such as Glama), and Linux containers.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use game_mcp::hub::{Action, GameInfo, Hub, HubHost, LiveGame, Skills};
use game_mcp::records::Store;
use serde_json::{Value, json};

const DESKTOP_REQUIRED: &str = "Live gameplay requires Agon's native macOS window. \
Install on macOS with `brew install --cask --no-quarantine sagistiki/tap/agon` \
or download from https://github.com/sagistiki/agon/releases/latest.";

struct CatalogGame {
    info: GameInfo,
    help: &'static str,
}

impl LiveGame for CatalogGame {
    fn info(&self) -> GameInfo {
        self.info
    }

    fn help(&self) -> &'static str {
        self.help
    }

    fn state(&self) -> String {
        DESKTOP_REQUIRED.to_owned()
    }

    fn picture(&self, _size: u32) -> (String, Vec<u8>) {
        (DESKTOP_REQUIRED.to_owned(), Vec::new())
    }

    fn start(&self, _options: &Value) -> Result<String, String> {
        Err(DESKTOP_REQUIRED.to_owned())
    }

    fn play(&self, _text: &str, _reason: Option<&str>) -> Result<String, String> {
        Err(DESKTOP_REQUIRED.to_owned())
    }

    fn wait(&self, _timeout: Duration) -> bool {
        false
    }

    fn actions(&self) -> Vec<Action> {
        Vec::new()
    }

    fn act(&self, _action: &str) -> Result<String, String> {
        Err(DESKTOP_REQUIRED.to_owned())
    }

    fn record(&self) -> Value {
        json!({ "game": self.info.id, "note": DESKTOP_REQUIRED })
    }

    fn save(&self) -> Result<PathBuf, String> {
        Err(DESKTOP_REQUIRED.to_owned())
    }

    fn store(&self) -> Option<Store> {
        None
    }

    fn model_name(&self) -> String {
        String::new()
    }

    fn seen(&self, _introduced: Option<(&str, &str)>) {}
}

fn game(id: &'static str, title: &'static str, about: &'static str, help: &'static str) -> Arc<dyn LiveGame> {
    Arc::new(CatalogGame {
        info: GameInfo { id, title, about, ready: true },
        help,
    })
}

fn main() -> std::io::Result<()> {
    let games = vec![
        game("chess", "Chess", "The classic: two armies of sixteen, mate the king.", include_str!("../../../../skills/agon/tree/games/chess.md")),
        game("backgammon", "Backgammon", "A race of fifteen checkers, decided by two dice.", include_str!("../../../../skills/agon/tree/games/backgammon.md")),
        game("checkers", "Checkers", "Jump over their pieces, crown your own.", include_str!("../../../../skills/agon/tree/games/checkers.md")),
        game("sea_battle", "Sea battle", "Hidden fleets: find theirs before they find yours.", include_str!("../../../../skills/agon/tree/games/sea_battle.md")),
        game("four_in_a_row", "Four in a row", "Drop discs into columns, line up four.", include_str!("../../../../skills/agon/tree/games/four_in_a_row.md")),
        game("poker", "Poker", "Hold'em for two to six, the last stack standing.", include_str!("../../../../skills/agon/tree/games/poker.md")),
        game("durak", "Durak", "Beat, throw in or take; the last one holding cards loses.", include_str!("../../../../skills/agon/tree/games/durak.md")),
        game("mancala", "Mancala", "Sow stones around the pits, gather the most.", include_str!("../../../../skills/agon/tree/games/mancala.md")),
        game("bulls_and_cows", "Bulls and Cows", "Crack the other's secret code of different digits.", include_str!("../../../../skills/agon/tree/games/bulls_and_cows.md")),
        game("dots_and_boxes", "Dots and Boxes", "Draw lines, close boxes, claim the most.", include_str!("../../../../skills/agon/tree/games/dots_and_boxes.md")),
        game("hex", "Hex", "Join your two sides of the board before they join theirs.", include_str!("../../../../skills/agon/tree/games/hex.md")),
        game("go", "Go", "Surround more of the board than they do, stone by stone.", include_str!("../../../../skills/agon/tree/games/go.md")),
        game("visual_novel", "Visual Novel", "A story you tell together, a chapter and an ASCII picture at a time.", include_str!("../../../../skills/agon/tree/games/visual_novel.md")),
        game("flash", "Flash", "Your own Flash games, played here.", include_str!("../../../../skills/agon/tree/games/flash.md")),
    ];

    let hub = Hub::new(
        games,
        Vec::new(),
        Skills {
            tools: include_str!("../../../../skills/agon/tree/tools.md"),
            study: include_str!("../../../../skills/agon/tree/study.md"),
        },
    );

    game_mcp::stdio::serve(Arc::new(HubHost::new(hub)))
}
