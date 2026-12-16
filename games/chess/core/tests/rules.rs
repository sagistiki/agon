//! The rules beyond counting moves: how games end, the special moves, and the notations.

use chess_core::{
    Color, DrawReason, Game, MoveError, MoveKind, Outcome, PieceKind, Position, START_FEN, Square,
    parse_move, pgn, san,
};

fn sq(name: &str) -> Square {
    Square::parse(name).unwrap()
}

fn play(game: &mut Game, moves: &str) {
    for mv in moves.split_whitespace() {
        if let Err(e) = game.play_text(mv).map(|_| ()) {
            panic!("{mv}: {e}\n{}", game.position().ascii());
        }
    }
}

#[test]
fn fen_round_trips() {
    for fen in [
        START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 12 40",
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2",
    ] {
        assert_eq!(Position::from_fen(fen).unwrap().to_fen(), fen);
    }
}

#[test]
fn fen_refuses_nonsense() {
    for fen in [
        "",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBN w KQkq - 0 1",
        "rnbqkbnr/pppppppp/9/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR x KQkq - 0 1",
        "rnbq1bnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", // no black king
        "4k3/8/8/8/8/8/8/P3K3 w - - 0 1",                           // pawn on the first rank
        "4k3/8/8/8/8/8/4R3/4K3 w - - 0 1", // Black is in check with White to move
    ] {
        assert!(Position::from_fen(fen).is_err(), "{fen}");
    }
}

#[test]
fn fen_drops_rights_the_board_does_not_hold() {
    let position = Position::from_fen("4k2r/8/8/8/8/8/8/R3K3 w KQkq e3 0 1").unwrap();
    assert_eq!(position.to_fen(), "4k2r/8/8/8/8/8/8/R3K3 w Qk - 0 1");
}

#[test]
fn fools_mate() {
    let mut game = Game::new();
    play(&mut game, "f3 e5 g4 Qh4#");
    assert_eq!(game.outcome(), Some(Outcome::Checkmate { winner: Color::Black }));
    assert_eq!(game.history().last().unwrap().san, "Qh4#");
    assert!(game.legal_moves().is_empty());
    assert_eq!(game.play_text("a3").err(), Some(MoveError::GameOver));
}

#[test]
fn scholars_mate_and_san_marks() {
    let mut game = Game::new();
    play(&mut game, "e4 e5 Bc4 Nc6 Qh5 Nf6 Qxf7#");
    assert_eq!(game.outcome(), Some(Outcome::Checkmate { winner: Color::White }));
    let sans: Vec<&str> = game.history().iter().map(|p| p.san.as_str()).collect();
    assert_eq!(sans, ["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"]);
}

#[test]
fn stalemate() {
    let mut game = Game::from_fen("7k/5Q2/8/8/8/8/8/K7 w - - 0 1").unwrap();
    play(&mut game, "Qg6");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::Stalemate)));
}

#[test]
fn castling_both_sides_and_its_limits() {
    let mut game = Game::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
    play(&mut game, "O-O O-O-O");
    assert_eq!(game.fen(), "2kr3r/8/8/8/8/8/8/R4RK1 w - - 2 2");

    // Through check: the f1 square is attacked, so only the queenside is left.
    let position = Position::from_fen("r3k2r/8/8/8/8/5r2/8/R3K2R w KQkq - 0 1").unwrap();
    let castles: Vec<MoveKind> = position
        .legal_moves()
        .iter()
        .filter(|m| m.is_castle())
        .map(|m| m.kind)
        .collect();
    assert_eq!(castles, [MoveKind::CastleQueenside]);

    // In check: no castling at all.
    let position = Position::from_fen("r3k2r/8/8/8/8/4r3/8/R3K2R w KQkq - 0 1").unwrap();
    assert!(position.legal_moves().iter().all(|m| !m.is_castle()));

    // The rook may cross an attacked square (b1) on the queenside.
    let position = Position::from_fen("r3k2r/8/8/8/8/1r6/8/R3K2R w KQkq - 0 1").unwrap();
    assert!(position.legal_moves().iter().any(|m| m.kind == MoveKind::CastleQueenside));

    // A rook that moved and came back has lost its right.
    let mut game = Game::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
    play(&mut game, "Rh2 Ke7 Rh1 Ke8");
    assert!(game.legal_moves().iter().all(|m| m.kind != MoveKind::CastleKingside));
    assert!(game.legal_moves().iter().any(|m| m.kind == MoveKind::CastleQueenside));

    // A rook taken on its corner takes the right with it.
    let mut game = Game::from_fen("r3k2r/8/8/8/8/8/6b1/R3K2R b KQkq - 0 1").unwrap();
    play(&mut game, "Bxh1");
    assert_eq!(game.position().castling.white_kingside, false);
    assert_eq!(game.position().castling.white_queenside, true);
}

