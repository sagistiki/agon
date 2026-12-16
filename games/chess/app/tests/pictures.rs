//! Pictures of the screen's floating things, to look at: the new game popover, the menu of
//! endings, the promotion's choice, the model's reasons and a draw offer.
//! `cargo test -p mcp-chess --test pictures -- --ignored` writes target/check/pictures/.

use std::path::PathBuf;

use benthic::theme::Mode;
use chess_core::{Color, Game};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mcp_chess::session::{Opponent, Session};
use mcp_chess::sound::Sounds;
use mcp_chess::ui::ChessUi;

fn harness(session: &Session, mode: Mode) -> Harness<'static> {
    let mut chess = ChessUi::new(session.clone(), Sounds::silent());
    chess.set_mode(mode);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1120.0, 760.0))
        .with_pixels_per_point(2.0)
        .wgpu()
        .build_ui(move |ui| chess.show(ui));
    // The theme glides to its mode: let it arrive.
    harness.run_steps(40);
    harness
}

fn save(harness: &mut Harness<'_>, name: &str) {
    harness.run_steps(30);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/pictures");
    std::fs::create_dir_all(&dir).unwrap();
    harness
        .render()
        .unwrap()
        .save(dir.join(format!("{name}.png")))
        .unwrap();
}

fn click(harness: &mut Harness<'_>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(4);
}

fn against_model() -> Session {
    let session = Session::new();
    {
        let mut state = session.lock();
        state.new_game(Opponent::Model, Color::White, Game::new());
        state.model_label = Some("Claude Opus 5.5".to_owned());
        for (i, mv) in "e4 e5 Nf3 Nc6 Bc4 Bc5 c3 Nf6 d4 exd4 cxd4 Bb4+".split_whitespace().enumerate() {
            if i % 2 == 0 {
                let m = chess_core::parse_move(state.game.position(), mv).unwrap();
                state.board_move(m.from, m.to, m.promotion).unwrap();
            } else {
                state
                    .model_move(mv, Some("The check gains a tempo: White must block with the knight or the bishop, and I keep the pressure on e4."))
                    .unwrap();
            }
        }
    }
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
#[ignore = "writes pictures to look at"]
fn pictures() {
    // A piece chosen, its squares marked, the king in check, by day.
    let session = against_model();
    let mut h = harness(&session, Mode::Light);
    click(&mut h, "c1, white bishop");
    save(&mut h, "1-chosen-day");

    // The model's reasons shown, and its draw offer.
    click(&mut h, "Show the model's reasons");
    session.lock().offer_draw(Color::Black).unwrap();
    save(&mut h, "2-reasons-and-draw-day");

    // The same by night, with the new game popover open.
    let session = against_model();
    let mut h = harness(&session, Mode::Dark);
    click(&mut h, "New game");
    save(&mut h, "3-new-game-night");

    let mut h = harness(&session, Mode::Dark);
    click(&mut h, "End the game");
    save(&mut h, "4-end-menu-night");
    click(&mut h, "Resign");
    save(&mut h, "5-resign-dialog-night");

    // The promotion's choice.
    let session = Session::new();
    session.lock().new_game(
        Opponent::Person,
        Color::White,
        Game::from_fen("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap(),
    );
    let mut h = harness(&session, Mode::Dark);
    click(&mut h, "a7, white pawn");
    click(&mut h, "b8, black knight");
    save(&mut h, "6-promotion-night");

    // Not connected: how to connect.
    let session = Session::new();
    let mut h = harness(&session, Mode::Light);
    click(&mut h, "Connect");
    save(&mut h, "7-connect-day");
}
