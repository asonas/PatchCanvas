use super::{
    palette::{INK, Ramp},
    screen::Screen,
};
use std::f64::consts::TAU;

type Point = [f64; 3];
#[derive(Clone, Debug)]
struct Face {
    points: Vec<Point>,
    ramp: Ramp,
    lift: f64,
}
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    faces: Vec<Face>,
}
impl Mesh {
    pub(super) fn face(
        &mut self,
        points: impl Into<Vec<Point>>,
        ramp: Ramp,
        lift: f64,
    ) -> &mut Self {
        self.faces.push(Face {
            points: points.into(),
            ramp,
            lift,
        });
        self
    }
    pub(super) fn add(&mut self, other: Mesh) -> &mut Self {
        self.faces.extend(other.faces);
        self
    }
    fn map(mut self, f: impl Fn(Point) -> Point) -> Self {
        for face in &mut self.faces {
            for p in &mut face.points {
                *p = f(*p);
            }
        }
        self
    }
    pub(super) fn moved(self, x: f64, y: f64, z: f64) -> Self {
        self.map(|p| [p[0] + x, p[1] + y, p[2] + z])
    }
    pub(super) fn scaled(self, x: f64, y: f64, z: f64) -> Self {
        self.map(|p| [p[0] * x, p[1] * y, p[2] * z])
    }
    pub(super) fn turned(self, yaw: f64, pitch: f64, roll: f64) -> Self {
        let (cr, sr, cp, sp, cy, sy) = (
            roll.cos(),
            roll.sin(),
            pitch.cos(),
            pitch.sin(),
            yaw.cos(),
            yaw.sin(),
        );
        self.map(|[x, y, z]| {
            let (x, y) = (x * cr - y * sr, x * sr + y * cr);
            let (y, z) = (y * cp - z * sp, y * sp + z * cp);
            [x * cy + z * sy, y, -x * sy + z * cy]
        })
    }
    /// A local depth surface, padded by one dot for the silhouette.
    pub fn draw(&self, screen: &mut Screen, cx: f64, cy: f64, unit: f64, yaw: f64, pitch: f64) {
        let (cw, sw, cp, sp) = (yaw.cos(), yaw.sin(), pitch.cos(), pitch.sin());
        let transform = |p: Point| {
            let x = p[0] * cw + p[2] * sw;
            let z = -p[0] * sw + p[2] * cw;
            [
                cx + x * unit,
                cy - (p[1] * cp - z * sp) * unit,
                z * cp + p[1] * sp,
            ]
        };
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for face in &self.faces {
            for &p in &face.points {
                let q = transform(p);
                for i in 0..2 {
                    min[i] = min[i].min(q[i]);
                    max[i] = max[i].max(q[i]);
                }
            }
        }
        let xa = (min[0].floor() as i32).saturating_sub(1).clamp(0, screen.w);
        let ya = (min[1].floor() as i32).saturating_sub(1).clamp(0, screen.h);
        let xb = (max[0].ceil() as i32).saturating_add(2).clamp(0, screen.w);
        let yb = (max[1].ceil() as i32).saturating_add(2).clamp(0, screen.h);
        if xa >= xb || ya >= yb {
            return;
        }
        let width = (xb - xa) as usize;
        let len = width * (yb - ya) as usize;
        let mut depth = vec![-1e9; len];
        let mut mask = vec![false; len];
        let light = [-0.42_f64, 0.78, 0.5];
        let norm = (light[0] * light[0] + light[1] * light[1] + light[2] * light[2]).sqrt();
        let light = light.map(|x| x / norm);
        for face in &self.faces {
            let pts: Vec<_> = face
                .points
                .iter()
                .map(|p| [p[0] * cw + p[2] * sw, p[1], -p[0] * sw + p[2] * cw])
                .collect();
            let mut normal = [0.0; 3];
            let n = pts.len();
            if n < 3 {
                continue;
            }
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n];
                normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
                normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
                normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
            }
            let ln = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            if ln < 1e-12 {
                continue;
            }
            let [nx, ny, nz] = normal.map(|v| v / ln);
            if nz * cp + ny * sp <= 1e-4 {
                continue;
            }
            let brightness =
                0.24 + 0.78 * (nx * light[0] + ny * light[1] + nz * light[2]).max(0.0) + face.lift;
            let v = brightness.clamp(0.0, 0.999) * 5.0;
            let lo = v as u8;
            let frac = v - lo as f64;
            let projected: Vec<_> = face.points.iter().copied().map(transform).collect();
            for k in 1..n - 1 {
                let [ax, ay, az] = projected[0];
                let [bx, by, bz] = projected[k];
                let [dx, dy, dz] = projected[k + 1];
                let area = (bx - ax) * (dy - ay) - (by - ay) * (dx - ax);
                if area.abs() < 1e-9 {
                    continue;
                }
                let x0 = (ax.min(bx).min(dx).floor() as i32).max(xa);
                let x1 = (ax.max(bx).max(dx).ceil() as i32 + 1).min(xb);
                let y0 = (ay.min(by).min(dy).floor() as i32).max(ya);
                let y1 = (ay.max(by).max(dy).ceil() as i32 + 1).min(yb);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let gx = x as f64 + 0.5;
                        let gy = y as f64 + 0.5;
                        let w1 = ((gx - ax) * (dy - ay) - (gy - ay) * (dx - ax)) / area;
                        let w2 = ((bx - ax) * (gy - ay) - (by - ay) * (gx - ax)) / area;
                        let w0 = 1.0 - w1 - w2;
                        if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                            continue;
                        }
                        let zz = w0 * az + w1 * bz + w2 * dz;
                        let at = (y - ya) as usize * width + (x - xa) as usize;
                        if zz <= depth[at] + 1e-6 {
                            continue;
                        }
                        depth[at] = zz;
                        mask[at] = true;
                        let up = frac > 0.7 || (frac >= 0.3 && (x + y).rem_euclid(2) == 0);
                        screen.dot(x, y, face.ramp.shade(lo + u8::from(up)));
                    }
                }
            }
        }
        for y in ya..yb {
            for x in xa..xb {
                let at = (y - ya) as usize * width + (x - xa) as usize;
                if !mask[at]
                    && ((x > xa && mask[at - 1])
                        || (x + 1 < xb && mask[at + 1])
                        || (y > ya && mask[at - width])
                        || (y + 1 < yb && mask[at + width]))
                {
                    screen.dot(x, y, INK);
                }
            }
        }
    }
}
pub(super) fn prism(
    poly: &[[f64; 2]],
    y0: f64,
    y1: f64,
    ramp: Ramp,
    top: Option<Ramp>,
    lift: f64,
) -> Mesh {
    let mut m = Mesh::default();
    let n = poly.len();
    m.face(
        poly.iter().map(|p| [p[0], y1, p[1]]).collect::<Vec<_>>(),
        top.unwrap_or(ramp),
        lift,
    );
    m.face(
        poly.iter()
            .rev()
            .map(|p| [p[0], y0, p[1]])
            .collect::<Vec<_>>(),
        ramp,
        lift,
    );
    for i in 0..n {
        let [xa, za] = poly[i];
        let [xb, zb] = poly[(i + 1) % n];
        m.face(
            vec![[xa, y0, za], [xb, y0, zb], [xb, y1, zb], [xa, y1, za]],
            ramp,
            lift,
        );
    }
    m
}
#[allow(clippy::too_many_arguments)]
pub(super) fn cuboid(
    cx: f64,
    y0: f64,
    cz: f64,
    w: f64,
    h: f64,
    d: f64,
    ramp: Ramp,
    top: Option<Ramp>,
    lift: f64,
) -> Mesh {
    let (a, b) = (w / 2.0, d / 2.0);
    prism(
        &[
            [cx - a, cz + b],
            [cx + a, cz + b],
            [cx + a, cz - b],
            [cx - a, cz - b],
        ],
        y0,
        y0 + h,
        ramp,
        top,
        lift,
    )
}
pub(super) fn ngon(n: usize, r: f64, phase: f64, cx: f64, cz: f64) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            [
                cx + r * (phase + TAU * i as f64 / n as f64).sin(),
                cz + r * (phase + TAU * i as f64 / n as f64).cos(),
            ]
        })
        .collect()
}
#[allow(clippy::too_many_arguments)]
pub(super) fn frustum(
    n: usize,
    r0: f64,
    r1: f64,
    y0: f64,
    y1: f64,
    ramp: Ramp,
    cx: f64,
    cz: f64,
    phase: f64,
    top: Option<Ramp>,
    lift: f64,
) -> Mesh {
    let mut m = Mesh::default();
    let a = ngon(n, r0, phase, cx, cz);
    let b = ngon(n, r1, phase, cx, cz);
    for i in 0..n {
        let j = (i + 1) % n;
        let mut q = vec![[a[i][0], y0, a[i][1]], [a[j][0], y0, a[j][1]]];
        if r1 > 1e-6 {
            q.extend([[b[j][0], y1, b[j][1]], [b[i][0], y1, b[i][1]]]);
        } else {
            q.push([cx, y1, cz]);
        }
        m.face(q, ramp, lift);
    }
    if r1 > 1e-6 {
        m.face(
            b.iter().map(|p| [p[0], y1, p[1]]).collect::<Vec<_>>(),
            top.unwrap_or(ramp),
            lift,
        );
    }
    if r0 > 1e-6 {
        m.face(
            a.iter().rev().map(|p| [p[0], y0, p[1]]).collect::<Vec<_>>(),
            ramp,
            lift,
        );
    }
    m
}
#[allow(clippy::too_many_arguments)]
pub(super) fn plate(
    profile: &[[f64; 2]],
    z0: f64,
    z1: f64,
    ramp: Ramp,
    front: Option<Ramp>,
    lift: f64,
    tops: Option<Ramp>,
) -> Mesh {
    let mut m = Mesh::default();
    for pair in profile.windows(2) {
        let [xa, ya] = pair[0];
        let [xb, yb] = pair[1];
        if xb - xa < 1e-6 {
            let (lo, hi) = (ya.min(yb), ya.max(yb));
            if hi - lo > 1e-6 {
                let q = if yb < ya {
                    vec![[xa, lo, z1], [xa, lo, z0], [xa, hi, z0], [xa, hi, z1]]
                } else {
                    vec![[xa, lo, z0], [xa, lo, z1], [xa, hi, z1], [xa, hi, z0]]
                };
                m.face(q, ramp, lift);
            }
            continue;
        }
        m.face(
            vec![[xa, 0.0, z1], [xb, 0.0, z1], [xb, yb, z1], [xa, ya, z1]],
            front.unwrap_or(ramp),
            lift,
        );
        m.face(
            vec![[xb, 0.0, z0], [xa, 0.0, z0], [xa, ya, z0], [xb, yb, z0]],
            ramp,
            lift,
        );
        m.face(
            vec![[xa, ya, z1], [xb, yb, z1], [xb, yb, z0], [xa, ya, z0]],
            tops.unwrap_or(ramp),
            lift,
        );
    }
    if let (Some(&[xa, ya]), Some(&[xb, yb])) = (profile.first(), profile.last()) {
        if ya > 1e-6 {
            m.face(
                vec![[xa, 0.0, z0], [xa, 0.0, z1], [xa, ya, z1], [xa, ya, z0]],
                ramp,
                lift,
            );
        }
        if yb > 1e-6 {
            m.face(
                vec![[xb, 0.0, z1], [xb, 0.0, z0], [xb, yb, z0], [xb, yb, z1]],
                ramp,
                lift,
            );
        }
    }
    m
}
pub(super) fn chance(keys: &[i32]) -> f64 {
    let mut h = 2166136261_u32;
    for &k in keys {
        h = (h ^ k as u32).wrapping_mul(16777619);
        h ^= h >> 15;
        h = h.wrapping_mul(2246822519);
        h ^= h >> 13;
    }
    h as f64 / 4294967296.0
}
pub(super) fn ball(r: f64, ramp: Ramp, lift: f64, jitter: f64, seed: i32) -> Mesh {
    let t = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let v = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let faces = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let n = (1.0 + t * t).sqrt();
    let at: Vec<_> = v
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let k = r / n * (1.0 + jitter * (chance(&[seed, i as i32]) * 2.0 - 1.0));
            p.map(|x| x * k)
        })
        .collect();
    let mut m = Mesh::default();
    for [a, b, c] in faces {
        m.face(vec![at[a], at[b], at[c]], ramp, lift);
    }
    m
}
