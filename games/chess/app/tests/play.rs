//! The board played by hand, through the screen's own controls: clicks, a drag, the
//! promotion's choice, and the buttons of the bar.

use chess_core::{Color, Game, Outcome, PieceKind, Square};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mcp_chess::session::{Event, Opponent, Session};
use mcp_chess::sound::Sounds;
use mcp_chess::ui::ChessUi;

fn harness(session: &Session) -> Harness<'static> {
    let mut chess = ChessUi::new(session.clone(), Sounds::silent());
    Harness::builder()
        .with_size(egui::vec2(1120.0, 760.0))
        .build_ui(move |ui| chess.show(ui))
}

fn two_people(fen: Option<&str>) -> Session {
    let session = Session::new();
    let game = fen.map_or_else(Game::new, |fen| Game::from_fen(fen).unwrap());
    session.lock().new_game(Opponent::Person, Color::White, game);
    session.lock().events.clear();
    session
}

fn click(harness: &mut Harness<'_>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

fn sans(session: &Session) -> Vec<String> {
    session.lock().game.history().iter().map(|p| p.san.clone()).collect()
}

#[test]
fn moves_by_clicking() {
    let session = two_people(None);
    let mut h = harness(&session);
    h.run_steps(3);
    click(&mut h, "e2, white pawn");
    click(&mut h, "e4");
    click(&mut h, "e7, black pawn");
    click(&mut h, "e5");
    click(&mut h, "g1, white knight");
    click(&mut h, "f3");
    assert_eq!(sans(&session), ["e4", "e5", "Nf3"]);
    // A capture by clicking the piece to take.
    click(&mut h, "d7, black pawn");
    click(&mut h, "d5");
    click(&mut h, "e4, white pawn");
    click(&mut h, "d5, black pawn");
    assert_eq!(sans(&session).last().unwrap(), "exd5");
    // Choosing another of one's own pieces changes the choice; a square it cannot reach is refused.
    session.lock().events.clear();
    click(&mut h, "b8, black knight");
    click(&mut h, "g8, black knight");
    click(&mut h, "g4");
    assert_eq!(sans(&session).len(), 5);
    assert!(session.lock().events.is_empty());
    // The other side's piece cannot be picked up.
    click(&mut h, "f3, white knight");
    click(&mut h, "g5");
    assert_eq!(sans(&session).len(), 5);
}

#[test]
fn a_drag_moves_a_piece() {
    let session = two_people(None);
    let mut h = harness(&session);
    h.run_steps(3);
    let from = h.get_by_label("d2, white pawn").rect().center();
    let to = h.get_by_label("d4").rect().center();
    h.drag_at(from);
    h.run_steps(2);
    h.hover_at(from + (to - from) * 0.5);
    h.run_steps(2);
    h.drop_at(to);
    h.run_steps(3);
    assert_eq!(sans(&session), ["d4"]);
    // Dropped where it cannot go: it goes back.
    let from = h.get_by_label("g8, black knight").rect().center();
    let to = h.get_by_label("g5").rect().center();
    h.drag_at(from);
    h.run_steps(2);
    h.hover_at(to);
    h.run_steps(2);
    h.drop_at(to);
    h.run_steps(3);
    assert_eq!(sans(&session), ["d4"]);
}

#[test]
fn a_promotion_asks_for_its_piece() {
    let session = two_people(Some("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1"));
    let mut h = harness(&session);
    h.run_steps(3);
    click(&mut h, "a7, white pawn");
    click(&mut h, "b8, black knight");
    // Nothing is played until the piece is chosen.
    assert!(sans(&session).is_empty());
    click(&mut h, "Promote to knight");
    assert_eq!(sans(&session), ["axb8=N"]);
    let b8 = session.lock().game.position().piece_at(Square::parse("b8").unwrap());
    assert_eq!(b8.unwrap().kind, PieceKind::Knight);

    // Escape closes the choice and plays nothing.
    let session = two_people(Some("4k3/P7/8/8/8/8/8/4K3 w - - 0 1"));
    let mut h = harness(&session);
    h.run_steps(3);
    click(&mut h, "a7, white pawn");
    click(&mut h, "a8");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(sans(&session).is_empty());
    click(&mut h, "a7, white pawn");
    click(&mut h, "a8");
    click(&mut h, "Promote to queen");
    assert_eq!(sans(&session), ["a8=Q+"]);
}

#[test]
fn the_bar_takes_back_ends_and_starts() {
    let session = two_people(None);
    let mut h = harness(&session);
    h.run_steps(3);
    click(&mut h, "e2, white pawn");
    click(&mut h, "e4");
    click(&mut h, "e7, black pawn");
    click(&mut h, "e5");
    click(&mut h, "Take back");
    assert_eq!(sans(&session), ["e4"]);

    // Resigning asks first.
    click(&mut h, "End the game");
    click(&mut h, "Resign");
    assert!(!session.lock().finished());
    click(&mut h, "Keep playing");
    assert!(!session.lock().finished());
    click(&mut h, "End the game");
    click(&mut h, "Resign");
    h.run_steps(3);
    // The dialog's own button, not the menu's row (which has closed).
    click(&mut h, "Resign");
    assert_eq!(
        session.lock().game.outcome(),
        Some(Outcome::Resignation { winner: Color::White })
    );
    // The card over the board starts the next game.
    click(&mut h, "Play again");
    assert!(sans(&session).is_empty());
    assert!(!session.lock().finished());

    // Stopped with no result.
    click(&mut h, "d2, white pawn");
    click(&mut h, "d4");
    click(&mut h, "End the game");
    click(&mut h, "End with no result");
    assert!(session.lock().stopped);
    assert!(session.lock().events.iter().any(|e| matches!(e, Event::Stopped)) || session.lock().finished());
    click(&mut h, "Look at the board");
    // A new game from the bar, against a model, as Black.
    click(&mut h, "New game");
    click(&mut h, "A model");
    // ("Black" is also the name on a player's card: the popover's is drawn last.)
    h.get_all_by_label("Black").last().unwrap().click();
    h.run_steps(3);
    click(&mut h, "Start");
    let state = session.lock();
    assert_eq!((state.opponent, state.person), (Opponent::Model, Color::Black));
    assert!(state.game.history().is_empty());
}

#[test]
fn against_a_model_only_ones_own_side_moves() {
    let session = Session::new();
    session.lock().new_game(Opponent::Model, Color::White, Game::new());
    let mut h = harness(&session);
    h.run_steps(3);
    click(&mut h, "e2, white pawn");
    click(&mut h, "e4");
    assert_eq!(sans(&session), ["e4"]);
    // It is the model's move: the board takes none, for either colour.
    click(&mut h, "e7, black pawn");
    click(&mut h, "e5");
    click(&mut h, "d2, white pawn");
    click(&mut h, "d4");
    assert_eq!(sans(&session), ["e4"]);
    // The model answers through its tool, and the board is the person's again.
    session.lock().model_move("c5", Some("The Sicilian.")).unwrap();
    h.run_steps(3);
    click(&mut h, "g1, white knight");
    click(&mut h, "f3");
    assert_eq!(sans(&session), ["e4", "c5", "Nf3"]);
    // The model's reasons are hidden until asked for.
    assert!(h.query_by_label("The Sicilian.").is_none());
    click(&mut h, "Show the model's reasons");
    assert!(h.query_by_label("The Sicilian.").is_some());
    // The model offers a draw; the person declines on its card.
    session.lock().offer_draw(Color::Black).unwrap();
    h.run_steps(3);
    click(&mut h, "Decline");
    assert_eq!(session.lock().draw_offer, None);
    assert!(!session.lock().finished());
}
