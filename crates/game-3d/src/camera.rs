//! The camera over a board: no perspective, looking at the board's middle from a height
//! (`pitch`) and a side (`yaw`). Straight down it is the top view; tilted to about 35 degrees
//! it is the isometric view; turning `yaw` walks around the board.

use crate::math::{Mat4, Vec3, vec3};

/// Straight down.
pub const TOP: f32 = std::f32::consts::FRAC_PI_2;
/// The isometric tilt: the angle whose tangent is 1/sqrt(2).
pub const ISOMETRIC: f32 = 0.615_479_7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Which side the viewer stands on: 0 looks from +z (the near edge), turning counter-clockwise.
    pub yaw: f32,
    /// The height of the view: `TOP` straight down, `ISOMETRIC` for the tilted view.
    pub pitch: f32,
    pub target: Vec3,
    /// Half of what the view shows from top to bottom, in the board's units.
    pub half_height: f32,
    /// Width over height of the picture.
    pub aspect: f32,
}

impl Camera {
    /// From the viewer toward the board.
    pub fn forward(&self) -> Vec3 {
        let (sp, cp) = self.pitch.sin_cos();
        let (sy, cy) = self.yaw.sin_cos();
        -vec3(cp * sy, sp, cp * cy)
    }

    pub fn right(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        vec3(cy, 0.0, -sy)
    }

    /// Up on the screen: away from the viewer when looking straight down.
    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward())
    }

    fn eye(&self) -> Vec3 {
        self.target - self.forward() * 40.0
    }

    pub fn view_projection(&self) -> Mat4 {
        let view = Mat4::view(self.eye(), self.right(), self.up(), -self.forward());
        Mat4::orthographic(self.half_height * self.aspect, self.half_height, 1.0, 90.0) * view
    }

    /// Sets `half_height` so a box around the board (`reach` to each side, `height` tall)
    /// fits the picture with a margin.
    pub fn fit(&mut self, reach: f32, height: f32, margin: f32) {
        let (right, up) = (self.right(), self.up());
        let mut half_w = 0.0f32;
        let mut half_h = 0.0f32;
        for x in [-reach, reach] {
            for y in [0.0, height] {
                for z in [-reach, reach] {
                    let p = vec3(x, y, z) - self.target;
                    half_w = half_w.max(p.dot(right).abs());
                    half_h = half_h.max(p.dot(up).abs());
                }
            }
        }
        self.half_height = half_h.max(half_w / self.aspect.max(0.01)) * margin;
    }

    /// As `fit`, for a board that is not square: `reach_x` to the sides, `reach_z` near and far.
    pub fn fit_box(&mut self, reach_x: f32, height: f32, reach_z: f32, margin: f32) {
        let (right, up) = (self.right(), self.up());
        let mut half_w = 0.0f32;
        let mut half_h = 0.0f32;
        for x in [-reach_x, reach_x] {
            for y in [0.0, height] {
                for z in [-reach_z, reach_z] {
                    let p = vec3(x, y, z) - self.target;
                    half_w = half_w.max(p.dot(right).abs());
                    half_h = half_h.max(p.dot(up).abs());
                }
            }
        }
        self.half_height = half_h.max(half_w / self.aspect.max(0.01)) * margin;
    }

    /// Where a point of the world lands on the picture: x and y from 0 to 1, y downward.
    pub fn project(&self, p: Vec3) -> (f32, f32) {
        let d = p - self.target;
        let x = d.dot(self.right()) / (self.half_height * self.aspect);
        let y = d.dot(self.up()) / self.half_height;
        (0.5 + 0.5 * x, 0.5 - 0.5 * y)
    }

    /// The point of the level plane at `height` under a place on the picture (x and y from
    /// 0 to 1, y downward). `None` when the view runs along the plane.
    pub fn pick(&self, x: f32, y: f32, height: f32) -> Option<Vec3> {
        let origin = self.eye()
            + self.right() * ((x * 2.0 - 1.0) * self.half_height * self.aspect)
            + self.up() * ((1.0 - y * 2.0) * self.half_height);
        let forward = self.forward();
        if forward.y.abs() < 1e-5 {
            return None;
        }
        let t = (height - origin.y) / forward.y;
        (t > 0.0).then(|| origin + forward * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(pitch: f32, yaw: f32) -> Camera {
        let mut camera = Camera {
            yaw,
            pitch,
            target: Vec3::ZERO,
            half_height: 5.0,
            aspect: 1.0,
        };
        camera.fit(4.5, 1.2, 1.05);
        camera
    }

    #[test]
    fn from_above_the_near_edge_is_at_the_bottom() {
        let top = camera(TOP, 0.0);
        let (x, y) = top.project(vec3(3.5, 0.0, 3.5));
        assert!(x > 0.8 && y > 0.8, "{x} {y}");
        // Picking is projecting backward.
        let back = top.pick(x, y, 0.0).unwrap();
        assert!((back - vec3(3.5, 0.0, 3.5)).length() < 1e-3);
    }

    #[test]
    fn tilted_and_turned_it_still_picks_what_it_shows() {
        for yaw in [0.0, 0.7, 2.4, -1.1] {
            let iso = camera(ISOMETRIC, yaw);
            for p in [vec3(-3.5, 0.0, 2.5), vec3(0.5, 0.0, -1.5), vec3(3.5, 0.0, 3.5)] {
                let (x, y) = iso.project(p);
                assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y), "{p:?} fits");
                assert!((iso.pick(x, y, 0.0).unwrap() - p).length() < 1e-3);
            }
        }
    }
}
