//! The chess set in three dimensions: pieces turned on a lathe (the knight's head cut from
//! its outline), a board of sixty-four blocks in a frame, and the scene built from a position.

use chess_core::{Color, Piece, PieceKind, Square};
use game_3d::mesh::{arc, cuboid, lathe, loft, outline, smooth, sphere, tile};
use game_3d::{Camera, Look, Mat4, Mesh, MeshId, Renderer, Scene, Thing, Vec3, vec3};

/// How round the lathe turns: more is smoother.
const TURN: usize = 44;

/// The foot every piece stands on, up to where its body starts.
fn foot(r: f32) -> Vec<(f32, f32)> {
    vec![
        (0.0, 0.0),
        (r, 0.0),
        (r, 0.045),
        (r * 0.93, 0.075),
        (r * 0.78, 0.10),
    ]
}

fn turned(foot_r: f32, body: &[(f32, f32)], top: &[(f32, f32)]) -> Mesh {
    let mut profile = foot(foot_r);
    profile.extend(smooth(body, 6));
    profile.extend_from_slice(top);
    lathe(&profile, TURN)
}

fn pawn() -> Mesh {
    let mut top = vec![(0.165, 0.435), (0.165, 0.465), (0.10, 0.49)];
    top.extend(arc(0.61, 0.145, -62.0, 90.0, 14));
    turned(0.29, &[(0.20, 0.115), (0.13, 0.20), (0.10, 0.32), (0.092, 0.42)], &top)
}

fn rook() -> Mesh {
    let body = turned(
        0.31,
        &[(0.215, 0.12), (0.19, 0.22), (0.175, 0.40), (0.175, 0.52)],
        &[
            (0.20, 0.55),
            (0.25, 0.575),
            (0.25, 0.70),
            (0.0, 0.70),
        ],
    );
    // The battlements: five blocks around the rim.
    let block = cuboid(0.13, 0.10, 0.085);
    let mut mesh = body;
    for i in 0..5 {
        let turn = i as f32 / 5.0 * std::f32::consts::TAU;
        mesh.add(
            &block,
            Mat4::rotation_y(turn) * Mat4::translation(vec3(0.0, 0.70, 0.205)),
        );
    }
    mesh
}

fn bishop() -> Mesh {
    let body = turned(
        0.30,
        &[(0.20, 0.115), (0.125, 0.22), (0.092, 0.38), (0.085, 0.50)],
        &[
            (0.155, 0.515),
            (0.155, 0.545),
            (0.095, 0.57),
            (0.118, 0.61),
            (0.142, 0.67),
            (0.138, 0.74),
            (0.105, 0.81),
            (0.055, 0.865),
            (0.0, 0.885),
        ],
    );
    body.with(&sphere(0.042, 20), Mat4::translation(vec3(0.0, 0.915, 0.0)))
}

fn queen() -> Mesh {
    let body = turned(
        0.32,
        &[(0.215, 0.12), (0.135, 0.25), (0.10, 0.44), (0.09, 0.60)],
        &[
            (0.165, 0.615),
            (0.165, 0.645),
            (0.105, 0.67),
            (0.11, 0.74),
            (0.15, 0.84),
            (0.195, 0.905),
            (0.165, 0.91),
            (0.10, 0.885),
            (0.0, 0.90),
        ],
    );
    let pearl = sphere(0.036, 16);
    let mut mesh = body;
    for i in 0..8 {
        let turn = i as f32 / 8.0 * std::f32::consts::TAU;
        mesh.add(
            &pearl,
            Mat4::rotation_y(turn) * Mat4::translation(vec3(0.0, 0.925, 0.18)),
        );
    }
    mesh.with(&sphere(0.055, 20), Mat4::translation(vec3(0.0, 0.95, 0.0)))
}

fn king() -> Mesh {
    let body = turned(
        0.32,
        &[(0.215, 0.12), (0.14, 0.26), (0.105, 0.46), (0.095, 0.64)],
        &[
            (0.17, 0.655),
            (0.17, 0.685),
            (0.11, 0.71),
            (0.12, 0.78),
            (0.165, 0.88),
            (0.185, 0.93),
            (0.15, 0.965),
            (0.07, 0.99),
            (0.0, 0.995),
        ],
    );
    body.with(&cuboid(0.05, 0.18, 0.05), Mat4::translation(vec3(0.0, 0.98, 0.0)))
        .with(&cuboid(0.15, 0.048, 0.05), Mat4::translation(vec3(0.0, 1.065, 0.0)))
}