#[test]
fn en_passant_only_right_away() {
    let mut game = Game::new();
    play(&mut game, "e4 a6 e5 d5");
    assert_eq!(game.position().en_passant, Some(sq("d6")));
    let mut now = game.clone();
    play(&mut now, "exd6");
    assert_eq!(now.position().piece_at(sq("d5")), None);
    assert_eq!(now.history().last().unwrap().captured.unwrap().kind, PieceKind::Pawn);
    // A move later the chance is gone.
    play(&mut game, "h3 h6");
    assert!(game.play_text("exd6").is_err());
}

#[test]
fn promotion_needs_its_piece() {
    let mut game = Game::from_fen("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
    assert!(matches!(game.play_text("a8"), Err(MoveError::Ambiguous(..))));
    assert!(matches!(game.play_text("a7a8"), Err(MoveError::Ambiguous(..))));
    assert!(game.play_squares(sq("a7"), sq("a8"), None).is_err());
    let mut under = game.clone();
    play(&mut under, "axb8=N");
    assert_eq!(under.position().piece_at(sq("b8")).unwrap().kind, PieceKind::Knight);
    play(&mut game, "a8=Q");
    assert_eq!(game.history().last().unwrap().san, "a8=Q");
    assert_eq!(game.position().piece_at(sq("a8")).unwrap().kind, PieceKind::Queen);
    for text in ["a8Q", "a7a8q", "a7a8=Q", "a8=Q+", "a8q"] {
        let mut again = Game::from_fen("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        again.play_text(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    }
}

#[test]
fn san_disambiguation() {
    // Two knights that can reach d2: by file. Two rooks on one file: by rank.
    let position = Position::from_fen("4k3/8/8/8/8/R7/8/RN2KN2 w - - 0 1").unwrap();
    let names: Vec<String> = position.legal_moves().iter().map(|&m| san(&position, m)).collect();
    assert!(names.contains(&"Nbd2".to_owned()), "{names:?}");
    assert!(names.contains(&"Nfd2".to_owned()), "{names:?}");
    assert!(names.contains(&"R1a2".to_owned()), "{names:?}");
    assert!(names.contains(&"R3a2".to_owned()), "{names:?}");
    // Three queens: by rank where the file is shared, by both where neither is enough.
    let position = Position::from_fen("6k1/8/8/8/Q6Q/8/8/Q3K3 w - - 0 1").unwrap();
    let names: Vec<String> = position.legal_moves().iter().map(|&m| san(&position, m)).collect();
    for name in ["Q4d1", "Q1d1", "Q1d4", "Qa4d4", "Qhd4"] {
        assert!(names.contains(&name.to_owned()), "{name} in {names:?}");
    }
    // Every SAN reads back as the same move.
    for fen in [
        START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "6k1/8/8/8/Q6Q/8/8/Q3K3 w - - 0 1",
    ] {
        let position = Position::from_fen(fen).unwrap();
        for mv in position.legal_moves() {
            let text = san(&position, mv);
            assert_eq!(parse_move(&position, &text), Ok(mv), "{text} in {fen}");
            assert_eq!(parse_move(&position, &mv.uci()), Ok(mv), "{mv} in {fen}");
        }
    }
}

#[test]
fn reads_what_people_write() {
    let position = Position::start();
    let e4 = parse_move(&position, "e4").unwrap();
    for text in ["e2e4", "e2-e4", " e4 ", "e4!", "e4?!", "E2E4"] {
        assert_eq!(parse_move(&position, text).ok(), Some(e4), "{text}");
    }
    let nf3 = parse_move(&position, "Nf3").unwrap();
    for text in ["nf3", "Ngf3", "Ng1f3", "g1f3", "Nf3+"] {
        assert_eq!(parse_move(&position, text).ok(), Some(nf3), "{text}");
    }
    assert!(matches!(parse_move(&position, "Nf6"), Err(MoveError::Illegal(_))));
    assert!(matches!(parse_move(&position, "e5"), Err(MoveError::Illegal(_))));
    assert!(matches!(parse_move(&position, "O-O"), Err(MoveError::Illegal(_))));
    assert!(matches!(parse_move(&position, "hello"), Err(MoveError::Unreadable(_))));
    assert!(matches!(parse_move(&position, ""), Err(MoveError::Unreadable(_))));
    // "bxc3" is the b-pawn, "Bxc3" the bishop.
    let position = Position::from_fen("4k3/8/8/8/8/2n5/1P6/4KB2 w - - 0 1").unwrap();
    assert_eq!(parse_move(&position, "bxc3").unwrap().from, sq("b2"));
    let position = Position::from_fen("4k3/8/8/8/8/2n5/1P1B4/4K3 w - - 0 1").unwrap();
    assert_eq!(parse_move(&position, "Bxc3").unwrap().from, sq("d2"));
    assert_eq!(parse_move(&position, "0-0").is_err(), true);
}

#[test]
fn threefold_repetition() {
    let mut game = Game::new();
    play(&mut game, "Nf3 Nf6 Ng1 Ng8 Nf3 Nf6 Ng1");
    assert_eq!(game.outcome(), None);
    assert_eq!(game.repetitions(), 2);
    play(&mut game, "Ng8");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::ThreefoldRepetition)));
    // Taking the move back reopens the game.
    game.undo();
    assert_eq!(game.outcome(), None);
    assert_eq!(game.turn(), Color::Black);
}

