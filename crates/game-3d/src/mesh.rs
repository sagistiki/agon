//! Shapes made in code: turned on a lathe (most game pieces), boxes, and flat outlines given
//! a thickness (a knight's head).

use bytemuck::{Pod, Zeroable};

use crate::math::{Mat4, Vec3, vec3};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    fn push(&mut self, position: Vec3, normal: Vec3) -> u32 {
        self.vertices.push(Vertex {
            position: position.array(),
            normal: normal.normalized().array(),
        });
        self.vertices.len() as u32 - 1
    }

    /// Adds another mesh, moved by `transform` (turns and even sizes only: normals follow).
    pub fn add(&mut self, other: &Mesh, transform: Mat4) -> &mut Self {
        let base = self.vertices.len() as u32;
        for v in &other.vertices {
            let p = transform.transform_point(vec3(v.position[0], v.position[1], v.position[2]));
            let n = transform.transform_dir(vec3(v.normal[0], v.normal[1], v.normal[2]));
            self.vertices.push(Vertex {
                position: p.array(),
                normal: n.normalized().array(),
            });
        }
        self.indices.extend(other.indices.iter().map(|i| i + base));
        self
    }

    pub fn with(mut self, other: &Mesh, transform: Mat4) -> Mesh {
        self.add(other, transform);
        self
    }

    /// Recomputes every normal from the faces around its point: a smooth skin over the mesh.
    pub fn smoothed(mut self) -> Mesh {
        let mut sums = vec![Vec3::ZERO; self.vertices.len()];
        for t in self.indices.chunks_exact(3) {
            let p = |i: u32| {
                let v = self.vertices[i as usize].position;
                vec3(v[0], v[1], v[2])
            };
            let face = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
            for &i in t {
                sums[i as usize] = sums[i as usize] + face;
            }
        }
        for (v, sum) in self.vertices.iter_mut().zip(sums) {
            v.normal = sum.normalized().array();
        }
        self
    }

    /// The highest point.
    pub fn height(&self) -> f32 {
        self.vertices.iter().map(|v| v.position[1]).fold(0.0, f32::max)
    }
}