fn knight() -> Mesh {
    let base = lathe(
        &[
            (0.0, 0.0),
            (0.30, 0.0),
            (0.30, 0.045),
            (0.28, 0.075),
            (0.235, 0.10),
            (0.215, 0.135),
            (0.215, 0.16),
            (0.0, 0.16),
        ],
        TURN,
    );
    // The head and neck, as drawn for the flat pieces (on a grid of 100, y downward).
    let drawn = outline(
        "M 72.5 80 C 76 58 71 33 53.5 21.5 L 50.5 10.5 L 42.5 20.5 \
         C 33.5 25 25.5 37 19.5 48 C 16 54.5 19.5 61.5 26.5 61 \
         C 31.5 60.6 34 57 38.5 54.5 C 41 53.2 44.5 52.2 47 52.6 \
         C 45.5 62 35.5 67 31 80 Z",
        10,
    );
    let k = 1.04 / 100.0;
    let head: Vec<(f32, f32)> = drawn
        .iter()
        .map(|&(x, y)| ((x - 50.0) * k, (80.0 - y) * k + 0.14))
        .collect();
    // Rounded from its side view: full at the neck, fine at the muzzle and the ear.
    let head = loft(&head, 56, 28, |width| 0.118 * (width / 0.30).clamp(0.0, 1.0).powf(0.6));
    base.with(&head, Mat4::IDENTITY)
}

/// The colours of one look of the set, sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub light_square: [f32; 3],
    pub dark_square: [f32; 3],
    pub frame: [f32; 3],
    pub white: [f32; 3],
    pub black: [f32; 3],
    /// The board is wood, with its grain; otherwise smooth.
    pub wood: bool,
}

impl Palette {
    /// The colours of the flat board: slate blue squares, ivory and ink.
    pub const SLATE: Palette = Palette {
        light_square: [0.90, 0.92, 0.94],
        dark_square: [0.47, 0.64, 0.74],
        frame: [0.16, 0.19, 0.24],
        white: [0.95, 0.92, 0.85],
        black: [0.17, 0.18, 0.22],
        wood: false,
    };

    /// Maple and walnut, boxwood and ebony.
    pub const WOOD: Palette = Palette {
        light_square: [0.88, 0.76, 0.58],
        dark_square: [0.47, 0.30, 0.19],
        frame: [0.30, 0.19, 0.12],
        white: [0.93, 0.85, 0.68],
        black: [0.15, 0.11, 0.09],
        wood: true,
    };
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// What is lit on the board.
#[derive(Clone, Debug, Default)]
pub struct Marks {
    pub last_move: Option<(Square, Square)>,
    pub chosen: Option<Square>,
    /// Squares the chosen piece may go to, and whether something is taken there.
    pub targets: Vec<(Square, bool)>,
    pub check: Option<Square>,
}

/// A piece standing somewhere: on its square, or between squares while it moves.
#[derive(Clone, Copy, Debug)]
pub struct Standing {
    pub piece: Piece,
    /// File and rank, as on the board (0 to 7), fractions while it moves.
    pub at: (f32, f32),
    /// How high it is lifted.
    pub lift: f32,
    /// How tall it stands: 1 its full height, near 0 pressed flat (the view from above).
    pub rise: f32,
}

pub struct ChessSet {
    block: MeshId,
    bar_long: MeshId,
    bar_short: MeshId,
    table: MeshId,
    dot: MeshId,
    ring: MeshId,
    pieces: [MeshId; 6],
}

/// The middle of a square on the board's plane: files run along +x, ranks toward -z.
pub fn square_centre(file: f32, rank: f32) -> Vec3 {
    vec3(file - 3.5, 0.0, 3.5 - rank)
}

/// The square under a point of the board's plane.
pub fn square_at(point: Vec3) -> Option<Square> {
    let file = (point.x + 4.0).floor();
    let rank = (4.0 - point.z).floor();
    ((0.0..8.0).contains(&file) && (0.0..8.0).contains(&rank))
        .then(|| Square::new(file as u8, rank as u8))
}

/// How far the board with its frame reaches from the middle, and the height of its tallest piece.
pub const REACH: f32 = 4.55;
pub const TALLEST: f32 = 1.15;

impl ChessSet {
    pub fn new(renderer: &mut Renderer) -> ChessSet {
        ChessSet {
            block: renderer.mesh(&cuboid(1.0, 0.3, 1.0)),
            bar_long: renderer.mesh(&cuboid(9.1, 0.34, 0.55)),
            bar_short: renderer.mesh(&cuboid(0.55, 0.34, 8.0)),
            table: renderer.mesh(&tile()),
            dot: renderer.mesh(&lathe(&[(0.0, 0.0), (0.16, 0.0), (0.16, 0.012), (0.0, 0.012)], 32)),
            ring: renderer.mesh(&lathe(
                &[(0.37, 0.0), (0.45, 0.0), (0.45, 0.012), (0.37, 0.012), (0.37, 0.0)],
                40,
            )),
            pieces: [
                renderer.mesh(&pawn()),
                renderer.mesh(&knight()),
                renderer.mesh(&bishop()),
                renderer.mesh(&rook()),
                renderer.mesh(&queen()),
                renderer.mesh(&king()),
            ],
        }
    }