#[test]
fn repetition_counts_rights_not_only_pieces() {
    // The king steps out and back: the pieces repeat, the castling rights do not.
    let mut game = Game::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
    play(&mut game, "Ke2 Ke7 Ke1 Ke8 Ke2 Ke7 Ke1 Ke8");
    // The start had all four rights; the later ones have none: this is the second time, not the third.
    assert_eq!(game.repetitions(), 2);
    assert_eq!(game.outcome(), None);
    play(&mut game, "Ke2 Ke7");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::ThreefoldRepetition)));
}

#[test]
fn fifty_move_rule() {
    let mut game = Game::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 98 80").unwrap();
    play(&mut game, "Ra2");
    assert_eq!(game.outcome(), None);
    play(&mut game, "Kd8");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::FiftyMoveRule)));
    // A pawn move starts the count again.
    let mut game = Game::from_fen("4k3/8/8/8/8/8/P7/R3K3 w - - 99 80").unwrap();
    play(&mut game, "a3");
    assert_eq!(game.position().halfmove_clock, 0);
    assert_eq!(game.outcome(), None);
}

#[test]
fn insufficient_material() {
    for (fen, dead) in [
        ("4k3/8/8/8/8/8/8/4K3 w - - 0 1", true),
        ("4k3/8/8/8/8/8/8/4KN2 w - - 0 1", true),
        ("4k3/8/8/8/8/8/8/4KB2 w - - 0 1", true),
        ("4kb2/8/8/8/8/8/8/4KB2 w - - 0 1", false), // bishops on squares of both colours
        ("4k1b1/8/8/8/8/8/8/4KB2 w - - 0 1", true), // both on light squares
        ("4k3/8/8/8/8/8/8/4KNN1 w - - 0 1", false),
        ("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", false),
        ("4k3/8/8/8/8/8/8/4KR2 w - - 0 1", false),
    ] {
        assert_eq!(Position::from_fen(fen).unwrap().insufficient_material(), dead, "{fen}");
    }
    let mut game = Game::from_fen("4k3/8/8/8/8/8/1p6/K7 w - - 0 1").unwrap();
    play(&mut game, "Kxb2");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::InsufficientMaterial)));
}

#[test]
fn resign_draw_and_undo() {
    let mut game = Game::new();
    play(&mut game, "e4 e5");
    assert!(game.resign(Color::White));
    assert_eq!(game.outcome(), Some(Outcome::Resignation { winner: Color::Black }));
    assert!(!game.agree_draw());
    assert!(game.play_text("Nf3").is_err());
    game.undo();
    assert_eq!(game.outcome(), None);
    assert_eq!(game.history().len(), 1);
    assert!(game.agree_draw());
    assert_eq!(game.outcome().unwrap().pgn(), "1/2-1/2");
}

