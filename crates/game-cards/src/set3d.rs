//! The card table in three dimensions, shared by the card games: green felt in a wooden rail,
//! the cards as thin slabs that cast their shadows (their faces are laid over them by the
//! window, from the deck's own pictures), clay chips in stacks, and a dealer button.

use game_3d::mesh::{Mesh, cuboid, extrude, lathe, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};

/// The table is 16 units wide and 10 deep; a card is 1.7 wide (a game may lay some smaller).
pub const WIDTH: f32 = 16.0;
pub const HEIGHT: f32 = 10.0;
pub const CARD_W: f32 = 1.7;
pub const CARD_H: f32 = CARD_W / crate::ASPECT;
/// A chip's diameter.
pub const CHIP: f32 = 0.5;

/// A chip's thickness, and a card's.
pub const CHIP_T: f32 = 0.07;
pub const CARD_T: f32 = 0.012;
pub const REACH_X: f32 = WIDTH / 2.0 + 0.2;
pub const REACH_Z: f32 = HEIGHT / 2.0 + 0.2;
pub const TALLEST: f32 = 1.2;

/// A point of the table (x from the left, y from the top, in table units) at a height.
pub fn world(x: f32, y: f32, h: f32) -> Vec3 {
    vec3(x - WIDTH / 2.0, h, y - HEIGHT / 2.0)
}

pub fn field(p: Vec3) -> (f32, f32) {
    (p.x + WIDTH / 2.0, p.z + HEIGHT / 2.0)
}

fn chip_colour(value: u32) -> [f32; 3] {
    match value {
        5 => [0.75, 0.14, 0.16],
        25 => [0.12, 0.47, 0.27],
        100 => [0.12, 0.12, 0.14],
        _ => [0.43, 0.2, 0.55],
    }
}

/// A card lying on the table, for its slab.
#[derive(Clone, Copy, Debug)]
pub struct Lying {
    pub at: (f32, f32),
    pub height: f32,
    /// How far it is turned on the table, in radians, clockwise seen from above (0: upright).
    pub turn: f32,
    /// How wide it shows across (1 flat, 0 edge-on while it turns).
    pub width: f32,
    /// Its size against a full card (smaller for a hand across the table, a crowded bout).
    pub scale: f32,
    pub alpha: f32,
}

/// The rail: its outer edge, how wide it is, the radius of its outer corners, how high it
/// stands over the felt.
const RAIL_X: f32 = WIDTH / 2.0 - 0.08;
const RAIL_Z: f32 = HEIGHT / 2.0 - 0.08;
const RAIL_W: f32 = 0.46;
const RAIL_R: f32 = 2.3;
const RAIL_UP: f32 = 0.16;
/// How deep the table is under the felt.
const BODY: f32 = 0.34;

/// An outline lying flat (in x and z) turned into a slab from `bottom` to `top`.
fn slab(outline: &[(f32, f32)], bottom: f32, top: f32) -> Mesh {
    // extrude gives the outline (x, y) a thickness along z; turned so that thickness stands up.
    let flat: Vec<(f32, f32)> = outline.iter().map(|&(x, z)| (x, -z)).collect();
    let mesh = extrude(&flat, top - bottom);
    Mesh::default().with(&mesh, Mat4::translation(vec3(0.0, (top + bottom) / 2.0, 0.0)) * Mat4::rotation_x(-std::f32::consts::FRAC_PI_2))
}

/// A rectangle with round corners, half sizes `hx` and `hz`, corner radius `r`.
fn rounded(hx: f32, hz: f32, r: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let steps = 14;
    for (cx, cz, from) in [(hx - r, hz - r, 0.0f32), (-(hx - r), hz - r, 90.0), (-(hx - r), -(hz - r), 180.0), (hx - r, -(hz - r), 270.0)] {
        for k in 0..=steps {
            let a = (from + 90.0 * k as f32 / steps as f32).to_radians();
            out.push((cx + r * a.cos(), cz + r * a.sin()));
        }
    }
    out
}

/// The rail all round: four straight pieces and four curved corners, as one mesh.
fn rail() -> Mesh {
    let (top, bottom) = (RAIL_UP, -BODY);
    let (cx, cz) = (RAIL_X - RAIL_R, RAIL_Z - RAIL_R);
    let (outer, inner) = (RAIL_R, RAIL_R - RAIL_W);
    let mut mesh = Mesh::default();
    // The straight pieces, between the corners' centres.
    for sz in [-1.0f32, 1.0] {
        let z = sz * (RAIL_Z - RAIL_W / 2.0);
        mesh.add(&cuboid(cx * 2.0, top - bottom, RAIL_W), Mat4::translation(vec3(0.0, bottom, z)));
    }
    for sx in [-1.0f32, 1.0] {
        let x = sx * (RAIL_X - RAIL_W / 2.0);
        mesh.add(&cuboid(RAIL_W, top - bottom, cz * 2.0), Mat4::translation(vec3(x, bottom, 0.0)));
    }
    // The corners: a quarter of a ring each.
    let steps = 16;
    for (sx, sz, from) in [(1.0f32, 1.0f32, 0.0f32), (-1.0, 1.0, 90.0), (-1.0, -1.0, 180.0), (1.0, -1.0, 270.0)] {
        let mut outline = Vec::new();
        for k in 0..=steps {
            let a = (from + 90.0 * k as f32 / steps as f32).to_radians();
            outline.push((sx * cx + outer * a.cos(), sz * cz + outer * a.sin()));
        }
        for k in (0..=steps).rev() {
            let a = (from + 90.0 * k as f32 / steps as f32).to_radians();
            outline.push((sx * cx + inner * a.cos(), sz * cz + inner * a.sin()));
        }
        mesh.add(&slab(&outline, bottom, top), Mat4::translation(vec3(0.0, 0.0, 0.0)));
    }
    mesh
}

