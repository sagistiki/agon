//! The checkers set in three dimensions: a board of sixty-four wooden blocks in a frame, and
//! turned pieces on it; a king is two pieces stacked, with a gold ring on top.

use checkers_core::{Board, Piece, Side, Square};
use game_3d::mesh::{cuboid, lathe, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};

use crate::layout::{FRAME, OUTER, centre};
use crate::picture::{DARK, FRAME_WOOD, GOLD, INK, IVORY, LIGHT};

/// A piece's thickness.
pub const THICK: f32 = 0.2;
/// How far the board reaches from the middle, and how tall a king stands.
pub const REACH: f32 = OUTER / 2.0 + 0.1;
pub const TALLEST: f32 = 0.5;

fn colour(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// A point of the field (x from the left, y from the top, 0 to 8) on the board's top.
pub fn world(x: f32, y: f32) -> Vec3 {
    vec3(x - 4.0, 0.0, y - 4.0)
}

/// The field's point under a point of the world.
pub fn field(p: Vec3) -> (f32, f32) {
    (p.x + 4.0, p.z + 4.0)
}

/// Where a piece on a square stands.
pub fn on_square(sq: Square, below: Side) -> Vec3 {
    let (x, y) = centre(sq, below);
    world(x, y)
}

/// What is lit on the board.
#[derive(Clone, Debug, Default)]
pub struct Marks {
    pub last: Option<(Square, Square)>,
    pub chosen: Option<Square>,
    /// Where the chosen piece may land; true where it takes.
    pub targets: Vec<(Square, bool)>,
}

/// What is moving: the squares whose piece is in the air, the pieces in the air, and the
/// pieces leaving the board (how much of each still shows).
#[derive(Clone, Debug, Default)]
pub struct Moving {
    pub hidden: Vec<Square>,
    pub flying: Vec<(Piece, Vec3)>,
    pub leaving: Vec<(Piece, Vec3, f32)>,
}

pub struct CheckersSet {
    block: MeshId,
    bar_long: MeshId,
    bar_short: MeshId,
    table: MeshId,
    disc: MeshId,
    band: MeshId,
    dot: MeshId,
    ring: MeshId,
}

impl CheckersSet {
    pub fn new(renderer: &mut Renderer) -> CheckersSet {
        let disc = lathe(
            &[
                (0.0, 0.0),
                (0.37, 0.0),
                (0.4, 0.03),
                (0.4, THICK - 0.03),
                (0.37, THICK),
                (0.3, THICK),
                (0.285, THICK - 0.022),
                (0.25, THICK - 0.022),
                (0.235, THICK),
                (0.0, THICK),
            ],
            48,
        );
        CheckersSet {
            block: renderer.mesh(&cuboid(1.0, 0.3, 1.0)),
            bar_long: renderer.mesh(&cuboid(OUTER, 0.34, FRAME)),
            bar_short: renderer.mesh(&cuboid(FRAME, 0.34, 8.0)),
            table: renderer.mesh(&tile()),
            disc: renderer.mesh(&disc),
            band: renderer.mesh(&lathe(
                &[(0.2, 0.0), (0.27, 0.0), (0.27, 0.05), (0.2, 0.05), (0.2, 0.0)],
                40,
            )),
            dot: renderer.mesh(&lathe(&[(0.0, 0.0), (0.15, 0.0), (0.15, 0.012), (0.0, 0.012)], 32)),
            ring: renderer.mesh(&lathe(
                &[(0.38, 0.0), (0.46, 0.0), (0.46, 0.012), (0.38, 0.012), (0.38, 0.0)],
                40,
            )),
        }
    }

    /// One piece standing at `at`, `rise` of its full height (it sinks as it leaves).
    fn piece(&self, things: &mut Vec<Thing>, piece: Piece, at: Vec3, rise: f32) {
        let (tint, rough) = match piece.side {
            Side::White => (colour(IVORY), 0.36),
            Side::Black => (colour(INK), 0.28),
        };
        let rise = rise.clamp(0.02, 1.0);
        let layers: u8 = if piece.king { 2 } else { 1 };
        for layer in 0..layers {
            things.push(Thing {
                mesh: self.disc,
                transform: Mat4::placed(
                    at + vec3(0.0, f32::from(layer) * THICK * rise, 0.0),
                    0.0,
                    vec3(1.0, rise, 1.0),
                ),
                colour: tint,
                rough,
                look: Look::Solid { shine: 1.0 },
            });
        }
        if piece.king {
            things.push(Thing {
                mesh: self.band,
                transform: Mat4::placed(
                    at + vec3(0.0, 2.0 * THICK * rise - 0.02, 0.0),
                    0.0,
                    vec3(1.0, rise, 1.0),
                ),
                colour: colour(GOLD),
                rough: 0.2,
                look: Look::Solid { shine: 1.0 },
            });
        }
    }

    /// The scene: the board seen from `below`'s side, its pieces, what moves and what is lit.
    pub fn scene(
        &self,
        board: &Board,
        below: Side,
        moving: &Moving,
        marks: &Marks,
        camera: Camera,
    ) -> Scene {
        let mut things = Vec::with_capacity(140);
        let warm = [1.0, 0.85, 0.42];
        let accent = [0.24, 0.49, 0.63];
        for i in 0..64u8 {
            let sq = Square(i);
            let mut tint = colour(if sq.is_dark() { DARK } else { LIGHT });
            if marks.last.is_some_and(|(a, b)| a == sq || b == sq) {
                tint = mix(tint, warm, 0.42);
            }
            if marks.chosen == Some(sq) {
                tint = mix(tint, accent, 0.5);
            }
            things.push(Thing {
                mesh: self.block,
                transform: Mat4::translation(on_square(sq, below) + vec3(0.0, -0.3, 0.0)),
                colour: tint,
                rough: 0.55,
                look: Look::Wood { shine: 0.5 },
            });
        }
        let edge = 4.0 + FRAME / 2.0;
        for (mesh, at) in [
            (self.bar_long, vec3(0.0, -0.3, edge)),
            (self.bar_long, vec3(0.0, -0.3, -edge)),
            (self.bar_short, vec3(edge, -0.3, 0.0)),
            (self.bar_short, vec3(-edge, -0.3, 0.0)),
        ] {
            things.push(Thing {
                mesh,
                transform: Mat4::translation(at),
                colour: colour(FRAME_WOOD),
                rough: 0.4,
                look: Look::Wood { shine: 0.7 },
            });
        }
        for &(sq, takes) in &marks.targets {
            let base = colour(if sq.is_dark() { DARK } else { LIGHT });
            things.push(Thing {
                mesh: if takes { self.ring } else { self.dot },
                transform: Mat4::translation(on_square(sq, below)),
                colour: mix(base, accent, 0.8),
                rough: 1.0,
                look: Look::Mark,
            });
        }
        for (sq, piece) in board.pieces() {
            if moving.hidden.contains(&sq) {
                continue;
            }
            self.piece(&mut things, piece, on_square(sq, below), 1.0);
        }
        for &(piece, at, shown) in &moving.leaving {
            self.piece(&mut things, piece, at, shown);
        }
        for &(piece, at) in &moving.flying {
            self.piece(&mut things, piece, at, 1.0);
        }
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -0.3, 0.0), 0.0, vec3(30.0, 1.0, 30.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.6, 0.76, 0.24));
        Scene {
            things,
            camera,
            to_light,
            reach: REACH + 1.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_3d::camera::{ISOMETRIC, TOP};

    #[test]
    fn the_field_and_the_world_agree() {
        for i in 0..64u8 {
            let (x, y) = centre(Square(i), Side::Black);
            let back = field(world(x, y));
            assert!((back.0 - x).abs() < 1e-5 && (back.1 - y).abs() < 1e-5);
        }
    }

    /// `cargo test -p agon-checkers set3d -- --ignored` writes docs/looks/checkers-3d-*.png.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = CheckersSet::new(&mut renderer);
        let mut board = Board::start();
        board.put(Square::new(2, 2), None);
        board.put(Square::new(3, 3), Some(Piece::man(Side::White)));
        board.put(Square::new(5, 5), None);
        board.put(Square::new(4, 4), Some(Piece::king(Side::Black)));
        let marks = Marks {
            last: Some((Square::new(2, 2), Square::new(3, 3))),
            chosen: Some(Square::new(3, 3)),
            targets: vec![(Square::new(5, 5), true)],
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/looks");
        for (pitch, yaw, name) in [(TOP, 0.0, "top"), (ISOMETRIC + 0.1, -0.55, "iso")] {
            let mut camera = Camera {
                yaw,
                pitch,
                target: vec3(0.0, 0.1, 0.0),
                half_height: 5.0,
                aspect: 1.25,
            };
            camera.fit(REACH, TALLEST, 1.05);
            let scene = set.scene(&board, Side::White, &Moving::default(), &marks, camera);
            renderer.render(1250, 1000, &scene);
            let (w, h, bytes) = renderer.read().unwrap();
            let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
            page.fill(tiny_skia::Color::from_rgba8(0xe8, 0xeb, 0xef, 255));
            let picture =
                tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            page.save_png(dir.join(format!("checkers-3d-{name}.png"))).unwrap();
        }
    }
}
