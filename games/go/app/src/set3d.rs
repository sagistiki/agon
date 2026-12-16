//! The kaya board in three dimensions: a thick golden slab with the lines and star points on
//! its face, and the stones on the points, each a flattened lens turned on a lathe (matte slate
//! black, shell white with a sheen). One unit is one line's step; the board's middle lies at
//! the world's origin, column A to the left, row 1 nearest the viewer.

use game_3d::mesh::{arc, cuboid, lathe, prism, tile};
use game_3d::{Camera, Look, Mat4, MeshId, Renderer, Scene, Thing, Vec3, vec3};
use go_core::{Point, Stone, star_points};

/// The slab's thickness, and a stone's.
const SLAB: f32 = 0.55;
const STONE_R: f32 = 0.47;
pub const STONE_H: f32 = 0.34;
pub const TALLEST: f32 = STONE_H;
const LINE_H: f32 = 0.004;

/// Look A's colours in sRGB, 0 to 1.
const KAYA: [f32; 3] = [0.863, 0.702, 0.416];
const INK: [f32; 3] = [0.231, 0.165, 0.090];
const SLATE: [f32; 3] = [0.105, 0.113, 0.125];
const SHELL: [f32; 3] = [0.957, 0.937, 0.894];

/// A point of the board at a height, for a board of `n`.
pub fn world(n: u8, p: Point, h: f32) -> Vec3 {
    let half = (f32::from(n) - 1.0) / 2.0;
    vec3(f32::from(p.col) - half, h, half - f32::from(p.row))
}

/// The point under a world point, within half a step.
pub fn point_under(n: u8, at: Vec3) -> Option<Point> {
    let half = (f32::from(n) - 1.0) / 2.0;
    let col = (at.x + half).round();
    let row = (half - at.z).round();
    let size = f32::from(n);
    ((0.0..size).contains(&col) && (0.0..size).contains(&row)).then(|| Point { col: col as u8, row: row as u8 })
}

/// How far the set reaches from its middle, for fitting the camera.
pub fn reach(n: u8) -> f32 {
    (f32::from(n) + 1.0) / 2.0
}

/// A stone to show: where, whose, how faded toward the board (0 none, dead stones about two
/// thirds), and how high above its point it still is.
#[derive(Clone, Copy, Debug)]
pub struct PlacedStone {
    pub at: Point,
    pub colour: Stone,
    pub fade: f32,
    pub lift: f32,
}

/// The meshes of the set, made once for a renderer.
pub struct GoSet {
    /// One slab for each size: 9, 13, 19.
    slabs: [MeshId; 3],
    line: MeshId,
    star: MeshId,
    stone: MeshId,
    table: MeshId,
}

/// A square with round corners as an outline, centred on the origin.
fn rounded(side: f32, r: f32) -> Vec<(f32, f32)> {
    let mut points = Vec::new();
    let h = side / 2.0 - r;
    for (cx, cz, from) in [(h, -h, -90.0f32), (h, h, 0.0), (-h, h, 90.0), (-h, -h, 180.0)] {
        for k in 0..=6 {
            let a = (from + 15.0 * k as f32).to_radians();
            points.push((cx + r * a.cos(), cz + r * a.sin()));
        }
    }
    points
}

fn slab_index(n: u8) -> usize {
    match n {
        9 => 0,
        13 => 1,
        _ => 2,
    }
}

impl GoSet {
    pub fn new(renderer: &mut Renderer) -> GoSet {
        let slabs = [9u8, 13, 19].map(|n| renderer.mesh(&prism(&rounded(f32::from(n) + 1.0, 0.12), SLAB)));
        // A Go stone: a flattened lens with a rounded rim.
        let profile: Vec<(f32, f32)> = arc(0.0, 1.0, -90.0, 90.0, 16).into_iter().map(|(r, y)| (r * STONE_R, (y + 1.0) * STONE_H / 2.0)).collect();
        GoSet {
            slabs,
            line: renderer.mesh(&cuboid(1.0, 1.0, 1.0)),
            star: renderer.mesh(&lathe(&[(0.0, 0.0), (0.11, 0.0), (0.11, LINE_H * 1.5), (0.0, LINE_H * 1.5)], 20)),
            stone: renderer.mesh(&lathe(&profile, 32)),
            table: renderer.mesh(&tile()),
        }
    }