/// Passes a smooth curve through points (Catmull-Rom), `steps` pieces between each two.
pub fn smooth(points: &[(f32, f32)], steps: usize) -> Vec<(f32, f32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let mut out = Vec::with_capacity(points.len() * steps);
    for i in 0..points.len() as isize - 1 {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (3.0 * b - a - 3.0 * c + d) * t3)
            };
            out.push((f(p0.0, p1.0, p2.0, p3.0).max(0.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// Part of a circle as profile points: centre height `cy`, radius `r`, from angle `from`
/// to `to` in degrees (0 is the widest point, 90 the top).
pub fn arc(cy: f32, r: f32, from: f32, to: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|i| {
            let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
            ((r * a.cos()).max(0.0), cy + r * a.sin())
        })
        .collect()
}

/// Turns a profile about the upright axis. The profile is (radius, height) from the bottom
/// up; where it bends sharply (more than about 35 degrees) the edge stays crisp, elsewhere
/// the surface is smooth.
pub fn lathe(profile: &[(f32, f32)], segments: usize) -> Mesh {
    let mut mesh = Mesh::default();
    if profile.len() < 2 {
        return mesh;
    }
    // The outward direction of each stretch of the profile, in (radius, height).
    let face = |a: (f32, f32), b: (f32, f32)| {
        let (dr, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dr * dr + dy * dy).sqrt().max(1e-9);
        (dy / len, -dr / len)
    };
    // Rings: each profile point once, or twice where the surface creases.
    let mut rings: Vec<((f32, f32), (f32, f32))> = Vec::new();
    let mut joins: Vec<(usize, usize)> = Vec::new();
    let mut last_ring = 0usize;
    for i in 0..profile.len() {
        let before = (i > 0).then(|| face(profile[i - 1], profile[i]));
        let after = (i + 1 < profile.len()).then(|| face(profile[i], profile[i + 1]));
        match (before, after) {
            (Some(b), Some(a)) => {
                let cos = b.0 * a.0 + b.1 * a.1;
                if cos < 0.82 {
                    rings.push((profile[i], b));
                    joins.push((last_ring, rings.len() - 1));
                    rings.push((profile[i], a));
                    last_ring = rings.len() - 1;
                } else {
                    rings.push((profile[i], (b.0 + a.0, b.1 + a.1)));
                    joins.push((last_ring, rings.len() - 1));
                    last_ring = rings.len() - 1;
                }
            }
            (None, Some(a)) => {
                rings.push((profile[i], a));
                last_ring = rings.len() - 1;
            }
            (Some(b), None) => {
                rings.push((profile[i], b));
                joins.push((last_ring, rings.len() - 1));
            }
            (None, None) => {}
        }
    }
    let per_ring = segments as u32 + 1;
    for ((r, y), (nr, ny)) in &rings {
        for s in 0..=segments {
            let a = s as f32 / segments as f32 * std::f32::consts::TAU;
            let (sin, cos) = a.sin_cos();
            // On the axis the normal points straight up or down.
            let normal = if *r < 1e-6 && nr.abs() < 0.5 {
                vec3(0.0, *ny, 0.0)
            } else {
                vec3(nr * cos, *ny, nr * sin)
            };
            mesh.push(vec3(r * cos, *y, r * sin), normal);
        }
    }
    for (low, high) in joins {
        let (a, b) = (low as u32 * per_ring, high as u32 * per_ring);
        for s in 0..segments as u32 {
            mesh.indices
                .extend([a + s, b + s, b + s + 1, a + s, b + s + 1, a + s + 1]);
        }
    }
    mesh
}

/// A ball.
pub fn sphere(radius: f32, segments: usize) -> Mesh {
    lathe(&arc(0.0, radius, -90.0, 90.0, segments / 2), segments)
}

/// A box around the origin's upright axis, standing on the ground: `w` wide (x), `h` high
/// (y), `d` deep (z).
pub fn cuboid(w: f32, h: f32, d: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let (x, z) = (w / 2.0, d / 2.0);
    let faces: [(Vec3, [Vec3; 4]); 6] = [
        (vec3(0.0, 1.0, 0.0), [vec3(-x, h, z), vec3(x, h, z), vec3(x, h, -z), vec3(-x, h, -z)]),
        (vec3(0.0, -1.0, 0.0), [vec3(-x, 0.0, -z), vec3(x, 0.0, -z), vec3(x, 0.0, z), vec3(-x, 0.0, z)]),
        (vec3(0.0, 0.0, 1.0), [vec3(-x, 0.0, z), vec3(x, 0.0, z), vec3(x, h, z), vec3(-x, h, z)]),
        (vec3(0.0, 0.0, -1.0), [vec3(x, 0.0, -z), vec3(-x, 0.0, -z), vec3(-x, h, -z), vec3(x, h, -z)]),
        (vec3(1.0, 0.0, 0.0), [vec3(x, 0.0, z), vec3(x, 0.0, -z), vec3(x, h, -z), vec3(x, h, z)]),
        (vec3(-1.0, 0.0, 0.0), [vec3(-x, 0.0, -z), vec3(-x, 0.0, z), vec3(-x, h, z), vec3(-x, h, -z)]),
    ];
    for (normal, corners) in faces {
        let base = mesh.vertices.len() as u32;
        for corner in corners {
            mesh.push(corner, normal);
        }
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    mesh
}

/// A flat square on the ground, one unit wide, facing up.
pub fn tile() -> Mesh {
    let mut mesh = Mesh::default();
    for (x, z) in [(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)] {
        mesh.push(vec3(x, 0.0, z), Vec3::UP);
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    mesh
}

/// A path written like an SVG `d` (absolute M, L, C, Q, Z), as the points along it.
pub fn outline(d: &str, steps: usize) -> Vec<(f32, f32)> {
    let numbers = |text: &str| -> Vec<f32> {
        text.split(|c: char| c.is_whitespace() || c == ',')
            .filter_map(|t| t.parse().ok())
            .collect()
    };
    let mut points: Vec<(f32, f32)> = Vec::new();
    let mut rest = d.trim();
    while let Some(command) = rest.chars().next() {
        let end = rest[1..]
            .find(|c: char| c.is_ascii_alphabetic())
            .map_or(rest.len(), |i| i + 1);
        let n = numbers(&rest[1..end]);
        let last = points.last().copied().unwrap_or((0.0, 0.0));
        match command {
            'M' | 'L' => points.extend(n.chunks_exact(2).map(|p| (p[0], p[1]))),
            'Q' => {
                let mut from = last;
                for q in n.chunks_exact(4) {
                    for s in 1..=steps {
                        let t = s as f32 / steps as f32;
                        let u = 1.0 - t;
                        points.push((
                            u * u * from.0 + 2.0 * u * t * q[0] + t * t * q[2],
                            u * u * from.1 + 2.0 * u * t * q[1] + t * t * q[3],
                        ));
                    }
                    from = (q[2], q[3]);
                }
            }
            'C' => {
                let mut from = last;
                for c in n.chunks_exact(6) {
                    for s in 1..=steps {
                        let t = s as f32 / steps as f32;
                        let u = 1.0 - t;
                        let f = |a: f32, b: f32, c2: f32, e: f32| {
                            u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c2 + t * t * t * e
                        };
                        points.push((f(from.0, c[0], c[2], c[4]), f(from.1, c[1], c[3], c[5])));
                    }
                    from = (c[4], c[5]);
                }
            }
            _ => {}
        }
        rest = &rest[end..];
    }
    points
}

/// A rounded body grown from a flat outline (x to the right, y up): at every height the
/// outline's width becomes an oval, as deep as `depth(width)` says. A horse's head from
/// its side view, a ship's hull from its plan.
pub fn loft(points: &[(f32, f32)], levels: usize, around: usize, depth: impl Fn(f32) -> f32) -> Mesh {
    let mut mesh = Mesh::default();
    let (low, high) = points
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    if points.len() < 3 || high <= low {
        return mesh;
    }
    // The outline's reach to the left and right at a height.
    let span = |y: f32| -> Option<(f32, f32)> {
        let n = points.len();
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        for i in 0..n {
            let (a, b) = (points[i], points[(i + 1) % n]);
            if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                let x = a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1);
                x0 = x0.min(x);
                x1 = x1.max(x);
            }
        }
        (x1 > x0).then_some((x0, x1))
    };
    let mut rings: Vec<u32> = Vec::new();
    let mut ends: Vec<(f32, f32)> = Vec::new();
    for level in 0..=levels {
        // A hair inside the ends, where the outline still has a width.
        let t = (level as f32 / levels as f32).clamp(0.004, 0.996);
        let y = low + (high - low) * t;
        let Some((x0, x1)) = span(y) else { continue };
        let (centre, half) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
        let deep = depth(x1 - x0);
        rings.push(mesh.vertices.len() as u32);
        ends.push((centre, y));
        for s in 0..around {
            let a = s as f32 / around as f32 * std::f32::consts::TAU;
            mesh.push(vec3(centre + half * a.cos(), y, deep * a.sin()), Vec3::UP);
        }
    }
    let around = around as u32;
    for pair in rings.windows(2) {
        for s in 0..around {
            let t = (s + 1) % around;
            mesh.indices.extend([
                pair[0] + s, pair[1] + s, pair[1] + t,
                pair[0] + s, pair[1] + t, pair[0] + t,
            ]);
        }
    }
    // Close the bottom and the top.
    for (ring, (centre, y), up) in [
        (rings.first(), ends.first(), false),
        (rings.last(), ends.last(), true),
    ]
    .into_iter()
    .filter_map(|(r, e, up)| Some((*r?, *e?, up)))
    {
        let middle = mesh.push(vec3(centre, y, 0.0), Vec3::UP);
        for s in 0..around {
            let t = (s + 1) % around;
            if up {
                mesh.indices.extend([middle, ring + t, ring + s]);
            } else {
                mesh.indices.extend([middle, ring + s, ring + t]);
            }
        }
    }
    mesh.smoothed()
}

fn signed_area(points: &[(f32, f32)]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f32>()
        / 2.0
}

/// Cuts a simple outline (counter-clockwise) into triangles, ear by ear.
fn triangulate(points: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let inside = |p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
    };
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut out = Vec::new();
    let mut guard = 0;
    while left.len() > 3 && guard < 10_000 {
        guard += 1;
        let n = left.len();
        let mut cut = None;
        for i in 0..n {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            if cross(points[a], points[b], points[c]) <= 1e-9 {
                continue;
            }
            let empty = left
                .iter()
                .all(|&p| p == a || p == b || p == c || !inside(points[p], points[a], points[b], points[c]));
            if empty {
                cut = Some((i, [a, b, c]));
                break;
            }
        }
        match cut {
            Some((i, triangle)) => {
                out.push(triangle);
                left.remove(i);
            }
            // A crooked outline: give up on the ears and fan what is left.
            None => break,
        }
    }
    for i in 1..left.len().saturating_sub(1) {
        out.push([left[0], left[i], left[i + 1]]);
    }
    out
}

/// Gives a flat outline (x to the right, y up) a thickness along z, centred on z = 0.
/// Round turns of the outline stay smooth along the rim, corners stay crisp.
pub fn extrude(points: &[(f32, f32)], depth: f32) -> Mesh {
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(points.len());
    for &p in points {
        if pts
            .last()
            .is_none_or(|q: &(f32, f32)| (q.0 - p.0).abs() + (q.1 - p.1).abs() > 1e-4)
        {
            pts.push(p);
        }
    }
    if pts.len() > 1 && (pts[0].0 - pts[pts.len() - 1].0).abs() + (pts[0].1 - pts[pts.len() - 1].1).abs() < 1e-4 {
        pts.pop();
    }
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let mut mesh = Mesh::default();
    let n = pts.len();
    if n < 3 {
        return mesh;
    }
    let z = depth / 2.0;
    // The two faces.
    let front: Vec<u32> = pts.iter().map(|p| mesh.push(vec3(p.0, p.1, z), vec3(0.0, 0.0, 1.0))).collect();
    let back: Vec<u32> = pts.iter().map(|p| mesh.push(vec3(p.0, p.1, -z), vec3(0.0, 0.0, -1.0))).collect();
    for [a, b, c] in triangulate(&pts) {
        mesh.indices.extend([front[a], front[b], front[c]]);
        mesh.indices.extend([back[a], back[c], back[b]]);
    }
    // The rim.
    let edge_normal = |i: usize| {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        (dy / len, -dx / len)
    };
    for i in 0..n {
        let j = (i + 1) % n;
        let here = edge_normal(i);
        let before = edge_normal((i + n - 1) % n);
        let after = edge_normal(j);
        let blend = |a: (f32, f32), b: (f32, f32)| {
            if a.0 * b.0 + a.1 * b.1 > 0.8 { (a.0 + b.0, a.1 + b.1) } else { a }
        };
        let (n0, n1) = (blend(here, before), blend(here, after));
        let v0 = mesh.push(vec3(pts[i].0, pts[i].1, z), vec3(n0.0, n0.1, 0.0));
        let v1 = mesh.push(vec3(pts[j].0, pts[j].1, z), vec3(n1.0, n1.1, 0.0));
        let v2 = mesh.push(vec3(pts[j].0, pts[j].1, -z), vec3(n1.0, n1.1, 0.0));
        let v3 = mesh.push(vec3(pts[i].0, pts[i].1, -z), vec3(n0.0, n0.1, 0.0));
        mesh.indices.extend([v0, v2, v1, v0, v3, v2]);
    }
    mesh
}

/// A flat shape lying on the ground, given a height: its outline is (x, z) seen from
/// above, and it stands from the ground up to `height`. A board's point, an inlay.
pub fn prism(points: &[(f32, f32)], height: f32) -> Mesh {
    // Stood up from the outline given a thickness: what was up becomes away, what was
    // toward the viewer becomes up.
    let upright = extrude(points, height);
    let lay = Mat4([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, -1.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, height / 2.0, 0.0, 1.0],
    ]);
    Mesh::default().with(&upright, lay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prism_lies_on_the_ground() {
        let p = prism(&[(-1.0, 0.0), (1.0, 0.0), (0.0, 3.0)], 0.2);
        let (mut low, mut high, mut far) = (f32::MAX, f32::MIN, f32::MAX);
        for v in &p.vertices {
            low = low.min(v.position[1]);
            high = high.max(v.position[1]);
            far = far.min(v.position[2]);
        }
        assert!(low.abs() < 1e-5 && (high - 0.2).abs() < 1e-5);
        // The outline's second number runs away from the viewer (toward -z).
        assert!((far + 3.0).abs() < 1e-5);
    }

    #[test]
    fn a_lathe_closes_and_its_normals_point_out() {
        let ball = sphere(1.0, 24);
        assert!(!ball.indices.is_empty());
        for v in &ball.vertices {
            let p = vec3(v.position[0], v.position[1], v.position[2]);
            let n = vec3(v.normal[0], v.normal[1], v.normal[2]);
            assert!((p.length() - 1.0).abs() < 1e-4);
            assert!(p.dot(n) > 0.9, "{p:?} {n:?}");
        }
        assert!((ball.height() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn an_outline_becomes_triangles_that_cover_it() {
        // An L: concave, six corners.
        let l = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)];
        let triangles = triangulate(&l);
        assert_eq!(triangles.len(), 4);
        let area: f32 = triangles
            .iter()
            .map(|t| signed_area(&[l[t[0]], l[t[1]], l[t[2]]]))
            .sum();
        assert!((area - 3.0).abs() < 1e-5);
        let solid = extrude(&l, 0.5);
        assert_eq!(solid.indices.len(), (4 * 2 + 6 * 2) * 3);
        let curve = outline("M 0 0 C 0 1 1 1 1 0 Z", 8);
        assert_eq!(curve.len(), 9);
        assert_eq!(curve[8], (1.0, 0.0));
    }
}