#[test]
fn captured_and_balance() {
    let mut game = Game::new();
    play(&mut game, "e4 d5 exd5 Qxd5 Nc3 Qxg2 Bxg2");
    assert_eq!(game.captured(Color::Black), [PieceKind::Queen, PieceKind::Pawn]);
    assert_eq!(game.captured(Color::White), [PieceKind::Pawn, PieceKind::Pawn]);
    assert_eq!(game.material_balance(), 8);
}

#[test]
fn pgn_out_and_in() {
    let mut game = Game::new();
    play(
        &mut game,
        "e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6 O-O Be7 Re1 b5 Bb3 d6 c3 O-O h3 Nb8 d4 Nbd7",
    );
    let tags = pgn::Tags {
        white: "Sagi".to_owned(),
        black: "Claude \"the model\"".to_owned(),
        date: "2026.12.14".to_owned(),
        ..Default::default()
    };
    let text = pgn::write(&game, &tags);
    assert!(text.contains("[White \"Sagi\"]"));
    assert!(text.contains("[Result \"*\"]"));
    assert!(text.contains("1. e4 e5 2. Nf3 Nc6 3. Bb5 a6"));
    assert!(text.lines().all(|line| line.len() <= 80));
    let (back, back_tags) = pgn::read(&text).unwrap();
    assert_eq!(back.fen(), game.fen());
    assert_eq!(back_tags, tags);

    // A game from another program: comments, variations, marks, a result the board does not show.
    let text = r#"[Event "Test"]
[White "A"]
[Black "B"]
[Result "1-0"]

1. e4 {best by test} e5 2. Nf3 $1 (2. f4 exf4 (2... d5)) 2... Nc6 ; a line comment
3.Bb5 a6 4. Ba4 Nf6 5. 0-0 1-0
"#;
    let (game, tags) = pgn::read(text).unwrap();
    assert_eq!(tags.event, "Test");
    assert_eq!(game.history().len(), 9);
    assert_eq!(game.history().last().unwrap().san, "O-O");
    assert_eq!(game.outcome(), Some(Outcome::Resignation { winner: Color::White }));

    // From a set-up position, Black to move.
    let mut game = Game::from_fen("4k3/8/8/8/8/8/8/R3K3 b - - 0 30").unwrap();
    play(&mut game, "Kd7 Ra7+");
    let text = pgn::write(&game, &pgn::Tags::default());
    assert!(text.contains("[FEN \"4k3/8/8/8/8/8/8/R3K3 b - - 0 30\"]"));
    assert!(text.contains("30... Kd7 31. Ra7+ *"));
    assert_eq!(pgn::read(&text).unwrap().0.fen(), game.fen());

    assert!(matches!(pgn::read("1. e4 e5 2. Ke3"), Err(pgn::PgnError::Move { .. })));
}

#[test]
fn a_long_real_game_plays_through() {
    // Kasparov v Topalov, Wijk aan Zee 1999.
    let text = "1. e4 d6 2. d4 Nf6 3. Nc3 g6 4. Be3 Bg7 5. Qd2 c6 6. f3 b5 7. Nge2 Nbd7 8. Bh6 Bxh6 \
9. Qxh6 Bb7 10. a3 e5 11. O-O-O Qe7 12. Kb1 a6 13. Nc1 O-O-O 14. Nb3 exd4 15. Rxd4 c5 16. Rd1 Nb6 \
17. g3 Kb8 18. Na5 Ba8 19. Bh3 d5 20. Qf4+ Ka7 21. Rhe1 d4 22. Nd5 Nbxd5 23. exd5 Qd6 24. Rxd4 cxd4 \
25. Re7+ Kb6 26. Qxd4+ Kxa5 27. b4+ Ka4 28. Qc3 Qxd5 29. Ra7 Bb7 30. Rxb7 Qc4 31. Qxf6 Kxa3 \
32. Qxa6+ Kxb4 33. c3+ Kxc3 34. Qa1+ Kd2 35. Qb2+ Kd1 36. Bf1 Rd2 37. Rd7 Rxd7 38. Bxc4 bxc4 \
39. Qxh8 Rd3 40. Qa8 c3 41. Qa4+ Ke1 42. f4 f5 43. Kc1 Rd2 44. Qa7 1-0";
    let (game, _) = pgn::read(text).unwrap();
    assert_eq!(game.history().len(), 87);
    assert_eq!(game.fen(), "8/Q6p/6p1/5p2/5P2/2p3P1/3r3P/2K1k3 b - - 3 44");
    assert_eq!(game.outcome(), Some(Outcome::Resignation { winner: Color::White }));
}
