//! `cargo test -p agon-durak --test looks3d -- --ignored` writes docs/looks/durak-3d.png: the
//! table in 3D with turned cards (the trump across, the fanned hands), faces laid over their
//! slabs as the window does; and target/check/durak-3d-four.png, a table of four in look A.

use agon_durak::layout::{self, Felt, Place, Seat};
use durak_core::{Game, Table, Variant};
use game_3d::{Camera, Renderer, vec3};
use game_cards::set3d::{CARD_H, CARD_T, CARD_W, CardTable, Lying, REACH_X, REACH_Z, TALLEST, world};

#[test]
#[ignore = "writes pictures to look at"]
fn looks() {
    let (game, _) = Game::new(Variant::ThrowIn, 4);
    let mut cards: Vec<(Option<durak_core::Card>, Place)> = vec![(Some(game.trump), layout::TRUMP)];
    for k in 0..4 {
        let d = k as f32 * 0.03;
        cards.push((None, Place::at(layout::TALON.x - d, layout::TALON.y - d, 0.0)));
    }
    for (i, c) in game.hands[0].iter().enumerate() {
        cards.push((Some(*c), layout::hand(Seat::Bottom, i, 6)));
    }
    for i in 0..6 {
        cards.push((None, layout::hand(Seat::Top, i, 6)));
    }
    for k in 0..4 {
        cards.push((Some(game.hands[1][k]), layout::bout(k, 4, false)));
    }
    cards.push((Some(game.hands[1][5]), layout::bout(0, 4, true)));
    for k in 0..5 {
        cards.push((None, layout::discard(k)));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
    render(&cards, &dir.join("durak-3d.png"));
}

/// Look A at a table of four, turned and tilted as the window's 3D view.
#[test]
#[ignore = "writes pictures to look at"]
fn looks_around_the_table() {
    let (table, _) = Table::new(Variant::Transfer, 4, 4);
    let felt = Felt::AROUND;
    let mut cards: Vec<(Option<durak_core::Card>, Place)> = vec![(Some(table.trump), felt.trump())];
    let top = felt.talon();
    for k in 0..4 {
        let d = k as f32 * 0.03;
        cards.push((None, Place { x: top.x - d, y: top.y - d, ..top }));
    }
    for (seat, hand) in table.hands.iter().enumerate() {
        for (i, c) in hand.iter().enumerate() {
            cards.push(((seat == 0).then_some(*c), felt.hand(Seat::of(seat, 0, 4), i, hand.len())));
        }
    }
    cards.push((Some(table.hands[3][0]), felt.bout(0, 2, false)));
    for k in 0..3 {
        cards.push((None, felt.discard(k)));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
    render(&cards, &dir.join("durak-3d-four.png"));
}

fn render(cards: &[(Option<durak_core::Card>, Place)], path: &std::path::Path) {
    let Some((device, queue)) = game_3d::headless() else {
        eprintln!("no GPU here");
        return;
    };
    let mut renderer = Renderer::new(&device, &queue);
    let set = CardTable::new(&mut renderer);
    let lying: Vec<Lying> = cards.iter().enumerate().map(|(i, (_, p))| Lying { at: (p.x, p.y), height: i as f32 * 0.0005, turn: p.turn, width: 1.0, scale: p.size, alpha: 1.0 }).collect();
    let (w, h) = (1400u32, 1000u32);
    let mut camera = Camera { yaw: -0.5, pitch: 0.75, target: vec3(0.0, 0.0, 0.0), half_height: 5.0, aspect: w as f32 / h as f32 };
    camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.04);
    let scene = set.scene(&lying, &[], None, camera);
    renderer.render(w, h, &scene);
    let (w, h, bytes) = renderer.read().unwrap();
    let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
    page.fill(tiny_skia::Color::from_rgba8(0x12, 0x16, 0x1c, 255));
    let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
    page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    for (i, (face, p)) in cards.iter().enumerate() {
        let image = match face {
            Some(c) => game_cards::face(&c.to_string()).unwrap(),
            None => game_cards::back(),
        };
        let (cw, ch) = (CARD_W * p.size, CARD_H * p.size);
        let at = |dx: f32, dy: f32| {
            let (s, c) = p.turn.sin_cos();
            let (x, y) = (p.x + dx * c - dy * s, p.y + dx * s + dy * c);
            let (px, py) = camera.project(world(x, y, i as f32 * 0.0005 + CARD_T + 0.002));
            (px * w as f32, py * h as f32)
        };
        let (tl, tr, bl) = (at(-cw / 2.0, -ch / 2.0), at(cw / 2.0, -ch / 2.0), at(-cw / 2.0, ch / 2.0));
        let (iw, ih) = (image.width() as f32, image.height() as f32);
        let t = tiny_skia::Transform::from_row((tr.0 - tl.0) / iw, (tr.1 - tl.1) / iw, (bl.0 - tl.0) / ih, (bl.1 - tl.1) / ih, tl.0, tl.1);
        page.draw_pixmap(0, 0, image.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t, None);
    }
    page.save_png(path).unwrap();
}