pub struct CardTable {
    felt: MeshId,
    rail: MeshId,
    chip: MeshId,
    stripe: MeshId,
    card: MeshId,
    button: MeshId,
    table: MeshId,
}

impl CardTable {
    pub fn new(renderer: &mut Renderer) -> CardTable {
        let r = CHIP / 2.0;
        CardTable {
            felt: renderer.mesh(&slab(&rounded(RAIL_X - RAIL_W + 0.03, RAIL_Z - RAIL_W + 0.03, RAIL_R - RAIL_W + 0.03), -BODY, 0.0)),
            rail: renderer.mesh(&rail()),
            chip: renderer.mesh(&lathe(&[(0.0, 0.0), (r - 0.01, 0.0), (r, 0.01), (r, CHIP_T - 0.01), (r - 0.01, CHIP_T), (0.0, CHIP_T)], 32)),
            stripe: renderer.mesh(&lathe(&[(r * 0.62, 0.0), (r * 0.72, 0.0), (r * 0.72, 0.004), (r * 0.62, 0.004), (r * 0.62, 0.0)], 32)),
            card: renderer.mesh(&cuboid(CARD_W, CARD_T, CARD_H)),
            button: renderer.mesh(&lathe(&[(0.0, 0.0), (0.24, 0.0), (0.25, 0.02), (0.25, 0.06), (0.24, 0.08), (0.0, 0.08)], 32)),
            table: renderer.mesh(&tile()),
        }
    }

    /// Chips for an amount in stacks, their middle at `at`, as things in the scene.
    pub fn chips(&self, things: &mut Vec<Thing>, amount: u32, at: (f32, f32)) {
        let piles: Vec<(u32, u32)> = crate::chips_for(amount)
            .into_iter()
            .flat_map(|(v, n)| {
                std::iter::repeat_n((v, 10), (n / 10) as usize).chain((n % 10 > 0).then_some((v, n % 10)))
            })
            .take(6)
            .collect();
        let n = piles.len() as f32;
        for (i, (value, count)) in piles.iter().enumerate() {
            let x = at.0 + (i as f32 - (n - 1.0) / 2.0) * CHIP * 1.02;
            for k in 0..*count {
                let base = world(x, at.1, k as f32 * CHIP_T);
                things.push(Thing {
                    mesh: self.chip,
                    transform: Mat4::translation(base),
                    colour: chip_colour(*value),
                    rough: 0.45,
                    look: Look::Solid { shine: 0.6 },
                });
                things.push(Thing {
                    mesh: self.stripe,
                    transform: Mat4::translation(base + vec3(0.0, CHIP_T + 0.001, 0.0)),
                    colour: [0.96, 0.94, 0.88],
                    rough: 1.0,
                    look: Look::Mark,
                });
            }
        }
    }

    /// The scene: the table, the card slabs, the chips (given as amounts at places), the button.
    pub fn scene(&self, cards: &[Lying], chips: &[(u32, (f32, f32))], button: Option<(f32, f32)>, camera: Camera) -> Scene {
        let mut things = Vec::with_capacity(400);
        things.push(Thing {
            mesh: self.felt,
            transform: Mat4::translation(vec3(0.0, 0.0, 0.0)),
            colour: [0.1, 0.42, 0.28],
            rough: 0.95,
            look: Look::Solid { shine: 0.05 },
        });
        things.push(Thing {
            mesh: self.rail,
            transform: Mat4::translation(vec3(0.0, 0.0, 0.0)),
            colour: [0.38, 0.22, 0.12],
            rough: 0.35,
            look: Look::Wood { shine: 0.8 },
        });
        for c in cards {
            if c.alpha <= 0.05 {
                continue;
            }
            things.push(Thing {
                mesh: self.card,
                transform: Mat4::placed(world(c.at.0, c.at.1, c.height), -c.turn, vec3(c.width.max(0.02) * c.scale, 1.0, c.scale)),
                colour: [0.97, 0.96, 0.93],
                rough: 0.5,
                look: Look::Solid { shine: 0.4 },
            });
        }
        for &(amount, at) in chips {
            self.chips(&mut things, amount, at);
        }
        if let Some(at) = button {
            things.push(Thing { mesh: self.button, transform: Mat4::translation(world(at.0, at.1, 0.0)), colour: [0.97, 0.96, 0.92], rough: 0.4, look: Look::Solid { shine: 0.7 } });
        }
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -BODY, 0.0), 0.0, vec3(44.0, 1.0, 44.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.4, 0.8, 0.35));
        Scene { things, camera, to_light, reach: REACH_X + 1.5 }
    }
}

