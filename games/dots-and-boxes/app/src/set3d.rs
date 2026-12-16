//! The pegboard in three dimensions: a walnut slab, brass pegs with domed heads, painted
//! sticks lying between them, wooden tiles in the claimed boxes. One unit is one step between
//! dots; dot a1 lies at (0, 0) of the board, the board's middle at the world's origin.

use dots_core::{BoxAt, Line};
use game_3d::mesh::{Mesh, lathe, prism, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};

use crate::layout::MARGIN;

/// The slab's thickness, and the tallest thing on it.
const SLAB: f32 = 0.22;
pub const TALLEST: f32 = 0.2;
const STICK_H: f32 = 0.07;
const TILE_H: f32 = 0.035;

/// A point of the board (in steps from dot a1) at a height, for a board of `n` boxes.
pub fn world(n: u8, x: f32, y: f32, h: f32) -> Vec3 {
    let half = f32::from(n) / 2.0;
    vec3(x - half, h, y - half)
}

/// The board point under a world point.
pub fn field(n: u8, p: Vec3) -> (f32, f32) {
    let half = f32::from(n) / 2.0;
    (p.x + half, p.z + half)
}

/// How far the set reaches from its middle, for fitting the camera.
pub fn reach(n: u8) -> f32 {
    f32::from(n) / 2.0 + MARGIN + 0.1
}

/// A rectangle with round corners as an outline, centred on the origin.
fn rounded(w: f32, d: f32, r: f32) -> Vec<(f32, f32)> {
    let mut points = Vec::new();
    let (hx, hz) = (w / 2.0 - r, d / 2.0 - r);
    for (cx, cz, from) in [(hx, -hz, -90.0f32), (hx, hz, 0.0), (-hx, hz, 90.0), (-hx, -hz, 180.0)] {
        for k in 0..=6 {
            let a = (from + 15.0 * k as f32).to_radians();
            points.push((cx + r * a.cos(), cz + r * a.sin()));
        }
    }
    points
}

/// A stick placed on the board: its line, its colour, how high above its place it still is.
#[derive(Clone, Copy, Debug)]
pub struct PlacedStick {
    pub line: Line,
    pub blue: bool,
    pub lift: f32,
}

/// A tile placed in a box: its colour, how high above it it still is.
#[derive(Clone, Copy, Debug)]
pub struct PlacedTile {
    pub at: BoxAt,
    pub blue: bool,
    pub drop: f32,
}

pub struct DotsSet {
    /// One slab for each size, 3 to 7.
    slabs: Vec<MeshId>,
    peg: MeshId,
    across: MeshId,
    down: MeshId,
    tile: MeshId,
    table: MeshId,
}

const BLUE: [f32; 3] = [0.239, 0.482, 0.878];
const RED: [f32; 3] = [0.878, 0.314, 0.239];
const WALNUT: [f32; 3] = [0.40, 0.25, 0.155];
const BRASS: [f32; 3] = [0.80, 0.62, 0.30];

impl DotsSet {
    pub fn new(renderer: &mut Renderer) -> DotsSet {
        let slab = |n: u8| {
            let side = f32::from(n) + 2.0 * MARGIN;
            renderer.mesh(&prism(&rounded(side, side, 0.18), SLAB))
        };
        let slabs = (3..=7).map(slab).collect();
        let peg = renderer.mesh(&lathe(&[(0.0, 0.0), (0.085, 0.0), (0.085, 0.08), (0.08, 0.11), (0.06, 0.135), (0.03, 0.15), (0.0, 0.155)], 24));
        let across = renderer.mesh(&prism(&rounded(0.84, 0.12, 0.055), STICK_H));
        let down = renderer.mesh(&prism(&rounded(0.12, 0.84, 0.055), STICK_H));
        let tile_mesh: Mesh = prism(&rounded(0.76, 0.76, 0.08), TILE_H);
        DotsSet { slabs, peg, across, down, tile: renderer.mesh(&tile_mesh), table: renderer.mesh(&tile()) }
    }

    pub fn scene(&self, n: u8, sticks: &[PlacedStick], tiles: &[PlacedTile], camera: Camera) -> Scene {
        let n = n.clamp(3, 7);
        let mut things = vec![Thing {
            mesh: self.slabs[usize::from(n - 3)],
            transform: Mat4::translation(vec3(0.0, -SLAB, 0.0)),
            colour: WALNUT,
            rough: 0.45,
            look: Look::Wood { shine: 0.7 },
        }];
        for row in 0..=n {
            for col in 0..=n {
                things.push(Thing {
                    mesh: self.peg,
                    transform: Mat4::translation(world(n, f32::from(col), f32::from(row), 0.0)),
                    colour: BRASS,
                    rough: 0.25,
                    look: Look::Solid { shine: 1.0 },
                });
            }
        }
        for t in tiles {
            things.push(Thing {
                mesh: self.tile,
                transform: Mat4::translation(world(n, f32::from(t.at.col) + 0.5, f32::from(t.at.row) + 0.5, t.drop)),
                colour: if t.blue { BLUE } else { RED },
                rough: 0.3,
                look: Look::Solid { shine: 0.8 },
            });
        }
        for s in sticks {
            let (x, y) = if s.line.down {
                (f32::from(s.line.from.col), f32::from(s.line.from.row) + 0.5)
            } else {
                (f32::from(s.line.from.col) + 0.5, f32::from(s.line.from.row))
            };
            things.push(Thing {
                mesh: if s.line.down { self.down } else { self.across },
                transform: Mat4::translation(world(n, x, y, s.lift)),
                colour: if s.blue { BLUE } else { RED },
                rough: 0.35,
                look: Look::Solid { shine: 0.6 },
            });
        }
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -SLAB, 0.0), 0.0, vec3(40.0, 1.0, 40.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.4, 0.8, 0.35));
        Scene { things, camera, to_light, reach: reach(n) + 1.5 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dots_core::Dot;

    /// A mid-game rendered from an angle into target/check/dots-3d.png (skipped without a GPU).
    #[test]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = DotsSet::new(&mut renderer);
        let line = |c, r, down| Line { from: Dot { col: c, row: r }, down };
        let sticks: Vec<PlacedStick> = [(0, 0, false, true), (0, 0, true, false), (1, 0, true, true), (0, 1, false, false), (2, 2, false, true), (3, 1, true, false), (4, 4, true, true)]
            .into_iter()
            .map(|(c, r, d, blue)| PlacedStick { line: line(c, r, d), blue, lift: 0.0 })
            .collect();
        let tiles = [PlacedTile { at: BoxAt { col: 0, row: 0 }, blue: true, drop: 0.0 }];
        let (w, h) = (1200u32, 800u32);
        let mut camera = Camera { yaw: -0.4, pitch: 0.85, target: vec3(0.0, 0.0, 0.0), half_height: 3.0, aspect: w as f32 / h as f32 };
        camera.fit_box(reach(5), TALLEST, reach(5), 1.05);
        let scene = set.scene(5, &sticks, &tiles, camera);
        renderer.render(w, h, &scene);
        let (w, h, bytes) = renderer.read().unwrap();
        let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
        page.fill(tiny_skia::Color::from_rgba8(0xe8, 0xeb, 0xee, 255));
        let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check");
        std::fs::create_dir_all(&dir).unwrap();
        page.save_png(dir.join("dots-3d.png")).unwrap();
        assert!(picture.pixels().iter().any(|p| p.alpha() > 0), "something was drawn");
    }
}