    fn piece_mesh(&self, kind: PieceKind) -> MeshId {
        self.pieces[match kind {
            PieceKind::Pawn => 0,
            PieceKind::Knight => 1,
            PieceKind::Bishop => 2,
            PieceKind::Rook => 3,
            PieceKind::Queen => 4,
            PieceKind::King => 5,
        }]
    }

    /// The scene: the board, what is lit on it, and the pieces where they stand.
    pub fn scene(
        &self,
        palette: &Palette,
        standing: &[Standing],
        marks: &Marks,
        camera: Camera,
    ) -> Scene {
        let mut things = Vec::with_capacity(120);
        let board_look = if palette.wood {
            Look::Wood { shine: 0.5 }
        } else {
            Look::Solid { shine: 0.5 }
        };
        let warm = [1.0, 0.85, 0.42];
        let red = [0.93, 0.38, 0.33];
        let accent = [0.24, 0.49, 0.63];
        for sq in Square::all() {
            let mut colour = if sq.is_light() {
                palette.light_square
            } else {
                palette.dark_square
            };
            if marks.last_move.is_some_and(|(a, b)| a == sq || b == sq) {
                colour = mix(colour, warm, 0.45);
            }
            if marks.chosen == Some(sq) {
                colour = mix(colour, accent, 0.5);
            }
            if marks.check == Some(sq) {
                colour = mix(colour, red, 0.6);
            }
            let centre = square_centre(f32::from(sq.file()), f32::from(sq.rank()));
            things.push(Thing {
                mesh: self.block,
                transform: Mat4::translation(centre + vec3(0.0, -0.3, 0.0)),
                colour,
                rough: 0.55,
                look: board_look,
            });
        }
        let frame_look = if palette.wood {
            Look::Wood { shine: 0.7 }
        } else {
            Look::Solid { shine: 0.7 }
        };
        for (mesh, at) in [
            (self.bar_long, vec3(0.0, -0.3, 4.275)),
            (self.bar_long, vec3(0.0, -0.3, -4.275)),
            (self.bar_short, vec3(4.275, -0.3, 0.0)),
            (self.bar_short, vec3(-4.275, -0.3, 0.0)),
        ] {
            things.push(Thing {
                mesh,
                transform: Mat4::translation(at),
                colour: palette.frame,
                rough: 0.4,
                look: frame_look,
            });
        }
        // The table: it shows nothing but the board's shadow.
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -0.3, 0.0), 0.0, vec3(26.0, 1.0, 26.0)),
            colour: [0.0; 3],
            rough: 1.0,
            look: Look::ShadowOnly,
        });
        for &(sq, takes) in &marks.targets {
            let colour = if sq.is_light() {
                palette.light_square
            } else {
                palette.dark_square
            };
            things.push(Thing {
                mesh: if takes { self.ring } else { self.dot },
                transform: Mat4::translation(square_centre(f32::from(sq.file()), f32::from(sq.rank()))),
                colour: mix(colour, [0.08, 0.10, 0.14], 0.42),
                rough: 1.0,
                look: Look::Mark,
            });
        }
        for stand in standing {
            let (colour, rough) = match stand.piece.color {
                Color::White => (palette.white, 0.34),
                Color::Black => (palette.black, 0.26),
            };
            // Knights look across the board at the other side.
            let turn = match (stand.piece.kind, stand.piece.color) {
                (PieceKind::Knight, Color::White) => std::f32::consts::FRAC_PI_2,
                (PieceKind::Knight, Color::Black) => -std::f32::consts::FRAC_PI_2,
                _ => 0.0,
            };
            things.push(Thing {
                mesh: self.piece_mesh(stand.piece.kind),
                transform: Mat4::placed(
                    square_centre(stand.at.0, stand.at.1) + vec3(0.0, stand.lift, 0.0),
                    turn,
                    vec3(1.0, stand.rise.clamp(0.02, 1.0), 1.0),
                ),
                colour,
                rough,
                look: Look::Solid { shine: 1.0 },
            });
        }
        // The lamp stands to the viewer's left wherever the viewer stands, so shadows always
        // fall across the board and never hide behind the pieces.
        let to_light = Mat4::rotation_y(camera.yaw).transform_dir(vec3(-0.62, 0.74, 0.22));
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

    fn save(renderer: &Renderer, name: &str) {
        let (w, h, bytes) = renderer.read().unwrap();
        let size = tiny_skia::IntSize::from_wh(w, h).unwrap();
        // On a page colour, as the app shows it.
        let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
        page.fill(tiny_skia::Color::from_rgba8(0xe8, 0xeb, 0xef, 255));
        let picture = tiny_skia::Pixmap::from_vec(bytes, size).unwrap();
        page.draw_pixmap(
            0,
            0,
            picture.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/3d");
        std::fs::create_dir_all(&dir).unwrap();
        page.save_png(dir.join(format!("{name}.png"))).unwrap();
    }

    /// `cargo test -p mcp-chess set3d -- --ignored` writes target/check/3d/*.png.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = ChessSet::new(&mut renderer);
        let game = chess_core::Game::from_fen(
            "r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 7",
        )
        .unwrap();
        let standing: Vec<Standing> = game
            .position()
            .pieces()
            .map(|(sq, piece)| Standing {
                piece,
                at: (f32::from(sq.file()), f32::from(sq.rank())),
                lift: 0.0,
                rise: 1.0,
            })
            .collect();
        let marks = Marks {
            last_move: Some((Square::parse("f8").unwrap(), Square::parse("g8").unwrap())),
            chosen: Some(Square::parse("c1").unwrap()),
            targets: vec![
                (Square::parse("d2").unwrap(), false),
                (Square::parse("e3").unwrap(), false),
                (Square::parse("g5").unwrap(), false),
            ],
            check: None,
        };
        for (palette, name) in [(Palette::SLATE, "slate"), (Palette::WOOD, "wood")] {
            for (pitch, yaw, view) in [(TOP, 0.0, "top"), (ISOMETRIC, -0.62, "iso"), (0.9, 0.35, "mid")] {
                let mut camera = Camera {
                    yaw,
                    pitch,
                    target: vec3(0.0, 0.2, 0.0),
                    half_height: 5.0,
                    aspect: 1.25,
                };
                camera.fit(REACH, TALLEST, 1.06);
                let scene = set.scene(&palette, &standing, &marks, camera);
                renderer.render(1250, 1000, &scene);
                save(&renderer, &format!("{name}-{view}"));
            }
        }
    }

    #[test]
    fn squares_and_points_agree() {
        for sq in Square::all() {
            let centre = square_centre(f32::from(sq.file()), f32::from(sq.rank()));
            assert_eq!(square_at(centre), Some(sq));
        }
        assert_eq!(square_at(vec3(4.2, 0.0, 0.0)), None);
        assert_eq!(square_at(square_centre(0.0, 0.0)), Square::parse("a1"));
    }
}
