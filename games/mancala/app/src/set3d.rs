//! The mancala board in three dimensions: one carved surface of teak, its twelve pits and two
//! stores hollowed out of it and its edge rounded, standing on its body; glass stones resting
//! in the hollows.

use game_3d::mesh::{Mesh, Vertex, sphere, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};
use mancala_core::{PITS, Side, Spot};

use crate::layout::{self, HEIGHT, PIT_RX, PIT_RY, STONE, STORE_HX, STORE_HY, WIDTH};

pub const REACH_X: f32 = WIDTH / 2.0;
pub const REACH_Z: f32 = HEIGHT / 2.0;
pub const TALLEST: f32 = 0.5;
const BODY: f32 = 0.45;
const BEVEL: f32 = 0.09;
const PIT_DEPTH: f32 = 0.3;
const STORE_DEPTH: f32 = 0.34;
/// The board's outline in board units: its corners and the radius of its round corners.
const LEFT: f32 = 0.4;
const RIGHT: f32 = 14.6;
const TOP: f32 = 0.4;
const BOTTOM: f32 = 5.2;
const RADIUS: f32 = 0.7;

/// A point of the board (x from the left, y from the top, in board units) at a height.
pub fn world(x: f32, y: f32, h: f32) -> Vec3 {
    vec3(x - WIDTH / 2.0, h, y - HEIGHT / 2.0)
}

pub fn field(p: Vec3) -> (f32, f32) {
    (p.x + WIDTH / 2.0, p.z + HEIGHT / 2.0)
}

/// How far outside a rectangle with round corners a point is (negative inside).
fn rounded(x: f32, y: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let (qx, qy) = ((x - cx).abs() - (hx - r), (y - cy).abs() - (hy - r));
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

fn edge(x: f32, y: f32) -> f32 {
    rounded(x, y, (LEFT + RIGHT) / 2.0, (TOP + BOTTOM) / 2.0, (RIGHT - LEFT) / 2.0, (BOTTOM - TOP) / 2.0, RADIUS)
}

/// The height of the carved surface at a point: the hollows, and the edge rounded over.
pub fn height(x: f32, y: f32, viewer: Side) -> f32 {
    let d = edge(x, y);
    let mut h = if d > -BEVEL { (BEVEL * BEVEL - (d + BEVEL).powi(2)).max(0.0).sqrt() - BEVEL } else { 0.0 };
    for side in [Side::First, Side::Second] {
        for i in 0..PITS as u8 {
            let (cx, cy) = layout::centre(Spot::Pit(side, i), viewer);
            let t2 = ((x - cx) / PIT_RX).powi(2) + ((y - cy) / PIT_RY).powi(2);
            if t2 < 1.0 {
                h = h.min(-PIT_DEPTH * (1.0 - t2).powf(0.6));
            }
        }
        let (cx, cy) = layout::centre(Spot::Store(side), viewer);
        let s = rounded(x, y, cx, cy, STORE_HX, STORE_HY, STORE_HX);
        if s < 0.0 {
            let t = 1.0 + s / STORE_HX;
            h = h.min(-STORE_DEPTH * (1.0 - t * t).max(0.0).powf(0.6));
        }
    }
    h
}

/// The point of the outline nearest a point outside it.
fn onto_edge(x: f32, y: f32) -> (f32, f32) {
    let (cx, cy) = ((LEFT + RIGHT) / 2.0, (TOP + BOTTOM) / 2.0);
    let (ix, iy) = ((RIGHT - LEFT) / 2.0 - RADIUS, (BOTTOM - TOP) / 2.0 - RADIUS);
    let (px, py) = (x - cx, y - cy);
    let (qx, qy) = (px.clamp(-ix, ix), py.clamp(-iy, iy));
    let (dx, dy) = (px - qx, py - qy);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    (cx + qx + dx / len * RADIUS, cy + qy + dy / len * RADIUS)
}

/// The inside of the hollows, a shade darker than the top, laid just over the carving: built
/// in rings round each pit and store, so its rim is a smooth curve.
fn hollows(viewer: Side) -> Mesh {
    const AROUND: usize = 72;
    const RINGS: usize = 14;
    let mut mesh = Mesh::default();
    let mut band = |rings: Vec<Vec<(f32, f32)>>| {
        let base = mesh.vertices.len() as u32;
        for ring in &rings {
            for &(x, y) in ring {
                let p = world(x, y, height(x, y, viewer) + 0.012);
                mesh.vertices.push(Vertex { position: p.array(), normal: [0.0, 1.0, 0.0] });
            }
        }
        let n = AROUND as u32;
        for r in 0..rings.len() as u32 - 1 {
            for k in 0..n {
                let (a, b) = (base + r * n + k, base + r * n + (k + 1) % n);
                let (c, d) = (a + n, b + n);
                mesh.indices.extend([a, b, d, a, d, c]);
            }
        }
    };
    for side in [Side::First, Side::Second] {
        for i in 0..PITS as u8 {
            let (cx, cy) = layout::centre(Spot::Pit(side, i), viewer);
            let rings = (0..=RINGS)
                .map(|r| {
                    let t = 0.98 * (1.0 - r as f32 / RINGS as f32);
                    (0..AROUND)
                        .map(|k| {
                            let a = k as f32 / AROUND as f32 * std::f32::consts::TAU;
                            (cx + t * PIT_RX * a.cos(), cy + t * PIT_RY * a.sin())
                        })
                        .collect()
                })
                .collect();
            band(rings);
        }
        let (cx, cy) = layout::centre(Spot::Store(side), viewer);
        let rings = (0..=RINGS)
            .map(|r| {
                // A capsule drawn in from its rim, all the way to its middle line.
                let inset = 0.03 + (STORE_HX - 0.03) * r as f32 / RINGS as f32;
                let (rad, reach) = ((STORE_HX - inset).max(0.0), STORE_HY - STORE_HX);
                (0..AROUND)
                    .map(|k| {
                        let a = k as f32 / AROUND as f32 * std::f32::consts::TAU;
                        // Round ends above and below, straight sides between.
                        let (x, y) = (a.cos(), a.sin());
                        (cx + rad * x, cy + rad * y + reach * y.signum() * (y.abs() > 1e-6) as i32 as f32)
                    })
                    .collect()
            })
            .collect();
        band(rings);
    }
    mesh.smoothed()
}

/// The carved top as one mesh: a fine grid over the board, its outside points pulled onto the
/// rounded edge, every point at the height of the carving there.
fn top(viewer: Side) -> Mesh {
    let step = 0.05;
    let (nx, ny) = (((RIGHT - LEFT) / step).round() as usize, ((BOTTOM - TOP) / step).round() as usize);
    let mut mesh = Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (mut x, mut y) = (LEFT + i as f32 * step, TOP + j as f32 * step);
            if edge(x, y) > 0.0 {
                (x, y) = onto_edge(x, y);
            }
            let p = world(x, y, height(x, y, viewer));
            mesh.vertices.push(Vertex { position: p.array(), normal: [0.0, 1.0, 0.0] });
        }
    }
    let at = |i: usize, j: usize| (j * (nx + 1) + i) as u32;
    for j in 0..ny {
        for i in 0..nx {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            mesh.indices.extend([a, c, b, a, d, c]);
        }
    }
    mesh.smoothed()
}

