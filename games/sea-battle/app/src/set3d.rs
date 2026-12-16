//! The two cases in three dimensions, side by side on the table as the flat screen shows
//! them: their waters large on the left, your fleet smaller on the right. Walnut cases with
//! brass screws, a teal sea with a hole for every peg, steel ships with their turrets and
//! bridges, and white and red pegs standing in the holes.

use std::f32::consts::FRAC_PI_2;

use game_3d::mesh::{Mesh, cuboid, lathe, prism, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};
use sea_battle_core::{Mark, Ship, ShipKind, Square, Waters};

use crate::picture::{BRASS, FRAME, GRID, OUTER, PEG_RED, PEG_WHITE, RUST, SEA, STEEL, WALNUT};

/// Your fleet's case beside theirs: its size against theirs, and the gap between them.
pub const K: f32 = 0.62;
pub const GAP: f32 = 0.9;
/// The two cases together, in their case's squares.
pub const WIDTH: f32 = OUTER * (1.0 + K) + GAP;
pub const HEIGHT: f32 = OUTER;

/// Where a case lies: its top-left corner in the field and its size (1 for theirs).
pub fn case_at(theirs: bool) -> (f32, f32, f32) {
    if theirs {
        (0.0, 0.0, 1.0)
    } else {
        (OUTER + GAP, (OUTER - OUTER * K) / 2.0, K)
    }
}

/// The middle of a square of a case, in the field.
pub fn square_centre(theirs: bool, sq: Square) -> (f32, f32) {
    let (x, y, k) = case_at(theirs);
    (
        x + (FRAME + f32::from(sq.col) + 0.5) * k,
        y + (FRAME + f32::from(sq.row) + 0.5) * k,
    )
}

/// The case and square under a point of the field.
pub fn square_under(x: f32, y: f32) -> Option<(bool, Square)> {
    for theirs in [true, false] {
        let (cx, cy, k) = case_at(theirs);
        let (u, v) = ((x - cx) / k - FRAME, (y - cy) / k - FRAME);
        if (0.0..10.0).contains(&u) && (0.0..10.0).contains(&v) {
            return Some((theirs, Square::new(u as u8, v as u8)));
        }
    }
    None
}

/// A point of the field on the table.
pub fn world(x: f32, y: f32) -> Vec3 {
    vec3(x - WIDTH / 2.0, 0.0, y - HEIGHT / 2.0)
}

/// The field's point under a point of the world.
pub fn field(p: Vec3) -> (f32, f32) {
    (p.x + WIDTH / 2.0, p.z + HEIGHT / 2.0)
}

/// How far the cases reach from the middle, to the sides and near and far.
pub const REACH_X: f32 = WIDTH / 2.0 + 0.2;
pub const REACH_Z: f32 = HEIGHT / 2.0 + 0.2;
pub const TALLEST: f32 = 0.6;

