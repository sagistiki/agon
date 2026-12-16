//! The poker table in three dimensions: the shared card table (felt, rail, card slabs, chips,
//! the dealer button) from game-cards.

pub use game_cards::set3d::*;

/// The card table under its poker name.
pub type PokerSet = CardTable;

#[cfg(test)]
mod tests {
    use super::*;
    use game_3d::{Camera, Renderer, vec3};
    use crate::layout;
    use game_3d::camera::TOP;

    /// `cargo test -p agon-poker set3d -- --ignored` writes docs/looks/poker-3d-*.png: the
    /// table in 3D with the cards' faces laid over their slabs, as the window does.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = PokerSet::new(&mut renderer);
        // A table of four seen from seat 0: its two cards, three opponents' small backs, the flop.
        let mut faces: Vec<(Option<&str>, (f32, f32), f32, f32)> = Vec::new();
        for (i, face) in ["Qd", "Td"].iter().enumerate() {
            let (at, lean, scale) = layout::hole(0, 0, 4, i, false);
            faces.push((Some(face), at, lean, scale));
        }
        for seat in 1..4 {
            for i in 0..2 {
                let (at, lean, scale) = layout::hole(seat, 0, 4, i, false);
                faces.push((None, at, lean, scale));
            }
        }
        for (i, face) in ["Jd", "Jh", "8s"].iter().enumerate() {
            faces.push((Some(face), layout::board(i), 0.0, layout::BOARD));
        }
        let cards: Vec<Lying> = faces.iter().map(|(_, at, lean, scale)| Lying { at: *at, height: 0.0, turn: *lean, width: 1.0, scale: *scale, alpha: 1.0 }).collect();
        let chips = vec![(80, layout::bet(0, 0, 4)), (40, layout::bet(1, 0, 4)), (40, layout::bet(3, 0, 4))];
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        for (pitch, yaw, name) in [(TOP, 0.0, "top"), (0.9, 0.0, "angled"), (0.7, -0.6, "side")] {
            let (w, h) = (1400u32, 1000u32);
            let mut camera = Camera { yaw, pitch, target: vec3(0.0, 0.0, 0.0), half_height: 5.0, aspect: w as f32 / h as f32 };
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.04);
            let scene = set.scene(&cards, &chips, Some(layout::button(0, 0, 4)), camera);
            renderer.render(w, h, &scene);
            let (w, h, bytes) = renderer.read().unwrap();
            let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
            page.fill(tiny_skia::Color::from_rgba8(0x12, 0x16, 0x1c, 255));
            let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            // The faces: each card's picture mapped onto its slab's top, as the window does.
            let at = |x: f32, y: f32| {
                let (px, py) = camera.project(world(x, y, CARD_T + 0.002));
                (px * w as f32, py * h as f32)
            };
            for (face, (x, y), lean, scale) in &faces {
                let image = match face {
                    Some(name) => game_cards::face(name).unwrap(),
                    None => game_cards::back(),
                };
                let (sin, cos) = lean.sin_cos();
                let (hw, hh) = (CARD_W * scale / 2.0, CARD_H * scale / 2.0);
                let corner = |dx: f32, dy: f32| at(x + dx * cos - dy * sin, y + dx * sin + dy * cos);
                let (tl, tr, bl) = (corner(-hw, -hh), corner(hw, -hh), corner(-hw, hh));
                let (iw, ih) = (image.width() as f32, image.height() as f32);
                let t = tiny_skia::Transform::from_row((tr.0 - tl.0) / iw, (tr.1 - tl.1) / iw, (bl.0 - tl.0) / ih, (bl.1 - tl.1) / ih, tl.0, tl.1);
                let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
                page.draw_pixmap(0, 0, image.as_ref(), &paint, t, None);
            }
            page.save_png(dir.join(format!("poker-3d-{name}.png"))).unwrap();
        }
    }
}
