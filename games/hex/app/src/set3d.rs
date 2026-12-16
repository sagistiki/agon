//! The ceramic tiles in three dimensions: short hexagonal prisms with a bevelled top, standing
//! in their rhombus, the ring round them; a glazed tile is glossier. One unit is one tile's
//! width; the board's middle lies at the world's origin.

use game_3d::mesh::{prism, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};
use hex_core::Cell;

use crate::layout::round_cell;
use crate::picture::TileKind;

/// From a tile's centre to a corner, in tile widths.
const S: f32 = 0.577_350_3;
const BODY: f32 = 0.16;
const CAP: f32 = 0.035;
pub const TALLEST: f32 = BODY + CAP + 0.05;

/// The board's middle, in tile widths, for a board of `n`.
fn middle(n: u8) -> (f32, f32) {
    let m = (f32::from(n) - 1.0) / 2.0;
    (m * 1.5, m * 1.5 * S)
}

/// The centre of a tile (row, column) on the ground, the ring's included.
pub fn world(n: u8, row: i16, col: i16, h: f32) -> Vec3 {
    let (mx, mz) = middle(n);
    vec3(f32::from(col) + f32::from(row) / 2.0 - mx, h, f32::from(row) * 1.5 * S - mz)
}

/// The tile under a world point.
pub fn cell_under(n: u8, p: Vec3) -> Option<Cell> {
    let (mx, mz) = middle(n);
    let row = (p.z + mz) / (1.5 * S);
    let col = p.x + mx - row / 2.0;
    round_cell(col, row, n)
}

/// How far the set reaches from its middle, for fitting the camera.
pub fn reach(n: u8) -> (f32, f32) {
    let n = f32::from(n);
    ((1.5 * n + 2.5) / 2.0, (1.5 * (n + 1.0) + 2.0) * S / 2.0)
}

fn hexagon(k: f32) -> Vec<(f32, f32)> {
    (0..6).map(|i| {
        let a = (60.0 * i as f32 - 90.0).to_radians();
        (S * k * a.cos(), S * k * a.sin())
    })
    .collect()
}

/// A tile to show: where, what it shows, how far it is pressed down.
#[derive(Clone, Copy, Debug)]
pub struct PlacedTile {
    pub row: i16,
    pub col: i16,
    pub kind: TileKind,
    /// How far its glaze has come, 0 (plain) to 1.
    pub glaze: f32,
    pub press: f32,
}

pub struct HexSet {
    body: MeshId,
    cap: MeshId,
    table: MeshId,
}

fn colour(kind: TileKind) -> ([f32; 3], f32) {
    match kind {
        TileKind::Plain => ([0.95, 0.93, 0.88], 0.35),
        TileKind::Red => ([0.86, 0.27, 0.21], 1.0),
        TileKind::Blue => ([0.21, 0.42, 0.85], 1.0),
        TileKind::EdgeRed => ([0.91, 0.64, 0.61], 0.3),
        TileKind::EdgeBlue => ([0.66, 0.76, 0.94], 0.3),
    }
}

impl HexSet {
    pub fn new(renderer: &mut Renderer) -> HexSet {
        HexSet {
            body: renderer.mesh(&prism(&hexagon(0.9), BODY)),
            cap: renderer.mesh(&prism(&hexagon(0.8), CAP)),
            table: renderer.mesh(&tile()),
        }
    }

    pub fn scene(&self, n: u8, tiles: &[PlacedTile], camera: Camera) -> Scene {
        let mut things = Vec::new();
        for t in tiles {
            // A glaze still coming blends from the plain tile's colour and sheen.
            let (full, full_shine) = colour(t.kind);
            let (plain, plain_shine) = colour(TileKind::Plain);
            let g = t.glaze.clamp(0.0, 1.0);
            let c = [0, 1, 2].map(|i| plain[i] + (full[i] - plain[i]) * g);
            let shine = plain_shine + (full_shine - plain_shine) * g;
            let rough = if shine > 0.5 { 0.15 } else { 0.5 };
            let at = world(n, t.row, t.col, -t.press);
            things.push(Thing { mesh: self.body, transform: Mat4::translation(at), colour: c, rough, look: Look::Solid { shine } });
            things.push(Thing { mesh: self.cap, transform: Mat4::translation(at + vec3(0.0, BODY, 0.0)), colour: c, rough, look: Look::Solid { shine } });
        }
        things.push(Thing { mesh: self.table, transform: Mat4::placed(vec3(0.0, 0.0, 0.0), 0.0, vec3(60.0, 1.0, 60.0)), colour: [0.0; 3], rough: 1.0, look: Look::ShadowOnly });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.4, 0.8, 0.35));
        Scene { things, camera, to_light, reach: reach(n).0 + 1.5 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::ring;

    #[test]
    fn world_and_back() {
        for (r, c) in [(0u8, 0u8), (5, 5), (10, 3), (3, 10)] {
            let p = world(11, i16::from(r), i16::from(c), 0.0);
            assert_eq!(cell_under(11, p), Some(Cell { col: c, row: r }));
        }
    }

    /// A mid-game rendered from an angle into target/check/hex-3d.png (skipped without a GPU).
    #[test]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = HexSet::new(&mut renderer);
        let n = 11u8;
        let mut tiles: Vec<PlacedTile> = ring(n).into_iter().map(|(row, col, kind)| PlacedTile { row, col, kind, glaze: 1.0, press: 0.0 }).collect();
        for r in 0..n {
            for c in 0..n {
                let kind = match (r, c) {
                    (1..=6, 5) => TileKind::Red,
                    (5, 2..=4) | (4, 6..=7) => TileKind::Blue,
                    _ => TileKind::Plain,
                };
                tiles.push(PlacedTile { row: i16::from(r), col: i16::from(c), kind, glaze: 1.0, press: 0.0 });
            }
        }
        let (w, h) = (1200u32, 800u32);
        let mut camera = Camera { yaw: -0.3, pitch: 0.85, target: vec3(0.0, 0.0, 0.0), half_height: 3.0, aspect: w as f32 / h as f32 };
        let (rx, rz) = reach(n);
        camera.fit_box(rx, TALLEST, rz, 1.05);
        let scene = set.scene(n, &tiles, camera);
        renderer.render(w, h, &scene);
        let (w, h, bytes) = renderer.read().unwrap();
        let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
        page.fill(tiny_skia::Color::from_rgba8(0xec, 0xee, 0xf0, 255));
        let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
        std::fs::create_dir_all(&dir).unwrap();
        page.save_png(dir.join("hex-3d.png")).unwrap();
        assert!(picture.pixels().iter().any(|p| p.alpha() > 0));
    }
}