fn colour(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// What moves or is marked on the cases now.
#[derive(Clone, Debug, Default)]
pub struct Moving {
    /// A peg falling into a square: whose case, where, red or white, how high (0 down).
    pub falling: Option<(bool, Square, bool, f32)>,
    /// A ship going down, by its index in a case: whose case, how far (0 afloat, 1 sunk).
    pub sinking: Option<(bool, usize, f32)>,
    /// The square aimed at: whose case, where, how strong.
    pub aim: Option<(bool, Square, f32)>,
    /// A ring spreading from a square after a shot: whose case, where, how far, red or white.
    pub ring: Option<(bool, Square, f32, bool)>,
    /// The last shot on each case: theirs, then yours.
    pub last: [Option<Square>; 2],
    /// The game is over: their ships still afloat are shown too.
    pub reveal: bool,
}

pub struct SeaSet {
    base: MeshId,
    rim_long: MeshId,
    rim_short: MeshId,
    sea: MeshId,
    line_across: MeshId,
    line_down: MeshId,
    hole: MeshId,
    screw: MeshId,
    peg: MeshId,
    ring: MeshId,
    table: MeshId,
    /// For each length 1 to 5 (and the slim submarine as 6): hull, then deck works.
    ships: Vec<(MeshId, MeshId)>,
}

/// Points around a hull `len` long and `beam` wide, along x from its stern, across about 0.
fn hull_points(len: f32, beam: f32) -> Vec<(f32, f32)> {
    let b = beam / 2.0;
    let mut pts = Vec::new();
    // The stern, rounded.
    for i in 0..=6 {
        let a = std::f32::consts::PI * (0.5 + i as f32 / 6.0);
        pts.push((0.3 + a.cos() * 0.18, a.sin() * b));
    }
    // The flat side to the bow, then the bow's curve to its point and back.
    let bow = (len - 0.7).max(0.35);
    for i in 0..=8 {
        let t = i as f32 / 8.0;
        let x = bow + t * (len - 0.07 - bow);
        pts.push((x, -b * (1.0 - t * t)));
    }
    for i in (0..8).rev() {
        let t = i as f32 / 8.0;
        let x = bow + t * (len - 0.07 - bow);
        pts.push((x, b * (1.0 - t * t)));
    }
    // Already one way round: the stern from one side to the other, then along that side to
    // the bow's point and back down the first side.
    pts
}

/// The deck works of a ship: bridges, turrets with their barrels, a flight deck's island.
fn works(kind: ShipKind, len: f32, beam: f32, hull: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let block = |mesh: &mut Mesh, x: f32, w: f32, d: f32, h: f32| {
        mesh.add(&cuboid(w, h, d), Mat4::translation(vec3(x + w / 2.0, hull, 0.0)));
    };
    let turret = |mesh: &mut Mesh, x: f32, facing: f32| {
        let r = beam * 0.2;
        mesh.add(
            &lathe(&[(0.0, 0.0), (r, 0.0), (r, 0.07), (r * 0.75, 0.1), (0.0, 0.1)], 18),
            Mat4::translation(vec3(x, hull, 0.0)),
        );
        mesh.add(&cuboid(0.3, 0.035, 0.035), Mat4::translation(vec3(x + facing * 0.18, hull + 0.045, 0.0)));
    };
    match kind {
        ShipKind::Carrier => {
            block(&mut mesh, 0.2, len - 0.6, beam * 0.92, 0.04);
            block(&mut mesh, len * 0.55, 0.55, beam * 0.22, 0.2);
            mesh.add(&cuboid(0.12, 0.12, 0.05), Mat4::translation(vec3(len * 0.55 + 0.25, hull + 0.2, 0.0)));
        }
        ShipKind::Submarine => {
            block(&mut mesh, len * 0.42, 0.5, beam * 0.42, 0.2);
        }
        ShipKind::Battleship | ShipKind::Four => {
            turret(&mut mesh, 0.62, -1.0);
            block(&mut mesh, len * 0.36, 1.05, beam * 0.5, 0.16);
            block(&mut mesh, len * 0.36 + 0.3, 0.45, beam * 0.34, 0.3);
            turret(&mut mesh, len - 1.32, 1.0);
            turret(&mut mesh, len - 0.86, 1.0);
        }
        ShipKind::Cruiser | ShipKind::Three => {
            turret(&mut mesh, 0.6, -1.0);
            block(&mut mesh, len * 0.34, 0.8, beam * 0.48, 0.15);
            block(&mut mesh, len * 0.34 + 0.22, 0.36, beam * 0.32, 0.26);
            turret(&mut mesh, len - 0.9, 1.0);
        }
        ShipKind::Destroyer | ShipKind::Two => {
            block(&mut mesh, 0.38, 0.6, beam * 0.46, 0.15);
            block(&mut mesh, 0.5, 0.3, beam * 0.3, 0.24);
            turret(&mut mesh, len - 0.75, 1.0);
        }
        ShipKind::One => {
            block(&mut mesh, 0.25, 0.36, beam * 0.5, 0.14);
        }
    }
    mesh
}

fn mesh_slot(kind: ShipKind) -> usize {
    match kind {
        ShipKind::Submarine => 5,
        k => usize::from(k.len()) - 1,
    }
}

impl SeaSet {
    pub fn new(renderer: &mut Renderer) -> SeaSet {
        let mut ships = Vec::new();
        for slot in 0..6 {
            let (kind, len) = match slot {
                0 => (ShipKind::One, 1.0),
                1 => (ShipKind::Destroyer, 2.0),
                2 => (ShipKind::Cruiser, 3.0),
                3 => (ShipKind::Battleship, 4.0),
                4 => (ShipKind::Carrier, 5.0),
                _ => (ShipKind::Submarine, 3.0),
            };
            let beam = if slot == 5 { 0.5 } else if slot == 0 { 0.52 } else { 0.66 };
            let hull_h = if slot == 5 { 0.12 } else { 0.18 };
            let hull = prism(&hull_points(len, beam), hull_h).smoothed();
            ships.push((renderer.mesh(&hull), renderer.mesh(&works(kind, len, beam, hull_h))));
        }
        SeaSet {
            base: renderer.mesh(&cuboid(OUTER, 0.34, OUTER)),
            rim_long: renderer.mesh(&cuboid(OUTER, 0.09, FRAME)),
            rim_short: renderer.mesh(&cuboid(FRAME, 0.09, 10.0)),
            sea: renderer.mesh(&cuboid(10.0, 0.02, 10.0)),
            line_across: renderer.mesh(&cuboid(10.0, 0.003, 0.03)),
            line_down: renderer.mesh(&cuboid(0.03, 0.003, 10.0)),
            hole: renderer.mesh(&lathe(&[(0.0, 0.0), (0.08, 0.0), (0.08, 0.004), (0.0, 0.004)], 16)),
            screw: renderer.mesh(&lathe(&[(0.0, 0.0), (0.14, 0.0), (0.14, 0.03), (0.08, 0.05), (0.0, 0.055)], 20)),
            peg: renderer.mesh(&lathe(
                &[(0.0, 0.0), (0.13, 0.0), (0.13, 0.17), (0.115, 0.215), (0.07, 0.245), (0.0, 0.255)],
                24,
            )),
            ring: renderer.mesh(&lathe(&[(0.3, 0.0), (0.4, 0.0), (0.4, 0.006), (0.3, 0.006), (0.3, 0.0)], 40)),
            table: renderer.mesh(&tile()),
            ships,
        }
    }

    /// A point on a case's sea, in the world: `(u, v)` in that case's squares from the sea's corner.
    fn on_sea(theirs: bool, u: f32, v: f32) -> Vec3 {
        let (x, y, k) = case_at(theirs);
        world(x + (FRAME + u) * k, y + (FRAME + v) * k)
    }

    fn case(&self, things: &mut Vec<Thing>, theirs: bool) {
        let (x, y, k) = case_at(theirs);
        let middle = world(x + OUTER * k / 2.0, y + OUTER * k / 2.0);
        let scaled = |at: Vec3| Mat4::placed(at, 0.0, vec3(k, k, k));
        let walnut = colour(WALNUT);
        things.push(Thing {
            mesh: self.base,
            transform: scaled(middle + vec3(0.0, -0.34 * k, 0.0)),
            colour: walnut,
            rough: 0.45,
            look: Look::Wood { shine: 0.7 },
        });
        let edge = (OUTER - FRAME) / 2.0 * k;
        for (mesh, at) in [
            (self.rim_long, vec3(0.0, 0.0, -edge)),
            (self.rim_long, vec3(0.0, 0.0, edge)),
            (self.rim_short, vec3(-edge, 0.0, 0.0)),
            (self.rim_short, vec3(edge, 0.0, 0.0)),
        ] {
            things.push(Thing {
                mesh,
                transform: scaled(middle + at),
                colour: mix(walnut, [1.0, 0.9, 0.75], 0.06),
                rough: 0.4,
                look: Look::Wood { shine: 0.8 },
            });
        }
        let inset = FRAME * 0.5;
        for (cu, cv) in [(-inset, -inset), (10.0 + inset, -inset), (-inset, 10.0 + inset), (10.0 + inset, 10.0 + inset)] {
            things.push(Thing {
                mesh: self.screw,
                transform: scaled(SeaSet::on_sea(theirs, cu, cv) + vec3(0.0, 0.09 * k, 0.0)),
                colour: colour(BRASS),
                rough: 0.25,
                look: Look::Solid { shine: 1.0 },
            });
        }
        things.push(Thing {
            mesh: self.sea,
            transform: scaled(SeaSet::on_sea(theirs, 5.0, 5.0) + vec3(0.0, -0.01 * k, 0.0)),
            colour: colour(SEA),
            rough: 0.35,
            look: Look::Solid { shine: 0.8 },
        });
        for i in 0..=10 {
            let o = i as f32;
            things.push(Thing {
                mesh: self.line_across,
                transform: scaled(SeaSet::on_sea(theirs, 5.0, o) + vec3(0.0, 0.011 * k, 0.0)),
                colour: colour(GRID),
                rough: 1.0,
                look: Look::Mark,
            });
            things.push(Thing {
                mesh: self.line_down,
                transform: scaled(SeaSet::on_sea(theirs, o, 5.0) + vec3(0.0, 0.011 * k, 0.0)),
                colour: colour(GRID),
                rough: 1.0,
                look: Look::Mark,
            });
        }
        for sq in Square::all() {
            things.push(Thing {
                mesh: self.hole,
                transform: scaled(SeaSet::on_sea(theirs, f32::from(sq.col) + 0.5, f32::from(sq.row) + 0.5) + vec3(0.0, 0.012 * k, 0.0)),
                colour: [0.04, 0.17, 0.21],
                rough: 1.0,
                look: Look::Mark,
            });
        }
    }

    fn ship(&self, things: &mut Vec<Thing>, theirs: bool, ship: &Ship, sunk: f32, rise: f32) {
        let (_, _, k) = case_at(theirs);
        let (c, r) = (f32::from(ship.at.col), f32::from(ship.at.row));
        let (origin, turn) = if ship.down {
            (SeaSet::on_sea(theirs, c + 0.5, r), -FRAC_PI_2)
        } else {
            (SeaSet::on_sea(theirs, c, r + 0.5), 0.0)
        };
        // Going down, it sinks into the water and lists a little.
        let at = origin + vec3(0.0, (0.01 - 0.14 * sunk.min(1.0) - 0.3 * (1.0 - rise)) * k, 0.0);
        let place = Mat4::placed(at, turn, vec3(k, k, k)) * Mat4::rotation_x(0.12 * sunk);
        let hull = mix(colour(STEEL), colour(RUST), sunk);
        let (hull_mesh, works_mesh) = self.ships[mesh_slot(ship.kind)];
        things.push(Thing {
            mesh: hull_mesh,
            transform: place,
            colour: hull,
            rough: 0.42,
            look: Look::Solid { shine: 0.9 },
        });
        things.push(Thing {
            mesh: works_mesh,
            transform: place,
            colour: mix(hull, [1.0, 1.0, 1.0], 0.12),
            rough: 0.4,
            look: Look::Solid { shine: 0.9 },
        });
    }

    fn peg(&self, things: &mut Vec<Thing>, theirs: bool, sq: Square, red: bool, height: f32) {
        let (_, _, k) = case_at(theirs);
        things.push(Thing {
            mesh: self.peg,
            transform: Mat4::placed(
                SeaSet::on_sea(theirs, f32::from(sq.col) + 0.5, f32::from(sq.row) + 0.5) + vec3(0.0, (0.004 + height) * k, 0.0),
                0.0,
                vec3(k, k, k),
            ),
            colour: colour(if red { PEG_RED } else { PEG_WHITE }),
            rough: 0.3,
            look: Look::Solid { shine: 1.0 },
        });
    }

    /// The scene: their waters as the shooter sees them (only the sunk ships), your fleet whole.
    pub fn scene(&self, theirs: &Waters, mine: &Waters, moving: &Moving, camera: Camera) -> Scene {
        let mut things = Vec::with_capacity(520);
        for (is_theirs, waters) in [(true, theirs), (false, mine)] {
            self.case(&mut things, is_theirs);
            for (i, ship) in waters.ships.iter().enumerate() {
                let sunk = waters.is_sunk(i);
                let going = moving.sinking.filter(|s| s.0 == is_theirs && s.1 == i).map(|s| s.2);
                match (is_theirs, sunk, going) {
                    // Their ship comes up out of the water as it is found sunk.
                    (true, _, Some(p)) => self.ship(&mut things, true, ship, 1.0, p),
                    (true, true, None) => self.ship(&mut things, true, ship, 1.0, 1.0),
                    (true, false, None) if moving.reveal => self.ship(&mut things, true, ship, 0.0, 1.0),
                    (true, false, None) => {}
                    (false, _, Some(p)) => self.ship(&mut things, false, ship, p, 1.0),
                    (false, sunk, None) => self.ship(&mut things, false, ship, if sunk { 1.0 } else { 0.0 }, 1.0),
                }
            }
            for sq in Square::all() {
                // A hit peg stands on the deck of the ship it hit, where that ship is shown.
                let on_deck = |sq: Square| {
                    let shown = waters.ship_at(sq).is_some_and(|i| !is_theirs || waters.is_sunk(i) || moving.reveal);
                    if shown { 0.16 } else { 0.0 }
                };
                match waters.mark(sq) {
                    Mark::Unknown => {}
                    Mark::Miss => self.peg(&mut things, is_theirs, sq, false, 0.0),
                    _ => self.peg(&mut things, is_theirs, sq, true, on_deck(sq)),
                }
            }
            if let Some(last) = moving.last[usize::from(!is_theirs)] {
                let (_, _, k) = case_at(is_theirs);
                things.push(Thing {
                    mesh: self.ring,
                    transform: Mat4::placed(
                        SeaSet::on_sea(is_theirs, f32::from(last.col) + 0.5, f32::from(last.row) + 0.5) + vec3(0.0, 0.014 * k, 0.0),
                        0.0,
                        vec3(k, 1.0, k),
                    ),
                    colour: [0.95, 0.77, 0.35],
                    rough: 1.0,
                    look: Look::Mark,
                });
            }
        }
        if let Some((is_theirs, sq, red, height)) = moving.falling {
            self.peg(&mut things, is_theirs, sq, red, height);
        }
        if let Some((is_theirs, sq, strength)) = moving.aim {
            let (_, _, k) = case_at(is_theirs);
            let size = k * (1.0 + 0.8 * (1.0 - strength));
            things.push(Thing {
                mesh: self.ring,
                transform: Mat4::placed(
                    SeaSet::on_sea(is_theirs, f32::from(sq.col) + 0.5, f32::from(sq.row) + 0.5) + vec3(0.0, 0.016 * k, 0.0),
                    0.0,
                    vec3(size, 1.0, size),
                ),
                colour: [0.98, 0.84, 0.45],
                rough: 1.0,
                look: Look::Mark,
            });
        }
        if let Some((is_theirs, sq, spread, red)) = moving.ring {
            let (_, _, k) = case_at(is_theirs);
            let size = k * (0.9 + 1.6 * spread);
            things.push(Thing {
                mesh: self.ring,
                transform: Mat4::placed(
                    SeaSet::on_sea(is_theirs, f32::from(sq.col) + 0.5, f32::from(sq.row) + 0.5) + vec3(0.0, 0.015 * k, 0.0),
                    0.0,
                    vec3(size, 1.0, size),
                ),
                colour: mix(if red { [1.0, 0.45, 0.3] } else { [0.8, 0.95, 1.0] }, colour(SEA), spread),
                rough: 1.0,
                look: Look::Mark,
            });
        }
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -0.34, 0.0), 0.0, vec3(44.0, 1.0, 44.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.55, 0.78, 0.3));
        Scene {
            things,
            camera,
            to_light,
            reach: REACH_X + 1.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_3d::camera::{ISOMETRIC, TOP};
    use sea_battle_core::{Fleet, Game, Side};

    #[test]
    fn squares_and_points_agree_on_both_cases() {
        for theirs in [true, false] {
            for sq in Square::all() {
                let (x, y) = square_centre(theirs, sq);
                assert_eq!(square_under(x, y), Some((theirs, sq)));
                let back = field(world(x, y));
                assert!((back.0 - x).abs() < 1e-4 && (back.1 - y).abs() < 1e-4);
            }
        }
        assert_eq!(square_under(OUTER + GAP * 0.5, 5.0), None);
    }

    /// `cargo test -p agon-sea-battle set3d -- --ignored` writes docs/looks/sea-3d-*.png.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = SeaSet::new(&mut renderer);
        let mut game = Game::new(Fleet::Classic, 21);
        game.set_ready(Side::One);
        game.set_ready(Side::Two);
        let mut i = 0;
        while game.shots().len() < 46 {
            let side = game.turn();
            let open = game.open_squares(side);
            game.shoot(side, open[(i * 13) % open.len()]).unwrap();
            i += 1;
        }
        let moving = Moving {
            last: [Some(Square::new(4, 4)), Some(Square::new(2, 2))],
            falling: Some((true, Square::new(6, 3), true, 0.6)),
            ..Default::default()
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        for (pitch, yaw, name) in [(TOP, 0.0, "top"), (ISOMETRIC + 0.08, -0.42, "iso")] {
            let mut camera = Camera {
                yaw,
                pitch,
                target: vec3(0.0, 0.1, 0.0),
                half_height: 5.0,
                aspect: 1.6,
            };
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.04);
            let scene = set.scene(game.waters(Side::Two), game.waters(Side::One), &moving, camera);
            renderer.render(1600, 1000, &scene);
            let (w, h, bytes) = renderer.read().unwrap();
            let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
            page.fill(tiny_skia::Color::from_rgba8(0xe8, 0xeb, 0xef, 255));
            let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            page.save_png(dir.join(format!("sea-3d-{name}.png"))).unwrap();
        }
    }
}
