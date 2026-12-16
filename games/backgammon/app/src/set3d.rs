//! The backgammon set in three dimensions: a wooden board with its frame, bar and tray,
//! twenty-four inlaid points, turned checkers lying along them, and the dice.

use backgammon_core::{Board, Side};
use game_3d::mesh::{cuboid, lathe, prism, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};

use crate::layout::{
    BAR, FRAME, HALF, HEIGHT, OUTER_HEIGHT, OUTER_WIDTH, POINT_LENGTH, TRAY, WIDTH, checkers,
    point_place,
};
use crate::motion::{DieShow, Hidden, dice_at_rest};
use crate::picture::Extras;

/// A checker's thickness, and how high the rim stands over the field.
pub const THICK: f32 = 0.24;
const RIM: f32 = 0.26;

fn colour(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

/// A place of the field (x from its left edge, y from its top, in checker widths) in the world.
pub fn world(x: f32, y: f32) -> Vec3 {
    vec3(
        x + FRAME - OUTER_WIDTH / 2.0,
        0.0,
        y + FRAME - OUTER_HEIGHT / 2.0,
    )
}

/// The field's place under a point of the world.
pub fn field(p: Vec3) -> (f32, f32) {
    (
        p.x - FRAME + OUTER_WIDTH / 2.0,
        p.z - FRAME + OUTER_HEIGHT / 2.0,
    )
}

/// How far the board reaches to the sides and near and far, for fitting a camera.
pub const REACH_X: f32 = OUTER_WIDTH / 2.0 + 0.2;
pub const REACH_Z: f32 = OUTER_HEIGHT / 2.0 + 0.2;
pub const TALLEST: f32 = 0.9;

/// Where the checker a side bore off as its `k`th (from 0) lies in the tray: flat, in piles
/// of eight, the side below at the near end.
pub fn tray_place(below: Side, side: Side, k: u8) -> Vec3 {
    let (pile, level) = (f32::from(k / 8), f32::from(k % 8));
    let y = if side == below {
        HEIGHT - 0.6 - pile
    } else {
        0.6 + pile
    };
    world(WIDTH + FRAME + TRAY / 2.0, y) + vec3(0.0, 0.012 + level * THICK, 0.0)
}

/// What is moving: the checkers in the air (and the places left empty for them), and the dice
/// as they are now.
#[derive(Clone, Debug, Default)]
pub struct Moving {
    pub hidden: Hidden,
    /// Each checker in the air: whose it is and where.
    pub flying: Vec<(Side, Vec3)>,
    pub dice: Vec<DieShow>,
}

impl Moving {
    /// Nothing in the air, the dice of `extras` lying still.
    pub fn at_rest(extras: &Extras, below: Side) -> Moving {
        Moving {
            dice: extras
                .dice
                .map(|(a, b, left)| {
                    dice_at_rest((a, b), left, extras.roller.is_none_or(|r| r == below))
                })
                .unwrap_or_default(),
            ..Default::default()
        }
    }
}

/// What is lit: a checker lifted in the hand, and places it may go to.
#[derive(Clone, Debug, Default)]
pub struct Marks {
    /// The point (as the side below counts; 0 for the bar) whose top checker is lifted.
    pub lifted: Option<u8>,
    /// Places a checker may land, in the field's measures.
    pub targets: Vec<(f32, f32)>,
}

pub struct BackgammonSet {
    floor: MeshId,
    bar_long: MeshId,
    bar_side: MeshId,
    bar_middle: MeshId,
    tray_floor: MeshId,
    point: MeshId,
    checker: MeshId,
    die: MeshId,
    pip: MeshId,
    spot: MeshId,
    table: MeshId,
}

impl BackgammonSet {
    pub fn new(renderer: &mut Renderer) -> BackgammonSet {
        // A turned checker: a rounded rim and a ring cut into its face.
        let checker = lathe(
            &[
                (0.0, 0.0),
                (0.42, 0.0),
                (0.45, 0.03),
                (0.45, THICK - 0.03),
                (0.42, THICK),
                (0.33, THICK),
                (0.31, THICK - 0.03),
                (0.27, THICK - 0.03),
                (0.25, THICK),
                (0.0, THICK),
            ],
            44,
        );
        BackgammonSet {
            // A hair inside the rim, so the rim's wood is all that shows at the sides.
            floor: renderer.mesh(&cuboid(OUTER_WIDTH - 0.06, 0.39, OUTER_HEIGHT - 0.06)),
            bar_long: renderer.mesh(&cuboid(OUTER_WIDTH, 0.4 + RIM, FRAME)),
            bar_side: renderer.mesh(&cuboid(FRAME, 0.4 + RIM, HEIGHT)),
            bar_middle: renderer.mesh(&cuboid(BAR, 0.4 + 0.1, HEIGHT)),
            tray_floor: renderer.mesh(&cuboid(TRAY, 0.012, HEIGHT)),
            point: renderer.mesh(&prism(
                &[(-0.46, 0.0), (0.46, 0.0), (0.0, POINT_LENGTH)],
                0.012,
            )),
            checker: renderer.mesh(&checker),
            die: renderer.mesh(&cuboid(0.72, 0.72, 0.72)),
            pip: renderer.mesh(&lathe(&[(0.0, 0.0), (0.075, 0.0), (0.075, 0.006), (0.0, 0.006)], 20)),
            spot: renderer.mesh(&lathe(
                &[(0.30, 0.0), (0.40, 0.0), (0.40, 0.014), (0.30, 0.014), (0.30, 0.0)],
                36,
            )),
            table: renderer.mesh(&tile()),
        }
    }

    /// The scene: the board seen from `below`'s side, its checkers, dice and marks.
    pub fn scene(
        &self,
        board: &Board,
        below: Side,
        moving: &Moving,
        marks: &Marks,
        rise: f32,
        camera: Camera,
    ) -> Scene {
        use crate::picture::{DARK_POINT, FIELD_WOOD, FRAME_WOOD, INK, IVORY, LIGHT_POINT};
        let mut things = Vec::with_capacity(120);
        let frame = colour(FRAME_WOOD);
        let wood = |shine: f32| Look::Wood { shine };
        let mut solid = |mesh: MeshId, at: Vec3, colour: [f32; 3], rough: f32, look: Look| {
            things.push(Thing {
                mesh,
                transform: Mat4::translation(at),
                colour,
                rough,
                look,
            });
        };
        // The floor of the field, the rim around it, the bar, the wall before the tray.
        solid(self.floor, vec3(0.0, -0.39, 0.0), colour(FIELD_WOOD), 0.6, wood(0.4));
        let edge_z = OUTER_HEIGHT / 2.0 - FRAME / 2.0;
        solid(self.bar_long, vec3(0.0, -0.4, edge_z), frame, 0.42, wood(0.7));
        solid(self.bar_long, vec3(0.0, -0.4, -edge_z), frame, 0.42, wood(0.7));
        let left = -OUTER_WIDTH / 2.0 + FRAME / 2.0;
        solid(self.bar_side, vec3(left, -0.4, 0.0), frame, 0.42, wood(0.7));
        solid(self.bar_side, vec3(left + FRAME + WIDTH, -0.4, 0.0), frame, 0.42, wood(0.7));
        solid(
            self.bar_side,
            vec3(OUTER_WIDTH / 2.0 - FRAME / 2.0, -0.4, 0.0),
            frame,
            0.42,
            wood(0.7),
        );
        solid(
            self.bar_middle,
            world(HALF + BAR / 2.0, HEIGHT / 2.0) + vec3(0.0, -0.4, 0.0),
            frame,
            0.42,
            wood(0.7),
        );
        solid(
            self.tray_floor,
            world(WIDTH + FRAME + TRAY / 2.0, HEIGHT / 2.0),
            [frame[0] * 0.7, frame[1] * 0.7, frame[2] * 0.7],
            0.8,
            Look::Solid { shine: 0.2 },
        );

        // The points, inlaid: dark and light in turn.
        for point in 1..=24u8 {
            let (x, top) = point_place(point);
            let base = world(x, if top { 0.0 } else { HEIGHT });
            let tint = if point % 2 == 0 { DARK_POINT } else { LIGHT_POINT };
            things.push(Thing {
                mesh: self.point,
                // The prism points away from the viewer; the top row is turned to point toward.
                transform: Mat4::placed(
                    base,
                    if top { std::f32::consts::PI } else { 0.0 },
                    vec3(1.0, 1.0, 1.0),
                ),
                colour: colour(tint),
                rough: 0.7,
                look: Look::Solid { shine: 0.3 },
            });
        }

        // The checkers.
        let lying = checkers(board, below);
        // The top checker of a lifted point is the last one listed on it.
        let lifted_index = marks.lifted.and_then(|point| {
            lying.iter().rposition(|c| c.point == point && (point != 0 || c.side == below))
        });
        for (i, c) in lying.iter().enumerate() {
            if moving.hidden.lying.contains(c) {
                continue;
            }
            let on_bar = c.point == 0;
            let base = if on_bar { 0.1 } else { 0.0 };
            let lift = if lifted_index == Some(i) { 0.38 * rise } else { 0.0 };
            let (tint, rough) = match c.side {
                Side::White => (colour(IVORY), 0.36),
                Side::Black => (colour(INK), 0.28),
            };
            things.push(Thing {
                mesh: self.checker,
                transform: Mat4::placed(
                    world(c.x, c.y) + vec3(0.0, base + f32::from(c.layer) * THICK + lift, 0.0),
                    0.0,
                    vec3(1.0, 1.0, 1.0),
                ),
                colour: tint,
                rough,
                look: Look::Solid { shine: 1.0 },
            });
        }
        // Borne off: flat stacks in the tray, eight high. Then those in the air.
        let checker_look = |side: Side| match side {
            Side::White => (colour(IVORY), 0.36),
            Side::Black => (colour(INK), 0.28),
        };
        for side in [Side::White, Side::Black] {
            let (tint, rough) = checker_look(side);
            let shown = board.off(side).saturating_sub(moving.hidden.off[side as usize]);
            for k in 0..shown {
                things.push(Thing {
                    mesh: self.checker,
                    transform: Mat4::translation(tray_place(below, side, k)),
                    colour: tint,
                    rough,
                    look: Look::Solid { shine: 1.0 },
                });
            }
        }
        for &(side, at) in &moving.flying {
            let (tint, rough) = checker_look(side);
            things.push(Thing {
                mesh: self.checker,
                transform: Mat4::translation(at),
                colour: tint,
                rough,
                look: Look::Solid { shine: 1.0 },
            });
        }

        // Where the lifted checker may go.
        for &(x, y) in &marks.targets {
            things.push(Thing {
                mesh: self.spot,
                transform: Mat4::translation(world(x, y) + vec3(0.0, 0.014, 0.0)),
                colour: [0.24, 0.49, 0.63],
                rough: 1.0,
                look: Look::Mark,
            });
        }

        // The dice, with their pips on the face that is up. In the air a die rocks as it
        // turns; its pips ride on it.
        for die in &moving.dice {
            let at = world(die.x, die.y) + vec3(0.0, die.height * 0.9, 0.0);
            let rock = die.height * 0.8 * die.turn.signum();
            let placed = Mat4::translation(at + vec3(0.0, 0.36, 0.0))
                * Mat4::rotation_y(die.turn)
                * Mat4::rotation_x(rock)
                * Mat4::translation(vec3(0.0, -0.36, 0.0));
            things.push(Thing {
                mesh: self.die,
                transform: placed,
                colour: if die.used { [0.74, 0.70, 0.63] } else { colour(IVORY) },
                rough: 0.3,
                look: Look::Solid { shine: 1.0 },
            });
            let (p, q, r) = (-0.19, 0.0, 0.19);
            let spots: &[(f32, f32)] = match die.face {
                1 => &[(q, q)],
                2 => &[(p, p), (r, r)],
                3 => &[(p, p), (q, q), (r, r)],
                4 => &[(p, p), (r, p), (p, r), (r, r)],
                5 => &[(p, p), (r, p), (q, q), (p, r), (r, r)],
                _ => &[(p, p), (r, p), (p, q), (r, q), (p, r), (r, r)],
            };
            for &(sx, sz) in spots {
                things.push(Thing {
                    mesh: self.pip,
                    transform: placed * Mat4::translation(vec3(sx, 0.721, sz)),
                    colour: if die.used { [0.42, 0.38, 0.36] } else { colour(INK) },
                    rough: 1.0,
                    look: Look::Mark,
                });
            }
        }

        // The table: only the board's shadow shows on it.
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -0.4, 0.0), 0.0, vec3(40.0, 1.0, 40.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.62, 0.74, 0.22));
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

    #[test]
    fn the_field_and_the_world_agree() {
        for (x, y) in [(0.5, 0.5), (6.5, 5.5), (12.5, 10.5)] {
            let back = field(world(x, y));
            assert!((back.0 - x).abs() < 1e-5 && (back.1 - y).abs() < 1e-5);
        }
        // The middle of the bar is left of the world's middle by half the tray and a frame.
        assert!(world(WIDTH / 2.0, HEIGHT / 2.0).x < 0.0);
    }

    /// `cargo test -p agon-backgammon set3d -- --ignored` writes docs/looks/backgammon-3d-*.png.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = BackgammonSet::new(&mut renderer);
        let mut board = Board::start();
        board.set(Side::White, 24, 1);
        board.set(Side::White, 20, 1);
        board.set(Side::Black, 13, 4);
        board.set_bar(Side::Black, 1);
        board.set(Side::White, 6, 4);
        board.set_off(Side::White, 3);
        let extras = Extras {
            dice: Some((5, 3, 1)),
            roller: Some(Side::White),
        };
        let marks = Marks {
            lifted: Some(8),
            targets: vec![(crate::layout::point_place(5).0, HEIGHT - 0.5)],
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        for (pitch, yaw, name) in [(TOP, 0.0, "top"), (ISOMETRIC + 0.12, -0.5, "iso")] {
            let mut camera = Camera {
                yaw,
                pitch,
                target: vec3(0.0, 0.1, 0.0),
                half_height: 5.0,
                aspect: 1.3,
            };
            camera.fit_box(REACH_X, TALLEST, REACH_Z, 1.06);
            let scene = set.scene(
                &board,
                Side::White,
                &Moving::at_rest(&extras, Side::White),
                &marks,
                1.0,
                camera,
            );
            renderer.render(1300, 1000, &scene);
            let (w, h, bytes) = renderer.read().unwrap();
            let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
            page.fill(tiny_skia::Color::from_rgba8(0xe8, 0xeb, 0xef, 255));
            let picture =
                tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            page.draw_pixmap(
                0,
                0,
                picture.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
            page.save_png(dir.join(format!("backgammon-3d-{name}.png"))).unwrap();
        }
    }
}