    /// The board of `n` lines with `stones` on it, seen by `camera`.
    pub fn scene(&self, n: u8, stones: &[PlacedStone], camera: Camera) -> Scene {
        let mut things = vec![Thing {
            mesh: self.slabs[slab_index(n)],
            transform: Mat4::translation(vec3(0.0, -SLAB, 0.0)),
            colour: KAYA,
            rough: 0.55,
            look: Look::Wood { shine: 0.35 },
        }];
        let span = f32::from(n) - 1.0;
        for i in 0..n {
            let edge = i == 0 || i == n - 1;
            let width = if edge { 0.055 } else { 0.032 };
            let x = f32::from(i) - span / 2.0;
            things.push(Thing {
                mesh: self.line,
                transform: Mat4::placed(vec3(x, 0.0, 0.0), 0.0, vec3(width, LINE_H, span + width)),
                colour: INK,
                rough: 1.0,
                look: Look::Mark,
            });
            things.push(Thing {
                mesh: self.line,
                transform: Mat4::placed(vec3(0.0, 0.0, x), 0.0, vec3(span + width, LINE_H, width)),
                colour: INK,
                rough: 1.0,
                look: Look::Mark,
            });
        }
        for p in star_points(n) {
            things.push(Thing { mesh: self.star, transform: Mat4::translation(world(n, p, 0.0)), colour: INK, rough: 1.0, look: Look::Mark });
        }
        for s in stones {
            let (base, rough, shine) = match s.colour {
                Stone::Black => (SLATE, 0.62, 0.25),
                Stone::White => (SHELL, 0.32, 0.6),
            };
            let f = s.fade.clamp(0.0, 1.0);
            let colour = [0, 1, 2].map(|i| base[i] + (KAYA[i] - base[i]) * f);
            things.push(Thing { mesh: self.stone, transform: Mat4::translation(world(n, s.at, s.lift)), colour, rough, look: Look::Solid { shine } });
        }
        things.push(Thing {
            mesh: self.table,
            transform: Mat4::placed(vec3(0.0, -SLAB, 0.0), 0.0, vec3(80.0, 1.0, 80.0)),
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

    #[test]
    fn world_and_back() {
        for (c, r) in [(0u8, 0u8), (18, 18), (3, 15), (9, 9)] {
            let p = Point { col: c, row: r };
            assert_eq!(point_under(19, world(19, p, 0.0) + vec3(0.3, 0.0, -0.3)), Some(p));
        }
        assert_eq!(point_under(9, vec3(5.0, 0.0, 0.0)), None);
    }

    /// A mid-game rendered from an angle into target/check/go-3d/ltr.png (skipped without a GPU).
    #[test]
    fn looks() {
        let Some((device, queue)) = game_3d::headless() else {
            eprintln!("no GPU here");
            return;
        };
        let mut renderer = Renderer::new(&device, &queue);
        let set = GoSet::new(&mut renderer);
        let n = 13u8;
        let at = |t: &str| Point::parse(t, n).unwrap();
        let mut stones = Vec::new();
        for (t, colour) in [("D4", Stone::Black), ("K10", Stone::White), ("D10", Stone::Black), ("K4", Stone::White), ("G7", Stone::Black), ("F6", Stone::White), ("E4", Stone::Black)] {
            stones.push(PlacedStone { at: at(t), colour, fade: 0.0, lift: 0.0 });
        }
        stones.push(PlacedStone { at: at("L11"), colour: Stone::Black, fade: 0.62, lift: 0.0 });
        let (w, h) = (1200u32, 800u32);
        let mut camera = Camera { yaw: -0.3, pitch: 0.85, target: vec3(0.0, 0.0, 0.0), half_height: 3.0, aspect: w as f32 / h as f32 };
        camera.fit_box(reach(n), TALLEST, reach(n), 1.05);
        let scene = set.scene(n, &stones, camera);
        renderer.render(w, h, &scene);
        let (w, h, bytes) = renderer.read().unwrap();
        let mut page = tiny_skia::Pixmap::new(w, h).unwrap();
        page.fill(tiny_skia::Color::from_rgba8(0x0f, 0x13, 0x16, 255));
        let picture = tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        page.draw_pixmap(0, 0, picture.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/go-3d");
        std::fs::create_dir_all(&dir).unwrap();
        page.save_png(dir.join("ltr.png")).unwrap();
        assert!(picture.pixels().iter().any(|p| p.alpha() > 0));
    }
}
