//! The classic frame in three dimensions, standing on its two feet: a front and a back panel
//! of glossy blue with a hole through both for every cell, the rails that hold them, and the
//! ridged red and yellow discs that drop between them.

use std::f32::consts::{FRAC_PI_2, TAU};

use four_in_a_row_core::{COLS, Cell, ROWS, Side};
use game_3d::mesh::{Mesh, Vertex, cuboid, lathe, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};

use crate::picture::{BLUE, BOTTOM, DISC, FEET, HEIGHT, HOLE, RED, SIDE, TOP, WIDTH, YELLOW};

/// How far in front of and behind the discs the two panels stand, and how thick they are.
const GAP: f32 = 0.17;
const PANEL: f32 = 0.07;
/// A disc's thickness.
const THICK: f32 = 0.22;

pub const REACH_X: f32 = WIDTH / 2.0 + 0.3;
pub const REACH_Z: f32 = 1.4;
pub const TALLEST: f32 = HEIGHT;

fn colour(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

/// A point of the frame's face (x from its left, y down from its top, in cells) in the world,
/// `z` toward the viewer.
pub fn world(x: f32, y: f32, z: f32) -> Vec3 {
    vec3(x - WIDTH / 2.0, HEIGHT - y, z)
}

/// Where a disc in a cell stands, its middle between the panels.
pub fn cell_point(cell: Cell) -> Vec3 {
    let (x, y) = crate::picture::cell_centre(cell);
    world(x, y, 0.0)
}

/// The column a point of the screen is over: the one whose middle projects nearest.
pub fn column_under(camera: &Camera, u: f32) -> Option<u8> {
    let mut best: Option<(u8, f32)> = None;
    for col in 0..COLS {
        let (cu, _) = camera.project(cell_point(Cell { col, row: 3 }));
        let d = (cu - u).abs();
        if best.is_none_or(|b| d < b.1) {
            best = Some((col, d));
        }
    }
    let half_col = {
        let a = camera.project(cell_point(Cell { col: 0, row: 3 })).0;
        let b = camera.project(cell_point(Cell { col: 1, row: 3 })).0;
        (b - a).abs() * 0.6
    };
    best.filter(|b| b.1 <= half_col).map(|b| b.0)
}

fn push(mesh: &mut Mesh, p: Vec3, n: Vec3) -> u32 {
    mesh.vertices.push(Vertex {
        position: p.array(),
        normal: n.normalized().array(),
    });
    mesh.vertices.len() as u32 - 1
}

fn quad(mesh: &mut Mesh, corners: [Vec3; 4], n: Vec3) {
    let base = mesh.vertices.len() as u32;
    for c in corners {
        push(mesh, c, n);
    }
    mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// A panel the size of the frame's face with a round hole through it for every cell: its
/// front at `z = thick / 2`, its back at `-thick / 2`, and the wall of every hole.
fn panel(thick: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let (zf, zb) = (thick / 2.0, -thick / 2.0);
    let body_h = HEIGHT - FEET;
    let segments = 32;
    // The plain strips round the cells.
    let strips = [
        (0.0, 0.0, WIDTH, TOP),
        (0.0, TOP + ROWS as f32, WIDTH, BOTTOM),
        (0.0, TOP, SIDE, ROWS as f32),
        (WIDTH - SIDE, TOP, SIDE, ROWS as f32),
    ];
    for (x, y, w, h) in strips {
        for (z, n) in [(zf, vec3(0.0, 0.0, 1.0)), (zb, vec3(0.0, 0.0, -1.0))] {
            quad(&mut mesh, [world(x, y + h, z), world(x + w, y + h, z), world(x + w, y, z), world(x, y, z)], n);
        }
    }
    // Every cell: the face between its square and its hole, then the hole's wall.
    for col in 0..COLS {
        for row in 0..ROWS {
            let (cx, cy) = crate::picture::cell_centre(Cell { col, row });
            for i in 0..segments {
                let a0 = TAU * i as f32 / segments as f32;
                let a1 = TAU * (i + 1) as f32 / segments as f32;
                let edge = |a: f32| {
                    let (s, c) = a.sin_cos();
                    0.5 / c.abs().max(s.abs())
                };
                let ring = |a: f32, r: f32| (cx + a.cos() * r, cy + a.sin() * r);
                let (s0, s1) = (ring(a0, edge(a0)), ring(a1, edge(a1)));
                let (h0, h1) = (ring(a0, HOLE), ring(a1, HOLE));
                for (z, n) in [(zf, vec3(0.0, 0.0, 1.0)), (zb, vec3(0.0, 0.0, -1.0))] {
                    quad(
                        &mut mesh,
                        [world(s0.0, s0.1, z), world(s1.0, s1.1, z), world(h1.0, h1.1, z), world(h0.0, h0.1, z)],
                        n,
                    );
                }
                let inward = |a: f32| vec3(-a.cos(), a.sin(), 0.0);
                let base = mesh.vertices.len() as u32;
                push(&mut mesh, world(h0.0, h0.1, zf), inward(a0));
                push(&mut mesh, world(h1.0, h1.1, zf), inward(a1));
                push(&mut mesh, world(h1.0, h1.1, zb), inward(a1));
                push(&mut mesh, world(h0.0, h0.1, zb), inward(a0));
                mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
    }
    let _ = body_h;
    mesh
}

/// What moves or is lit on the frame now.
#[derive(Clone, Debug, Default)]
pub struct Moving {
    /// A disc in the air or in the slot: its side, its column, and how far down it is, in
    /// cells from the frame's top (it may be above the frame).
    pub falling: Option<(Side, u8, f32)>,
    /// Cells left out of the resting discs (the falling one's place).
    pub hidden: Vec<Cell>,
    /// Cells ringed in gold, and how strongly.
    pub rings: Vec<(Cell, f32)>,
}

pub struct FourSet {
    panel: MeshId,
    rail_side: MeshId,
    rail_bottom: MeshId,
    foot: MeshId,
    disc: MeshId,
    ring: MeshId,
    table: MeshId,
}

impl FourSet {
    pub fn new(renderer: &mut Renderer) -> FourSet {
        let r = DISC;
        let t = THICK;
        let disc = lathe(
            &[
                (0.0, 0.0),
                (r - 0.03, 0.0),
                (r, 0.03),
                (r, t - 0.03),
                (r - 0.03, t),
                (r * 0.8, t),
                (r * 0.78, t - 0.018),
                (r * 0.74, t - 0.018),
                (r * 0.72, t),
                (r * 0.56, t),
                (r * 0.54, t - 0.018),
                (r * 0.5, t - 0.018),
                (r * 0.48, t),
                (0.0, t),
            ],
            40,
        );
        let depth = (GAP + PANEL) * 2.0 + 0.04;
        FourSet {
            panel: renderer.mesh(&panel(PANEL)),
            rail_side: renderer.mesh(&cuboid(SIDE * 0.9, HEIGHT - FEET, depth)),
            rail_bottom: renderer.mesh(&cuboid(WIDTH, BOTTOM * 0.9, depth)),
            foot: renderer.mesh(&cuboid(1.05, FEET + 0.35, 2.3)),
            disc: renderer.mesh(&disc),
            ring: renderer.mesh(&lathe(&[(0.4, 0.0), (0.47, 0.0), (0.47, 0.01), (0.4, 0.01), (0.4, 0.0)], 40)),
            table: renderer.mesh(&tile()),
        }
    }

    fn disc_at(&self, things: &mut Vec<Thing>, side: Side, at: Vec3) {
        let tint = colour(match side {
            Side::First => RED,
            Side::Second => YELLOW,
        });
        things.push(Thing {
            mesh: self.disc,
            // Turned to face the viewer, its middle at `at`.
            transform: Mat4::translation(at + vec3(0.0, 0.0, -THICK / 2.0)) * Mat4::rotation_x(FRAC_PI_2),
            colour: tint,
            rough: 0.25,
            look: Look::Solid { shine: 1.0 },
        });
    }

    pub fn scene(&self, board: &four_in_a_row_core::Board, moving: &Moving, camera: Camera) -> Scene {
        let mut things = Vec::with_capacity(80);
        let blue = colour(BLUE);
        let plastic = Look::Solid { shine: 1.0 };
        for z in [GAP + PANEL / 2.0, -(GAP + PANEL / 2.0)] {
            things.push(Thing {
                mesh: self.panel,
                transform: Mat4::translation(vec3(0.0, 0.0, z)),
                colour: blue,
                rough: 0.22,
                look: plastic,
            });
        }
        for x in [SIDE * 0.45, WIDTH - SIDE * 0.45] {
            things.push(Thing {
                mesh: self.rail_side,
                transform: Mat4::translation(world(x, HEIGHT - FEET, 0.0)),
                colour: [blue[0] * 0.92, blue[1] * 0.92, blue[2] * 0.92],
                rough: 0.25,
                look: plastic,
            });
        }
        things.push(Thing {
            mesh: self.rail_bottom,
            transform: Mat4::translation(world(WIDTH / 2.0, HEIGHT - FEET, 0.0)),
            colour: [blue[0] * 0.9, blue[1] * 0.9, blue[2] * 0.9],
            rough: 0.25,
            look: plastic,
        });
        for x in [0.6, WIDTH - 0.6] {
            things.push(Thing {
                mesh: self.foot,
                transform: Mat4::translation(world(x, HEIGHT, 0.0)),
                colour: [blue[0] * 0.8, blue[1] * 0.8, blue[2] * 0.8],
                rough: 0.3,
                look: plastic,
            });
        }
        for (cell, side) in board.discs() {
            if moving.hidden.contains(&cell) {
                continue;
            }
            self.disc_at(&mut things, side, cell_point(cell));
        }
        if let Some((side, col, down)) = moving.falling {
            let (x, _) = crate::picture::cell_centre(Cell { col, row: 0 });
            self.disc_at(&mut things, side, world(x, down, 0.0));
        }
        for &(cell, strength) in &moving.rings {
            let at = cell_point(cell) + vec3(0.0, 0.0, GAP + PANEL + 0.005);
            things.push(Thing {
                mesh: self.ring,
                transform: Mat4::translation(at) * Mat4::rotation_x(FRAC_PI_2),
                colour: [1.0, 0.86 * strength + 0.1, 0.42 * strength],
                rough: 1.0,
                look: Look::Mark,
            });
        }
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, 0.0, 0.0), 0.0, vec3(40.0, 1.0, 40.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.45, 0.75, 0.55));
        Scene {
            things,
            camera,
            to_light,
            reach: REACH_X + 3.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use four_in_a_row_core::Game;

    /// `cargo test -p agon-four-in-a-row set3d -- --ignored` writes docs/looks/four-3d-*.png.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = FourSet::new(&mut renderer);
        let mut game = Game::new();
        for c in "4453362".chars() {
            game.play_text(&c.to_string()).unwrap();
        }
        let moving = Moving {
            falling: Some((Side::Second, 6, 1.2)),
            hidden: Vec::new(),
            rings: vec![(Cell { col: 1, row: 0 }, 1.0)],
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        for (pitch, yaw, name) in [(0.0, 0.0, "front"), (0.42, -0.55, "iso")] {
            let mut camera = Camera {
                yaw,
                pitch,
                target: vec3(0.0, HEIGHT / 2.0, 0.0),
                half_height: 5.0,
                aspect: 1.3,
            };
            camera.fit_box(REACH_X, 0.0, REACH_Z, 1.08);
            camera.half_height = camera.half_height.max(HEIGHT * 0.56);
            let scene = set.scene(game.board(), &moving, camera);
            renderer.render(1300, 1000, &scene);
            let (w, h, bytes) = renderer.read().unwrap();
            let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
            page.fill(tiny_skia::Color::from_rgba8(0xe8, 0xeb, 0xef, 255));
            let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            page.save_png(dir.join(format!("four-3d-{name}.png"))).unwrap();
        }
    }
}