/// The board's side: a wall hanging from the rounded edge of the top down to the table,
/// with its own normals facing out.
fn side() -> Mesh {
    let step = 0.05;
    let (nx, ny) = (((RIGHT - LEFT) / step).round() as usize, ((BOTTOM - TOP) / step).round() as usize);
    // The grid's outer points, in order round the board, pulled onto the edge as the top does.
    let mut ring = Vec::new();
    for i in 0..nx {
        ring.push((i, 0));
    }
    for j in 0..ny {
        ring.push((nx, j));
    }
    for i in (1..=nx).rev() {
        ring.push((i, ny));
    }
    for j in (1..=ny).rev() {
        ring.push((0, j));
    }
    let point = |(i, j): (usize, usize)| {
        let (mut x, mut y) = (LEFT + i as f32 * step, TOP + j as f32 * step);
        if edge(x, y) > 0.0 {
            (x, y) = onto_edge(x, y);
        }
        (x, y)
    };
    let mut mesh = Mesh::default();
    let (cx, cy) = ((LEFT + RIGHT) / 2.0, (TOP + BOTTOM) / 2.0);
    for k in 0..ring.len() {
        let (a, b) = (point(ring[k]), point(ring[(k + 1) % ring.len()]));
        if (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-5 {
            continue;
        }
        let mid = ((a.0 + b.0) / 2.0 - cx, (a.1 + b.1) / 2.0 - cy);
        let (tx, ty) = (b.0 - a.0, b.1 - a.1);
        let mut n = (ty, -tx);
        if n.0 * mid.0 + n.1 * mid.1 < 0.0 {
            n = (-n.0, -n.1);
        }
        let len = (n.0 * n.0 + n.1 * n.1).sqrt().max(1e-6);
        let normal = [n.0 / len, 0.0, n.1 / len];
        let base = mesh.vertices.len() as u32;
        for (x, y, h) in [(a.0, a.1, -BEVEL + 0.002), (b.0, b.1, -BEVEL + 0.002), (b.0, b.1, -BODY), (a.0, a.1, -BODY)] {
            mesh.vertices.push(Vertex { position: world(x, y, h).array(), normal });
        }
        mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    mesh
}

pub struct MancalaSet {
    top: [MeshId; 2],
    hollows: [MeshId; 2],
    side: MeshId,
    stone: MeshId,
    table: MeshId,
}

/// A stone to show: where (board units), how high it is lifted, its colour.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub at: (f32, f32),
    pub lift: f32,
    pub colour: usize,
}

impl MancalaSet {
    pub fn new(renderer: &mut Renderer) -> MancalaSet {
        MancalaSet {
            // The carving depends on which row is the viewer's only through the stores' sides,
            // which are alike; one per viewer keeps the pits under their stones either way.
            top: [renderer.mesh(&top(Side::First)), renderer.mesh(&top(Side::Second))],
            hollows: [renderer.mesh(&hollows(Side::First)), renderer.mesh(&hollows(Side::Second))],
            side: renderer.mesh(&side()),
            stone: renderer.mesh(&sphere(STONE, 20)),
            table: renderer.mesh(&tile()),
        }
    }

    pub fn scene(&self, stones: &[Placed], viewer: Side, camera: Camera) -> Scene {
        let teak = [0.62, 0.38, 0.2];
        let mut things = vec![
            Thing { mesh: self.top[viewer as usize], transform: Mat4::translation(vec3(0.0, 0.0, 0.0)), colour: teak, rough: 0.4, look: Look::Wood { shine: 0.7 } },
            Thing { mesh: self.side, transform: Mat4::translation(vec3(0.0, 0.0, 0.0)), colour: teak, rough: 0.4, look: Look::Wood { shine: 0.7 } },
            Thing { mesh: self.hollows[viewer as usize], transform: Mat4::translation(vec3(0.0, 0.0, 0.0)), colour: [0.5, 0.29, 0.14], rough: 0.45, look: Look::Wood { shine: 0.6 } },
        ];
        for s in stones {
            let h = height(s.at.0, s.at.1, viewer).min(0.0) + STONE * 1.02 + s.lift;
            let c = crate::art::PALETTE[s.colour % crate::art::COLOURS];
            things.push(Thing {
                mesh: self.stone,
                transform: Mat4::translation(world(s.at.0, s.at.1, h)),
                colour: [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0],
                rough: 0.15,
                look: Look::Solid { shine: 1.0 },
            });
        }
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -BODY, 0.0), 0.0, vec3(40.0, 1.0, 40.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.4, 0.8, 0.35));
        Scene { things, camera, to_light, reach: REACH_X + 1.5 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::spots;
    use game_3d::camera::TOP as STRAIGHT_DOWN;

    /// `cargo test -p agon-mancala set3d -- --ignored` writes docs/looks/mancala-3d-*.png.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = MancalaSet::new(&mut renderer);
        let mut board = mancala_core::Board::new(4);
        board.pits = [[5, 0, 6, 5, 1, 7], [4, 4, 0, 5, 6, 2]];
        board.stores = [3, 1];
        let mut stones = Vec::new();
        for (k, spot) in spots().into_iter().enumerate() {
            let n = board.at(spot) as usize;
            for i in 0..n {
                stones.push(Placed { at: layout::slot(spot, Side::First, i, n, k * 97 + i), lift: 0.0, colour: (k * 7 + i * 5) % 6 });
            }
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        for (pitch, yaw, name) in [(STRAIGHT_DOWN, 0.0, "top"), (0.8, 0.0, "angled"), (0.6, -0.55, "side")] {
            let (w, h) = (1400u32, 700u32);
            let mut camera = Camera { yaw, pitch, target: vec3(0.0, 0.0, 0.0), half_height: 3.0, aspect: w as f32 / h as f32 };
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.05);
            let scene = set.scene(&stones, Side::First, camera);
            renderer.render(w, h, &scene);
            let (w, h, bytes) = renderer.read().unwrap();
            let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
            page.fill(tiny_skia::Color::from_rgba8(0x12, 0x16, 0x1c, 255));
            let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            page.save_png(dir.join(format!("mancala-3d-{name}.png"))).unwrap();
        }
    }
}

