use super::{
    mesh::{self, Mesh, ball, chance, cuboid, frustum, plate, prism},
    palette::Ramp::*,
};
use crate::catalogue::ModuleSpec;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug, Default)]
pub struct State {
    pub time: f64,
    pub level: Option<f64>,
    pub phase: Option<f64>,
    pub value: Option<f64>,
    pub step: Option<usize>,
    pub keys: u16,
    pub shift: f64,
    pub echo: [f64; 5],
    pub yaw: Option<f64>,
}
struct Params<'a> {
    spec: &'a ModuleSpec,
    values: &'a [f32],
}
impl Params<'_> {
    fn get(&self, name: &str) -> f64 {
        let i = self
            .spec
            .params
            .iter()
            .position(|p| p.key == name)
            .expect("Model parameter");
        self.values
            .get(i)
            .copied()
            .unwrap_or(self.spec.params[i].default) as f64
    }
}
fn block(x: f64, y: f64, z: f64, w: f64, h: f64, d: f64, r: super::palette::Ramp) -> Mesh {
    cuboid(x, y, z, w, h, d, r, None, 0.0)
}
fn wall(p: &[[f64; 2]], z0: f64, z1: f64, r: super::palette::Ramp) -> Mesh {
    plate(p, z0, z1, r, None, 0.0, None)
}
fn cone(n: usize, r0: f64, r1: f64, y0: f64, y1: f64, r: super::palette::Ramp, phase: f64) -> Mesh {
    frustum(n, r0, r1, y0, y1, r, 0.0, 0.0, phase, None, 0.0)
}
fn orb(r: f64, ramp: super::palette::Ramp) -> Mesh {
    ball(r, ramp, 0.0, 0.0, 1)
}

pub fn solid(spec: &ModuleSpec, values: &[f32], state: &State) -> Mesh {
    let p = Params { spec, values };
    match spec.kind {
        "oscillator" => oscillator(&p),
        "noise" => noise(&p, state),
        "midi_input" => keys(state),
        "macro" => knob(state),
        "clock" => clock(state),
        "sequencer" => sequencer(&p, state),
        "lfo" => lfo(&p, state),
        "adsr_envelope" => envelope(&p, state),
        "scale" => scale(&p),
        "filter" => filter(&p, state),
        "vca" => vca(&p, state),
        "mixer" => mixer(&p),
        "drive" => drive(&p, state),
        "delay" => delay(&p, state),
        "reverb" => reverb(&p, state),
        "output" => output(state),
        _ => Mesh::default(),
    }
}
fn oscillator(p: &Params<'_>) -> Mesh {
    let kind = p.get("waveform") as usize;
    let octave = (p.get("frequency") / 20.0).log2() / 1000.0_f64.log2();
    let cycles = (1.0 + (octave * 4.0 * 2.0).round_ties_even() / 2.0).clamp(1.0, 5.0);
    let amp = 0.16 + 0.5 * p.get("amplitude").sqrt();
    let base = 0.2 + amp;
    let y = |v: f64| base + amp * v;
    let x = |u: f64| -1.0 + 2.0 * u / cycles;
    let mut pts = Vec::new();
    let mut c = 0.0;
    while c < cycles - 1e-9 {
        let e = (cycles - c).min(1.0);
        match kind {
            0 => {
                for i in 0..8 {
                    pts.push([
                        x(c + e * i as f64 / 8.0),
                        y((TAU * e * i as f64 / 8.0).sin()),
                    ]);
                }
            }
            1 => {
                pts.extend([[x(c), y(0.0)], [x(c + 0.25), y(1.0)]]);
                if e > 0.6 {
                    pts.push([x(c + 0.75), y(-1.0)]);
                }
            }
            2 => {
                pts.extend([[x(c), y(-1.0)], [x(c + e), y(2.0 * e - 1.0)]]);
            }
            _ => {
                pts.extend([[x(c), y(1.0)], [x(c + 0.5), y(1.0)]]);
                if e > 0.6 {
                    pts.extend([[x(c + 0.5), y(-1.0)], [x(c + 1.0), y(-1.0)]]);
                }
            }
        }
        c += 1.0;
    }
    if kind < 2 {
        pts.push([1.0, y(if kind == 0 { (TAU * cycles).sin() } else { 0.0 })]);
    }
    wall(&pts, -0.34, 0.34, Source)
}
fn noise(p: &Params<'_>, s: &State) -> Mesh {
    let mut m = Mesh::default();
    let ramp = if p.get("color") == 0.0 { White } else { Pink };
    let size = 0.55 + 0.6 * p.get("amplitude").sqrt();
    let spots = [
        [0.0, 0.0, 0.0],
        [-0.55, 0.0, 0.2],
        [0.5, 0.0, 0.3],
        [0.15, 0.0, 0.62],
        [-0.3, 0.0, 0.7],
        [0.72, 0.0, -0.25],
        [-0.75, 0.0, -0.35],
        [0.1, 0.0, -0.6],
        [-0.2, 0.42, 0.1],
        [0.35, 0.4, 0.0],
        [0.05, 0.8, 0.0],
    ];
    for (i, [x, y, z]) in spots.into_iter().enumerate() {
        let r = (0.26 + 0.15 * chance(&[5, i as i32])) * size;
        let hop = s.level.unwrap_or(0.0) * 0.35 * (s.time * 31.0 + i as f64 * 2.4).sin().abs();
        m.add(
            ball(
                r,
                if i % 4 != 0 { ramp } else { Source },
                0.0,
                0.34,
                i as i32 + 1,
            )
            .turned(i as f64 * 1.3, i as f64 * 0.7, 0.0)
            .moved(x, y * size + r * 0.8 + hop, z),
        );
    }
    m
}
fn keys(s: &State) -> Mesh {
    let mut m = Mesh::default();
    let w = 2.0 / 7.0;
    m.add(block(0.0, 0.0, -0.02, 2.12, 0.2, 1.3, Control));
    for (i, k) in [0, 2, 4, 5, 7, 9, 11].into_iter().enumerate() {
        let down = s.keys & (1 << k) != 0;
        m.add(block(
            -1.0 + w * (i as f64 + 0.5),
            0.2,
            0.06,
            w * 0.86,
            if down { 0.12 } else { 0.24 },
            1.08,
            if down { Gate } else { White },
        ));
    }
    for (k, i) in [(1, 1), (3, 2), (6, 4), (8, 5), (10, 6)] {
        let down = s.keys & (1 << k) != 0;
        m.add(block(
            -1.0 + w * i as f64,
            0.3,
            -0.16,
            w * 0.58,
            if down { 0.2 } else { 0.34 },
            0.62,
            if down { Gate } else { Ink },
        ));
    }
    m.add(block(0.0, 0.2, -0.62, 2.12, 0.5, 0.16, Control));
    m
}
pub(crate) fn knob(s: &State) -> Mesh {
    let mut m = Mesh::default();
    let a = (s.value.unwrap_or(0.4) - 0.5) * 270.0_f64.to_radians();
    let mut knob = Mesh::default();
    knob.add(cone(8, 1.0, 0.94, 0.0, 0.18, Ink, PI / 8.0));
    knob.add(cone(8, 0.8, 0.72, 0.18, 0.62, Control, PI / 8.0 - a));
    knob.add(cuboid(0.0, 0.62, 0.42, 0.2, 0.05, 0.6, Ink, None, -0.2).turned(PI - a, 0.0, 0.0));
    m.add(knob.turned(0.0, 0.42, 0.0).moved(0.0, 0.36, 0.0));
    m.add(wall(&[[-0.7, 0.3], [0.7, 0.3]], -0.62, 0.4, Ink));
    m
}
fn clock(s: &State) -> Mesh {
    let mut m = Mesh::default();
    m.add(cone(4, 1.0, 0.4, 0.0, 1.62, Control, PI / 4.0).scaled(0.92, 1.0, 0.66));
    m.add(block(0.0, 0.0, 0.0, 1.5, 0.14, 1.06, Ink));
    let swing = (s.phase.unwrap_or(0.12) * TAU).sin() * 0.42;
    let mut arm = Mesh::default();
    arm.add(cuboid(0.0, 0.0, 0.0, 0.09, 1.42, 0.07, White, None, 0.3));
    arm.add(block(0.0, 0.86, 0.02, 0.36, 0.26, 0.14, Gate));
    m.add(arm.turned(0.0, -0.22, swing).moved(0.0, 0.3, 0.6));
    m
}
fn sequencer(p: &Params<'_>, s: &State) -> Mesh {
    let mut m = Mesh::default();
    let w = 2.0 / 8.0;
    let n = (p.get("steps") as usize).clamp(1, 8);
    m.add(block(0.0, 0.0, 0.0, 2.1, 0.1, 0.92, Ink));
    let v: Vec<_> = (1..=8).map(|i| p.get(&format!("step_{i}"))).collect();
    let lo = v[..n].iter().copied().fold(f64::INFINITY, f64::min);
    let hi = v[..n].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(12.0);
    for (i, &v) in v.iter().enumerate() {
        let on = i < n;
        let h = if on {
            0.3 + 1.0 * (v - lo) / span
        } else {
            0.08
        };
        let ramp = if s.step == Some(i) && on {
            Gate
        } else if on {
            Control
        } else {
            Ink
        };
        m.add(block(
            -1.0 + w * (i as f64 + 0.5),
            0.1,
            0.0,
            w * 0.82,
            h,
            0.7,
            ramp,
        ));
    }
    m
}
fn lfo(p: &Params<'_>, s: &State) -> Mesh {
    let mut m = Mesh::default();
    let r = 0.8 + 0.22 * (p.get("depth") / 4.0).min(1.0);
    m.add(cone(6, 0.5, 0.32, 0.0, 0.16, Ink, 0.0));
    m.add(block(0.0, 0.1, 0.0, 0.12, 0.34, 0.12, Ink));
    m.add(
        orb(0.5, Control)
            .turned(0.35, 0.2, 0.0)
            .moved(0.0, 0.92, 0.0),
    );
    let mut ring = Mesh::default();
    let n = 16;
    for i in 0..n {
        let a = TAU * i as f64 / n as f64;
        let b = TAU * (i + 1) as f64 / n as f64;
        let q = vec![
            [a.sin() * r, 0.0, a.cos() * r],
            [b.sin() * r, 0.0, b.cos() * r],
            [b.sin() * (r - 0.1), 0.0, b.cos() * (r - 0.1)],
            [a.sin() * (r - 0.1), 0.0, a.cos() * (r - 0.1)],
        ];
        ring.face(q.clone(), White, 0.0);
        ring.face(q.into_iter().rev().collect::<Vec<_>>(), White, -0.3);
    }
    let ph = TAU * s.phase.unwrap_or(0.1);
    ring.add(orb(0.19, Gate).moved(ph.sin() * (r - 0.05), 0.0, ph.cos() * (r - 0.05)));
    m.add(ring.turned(0.0, 0.18, 0.22).moved(0.0, 0.92, 0.0));
    m
}
fn envelope(p: &Params<'_>, s: &State) -> Mesh {
    let w = |v: f64| 0.16 + 0.5 * ((v / 0.001).log10() / 4.0);
    let ws = [
        w(p.get("attack")),
        w(p.get("decay")),
        0.34,
        w(p.get("release")),
    ];
    let k = 2.0 / ws.iter().sum::<f64>();
    let mut x = vec![-1.0];
    for v in ws {
        x.push(x.last().unwrap() + v * k);
    }
    let top = 1.34;
    let hold = 0.12 + 1.22 * p.get("sustain");
    let pts = [
        [x[0], 0.12],
        [x[1], top],
        [(x[1] + x[2]) / 2.0, hold + (top - hold) * 0.3],
        [x[2], hold],
        [x[3], hold],
        [(x[3] + x[4]) / 2.0, 0.12 + (hold - 0.12) * 0.3],
        [x[4], 0.12],
    ];
    let mut m = wall(&pts, -0.36, 0.36, Control);
    let env = s.level.unwrap_or(0.0);
    if env > 0.02 {
        let h = 0.12 + 1.22 * env;
        let cut: Vec<_> = pts.iter().map(|&[x, y]| [x, y.min(h)]).collect();
        m.add(wall(&cut, 0.36, 0.40, Gate));
    }
    m
}
fn scale(p: &Params<'_>) -> Mesh {
    let mut m = Mesh::default();
    let amount = (p.get("amount") / 4.0).clamp(-1.0, 1.0);
    let y = 0.62 + 0.24 * (p.get("offset") / 5.0).clamp(-1.0, 1.0);
    m.add(wall(
        &[[-0.42, 0.02], [0.0, y], [0.42, 0.02]],
        -0.3,
        0.3,
        Ink,
    ));
    let mut beam = block(0.0, 0.0, 0.0, 2.0, 0.14, 0.42, Control);
    beam.add(block(-0.8, 0.14, 0.0, 0.34, 0.3, 0.34, White));
    beam.add(block(0.76, 0.14, 0.0, 0.42, 0.46, 0.4, Control));
    m.add(beam.turned(0.0, 0.0, amount * 0.5).moved(0.0, y, 0.0));
    m
}
fn filter(p: &Params<'_>, s: &State) -> Mesh {
    let n = 22;
    let mode = p.get("mode") as usize;
    let q = 2.0 - 1.95 * p.get("resonance");
    let fc = (p.get("cutoff") / 20.0).log2() / 1000.0_f64.log2() + s.shift;
    let mut pts = Vec::new();
    for i in 0..=n {
        let u = i as f64 / n as f64;
        let w = 2.0_f64.powf((u - fc) * 1000.0_f64.log2());
        let den = ((1.0 - w * w).powi(2) + (q * w).powi(2)).sqrt();
        let g = [1.0 / den, w * w / den, w / den][mode.min(2)];
        let db = 20.0 * g.max(1e-4).log10();
        pts.push([-1.0 + 2.0 * u, (0.8 + db / 30.0).clamp(0.1, 1.5)]);
    }
    let mut m = wall(&pts, -0.36, 0.36, Shape);
    let x = -1.0 + 2.0 * fc.clamp(0.02, 0.98);
    let pair = pts.windows(2).find(|v| x <= v[1][0]).unwrap();
    let y = (pair[0][1] + (pair[1][1] - pair[0][1]) / (pair[1][0] - pair[0][0]) * (x - pair[0][0]))
        .max(0.1);
    m.add(cuboid(x, y - 0.05, 0.0, 0.07, 0.72, 0.07, White, None, 0.2));
    m.face(
        vec![
            [x + 0.03, y + 0.3, 0.02],
            [x + 0.5, y + 0.46, 0.02],
            [x + 0.03, y + 0.64, 0.02],
        ],
        Gate,
        0.2,
    );
    m.face(
        vec![
            [x + 0.03, y + 0.3, -0.02],
            [x + 0.03, y + 0.64, -0.02],
            [x + 0.5, y + 0.46, -0.02],
        ],
        Gate,
        0.2,
    );
    m
}
fn vca(p: &Params<'_>, s: &State) -> Mesh {
    let mut m = Mesh::default();
    let g = (p.get("gain") / 1.2 + s.level.unwrap_or(0.0)).clamp(0.0, 1.0);
    m.add(block(0.0, 0.0, 0.0, 2.0, 0.16, 0.8, Ink));
    for x in [-0.8, 0.8] {
        m.add(block(x, 0.16, 0.0, 0.32, 1.36, 0.56, Shape));
    }
    m.add(block(0.0, 1.38, 0.0, 2.0, 0.26, 0.62, Shape));
    m.add(cuboid(
        0.0,
        0.16,
        -0.3,
        1.28,
        1.2,
        0.04,
        if g > 0.02 { Gate } else { Ink },
        None,
        -0.1 + g * 0.5,
    ));
    let h = 0.16 + 0.98 * g;
    m.add(block(
        0.0,
        h,
        0.08,
        1.28,
        if h > 0.3 { 1.42 - h } else { 1.2 },
        0.18,
        White,
    ));
    m
}
fn mixer(p: &Params<'_>) -> Mesh {
    let mut m = Mesh::default();
    let (lo, hi) = (0.24, 0.86);
    let a = [
        [-1.0, 0.0, 0.72],
        [1.0, 0.0, 0.72],
        [1.0, 0.0, -0.72],
        [-1.0, 0.0, -0.72],
    ];
    let b = [
        [-1.0, lo, 0.72],
        [1.0, lo, 0.72],
        [1.0, hi, -0.72],
        [-1.0, hi, -0.72],
    ];
    m.face(b.to_vec(), Shape, 0.0);
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.face(vec![a[i], a[j], b[j], b[i]], Shape, 0.0);
    }
    m.face(vec![a[3], a[2], a[1], a[0]], Shape, 0.0);
    let slope: f64 = (hi - lo) / 1.44;
    let on = |z: f64| lo + (0.72 - z) * slope;
    for i in 0..4 {
        let x = -0.72 + 0.48 * i as f64;
        m.face(
            vec![
                [x - 0.05, on(0.56) + 0.012, 0.56],
                [x + 0.05, on(0.56) + 0.012, 0.56],
                [x + 0.05, on(-0.56) + 0.012, -0.56],
                [x - 0.05, on(-0.56) + 0.012, -0.56],
            ],
            Ink,
            -0.2,
        );
        let z = 0.5 - 1.0 * (p.get(&format!("level_{}", i + 1)) / 2.0).min(1.0);
        m.add(
            block(0.0, 0.0, 0.0, 0.34, 0.24, 0.22, White)
                .turned(0.0, slope.atan(), 0.0)
                .moved(x, on(z), z),
        );
    }
    m
}
fn drive(p: &Params<'_>, s: &State) -> Mesh {
    let mut m = Mesh::default();
    let k = p.get("drive") / 36.0;
    m.add(frustum(
        9,
        1.0,
        0.5,
        0.0,
        0.7,
        Shape,
        0.0,
        0.0,
        0.2,
        Some(Gate),
        0.0,
    ));
    let t = s.time;
    for (i, (x, z, r, h)) in [
        (0.0, -0.1, 0.34, 1.0),
        (-0.2, 0.14, 0.24, 0.66),
        (0.2, 0.12, 0.22, 0.52),
    ]
    .into_iter()
    .enumerate()
    {
        let f = 0.85 + 0.15 * (t * 17.0 + i as f64 * 2.1).sin();
        let hh = (0.42 + 1.0 * k) * h * f;
        let ramp = if i == 0 { Output } else { Source };
        m.add(frustum(
            5,
            r * 0.75,
            r,
            0.7,
            0.7 + hh * 0.34,
            ramp,
            x,
            z,
            t * 2.0 + i as f64,
            None,
            0.25,
        ));
        m.add(frustum(
            5,
            r,
            0.0,
            0.7 + hh * 0.34,
            0.7 + hh,
            ramp,
            x,
            z,
            t * 2.0 + i as f64,
            None,
            0.3,
        ));
    }
    m
}
fn delay(p: &Params<'_>, s: &State) -> Mesh {
    let mut m = Mesh::default();
    let fb = p.get("feedback");
    let gap = 0.75 + 0.35 * ((p.get("time") / 0.001).log10() / 3.3);
    let (mut h, mut x, mut z) = (1.36, -0.66, 0.62);
    for (i, &echo) in s.echo.iter().enumerate() {
        if h < 0.1 {
            break;
        }
        let ramp = if echo > 0.4 {
            Gate
        } else if i == 0 {
            White
        } else {
            Shape
        };
        m.add(cuboid(
            x,
            0.0,
            z,
            0.66,
            h,
            0.2,
            ramp,
            None,
            -0.05 * i as f64,
        ));
        x += 0.33 * gap;
        z -= 0.31 * gap;
        h *= if i != 0 {
            0.45 + 0.55 * fb
        } else {
            0.45 + 0.35 * p.get("mix") + 0.2 * fb
        };
    }
    m
}
fn reverb(p: &Params<'_>, s: &State) -> Mesh {
    let mut m = Mesh::default();
    let r = 0.62 + 0.42 * p.get("size");
    let (n, rows) = (10, 4);
    let pt = |i: usize, j: usize, k: f64| {
        let a = PI * (0.5 + i as f64 / n as f64);
        let b = (PI / 2.0) * j as f64 / rows as f64;
        [
            a.sin() * b.cos() * r * 1.06 * k,
            b.sin() * r * 1.28 * k,
            a.cos() * b.cos() * r * k,
        ]
    };
    for i in 0..n {
        for j in 0..rows {
            m.face(
                vec![
                    pt(i, j, 1.0),
                    pt(i + 1, j, 1.0),
                    pt(i + 1, j + 1, 1.0),
                    pt(i, j + 1, 1.0),
                ],
                Shape,
                0.05,
            );
            m.face(
                vec![
                    pt(i, j, 0.9),
                    pt(i, j + 1, 0.9),
                    pt(i + 1, j + 1, 0.9),
                    pt(i + 1, j, 0.9),
                ],
                Shape,
                -0.55 * p.get("damping") + 0.1,
            );
        }
    }
    for i in [0, n] {
        for j in 0..rows {
            let q = vec![
                pt(i, j, 1.0),
                pt(i, j, 0.9),
                pt(i, j + 1, 0.9),
                pt(i, j + 1, 1.0),
            ];
            m.face(q.clone(), White, 0.2);
            m.face(q.into_iter().rev().collect::<Vec<_>>(), White, 0.2);
        }
    }
    let poly: Vec<_> = (0..12)
        .map(|i| {
            [
                (TAU * i as f64 / 12.0).sin() * r * 1.08,
                (TAU * i as f64 / 12.0).cos() * r * 1.02,
            ]
        })
        .collect();
    m.add(prism(&poly, -0.0, 0.08, Ink, Some(Shape), 0.0));
    let glow = s.level.unwrap_or(0.3);
    m.add(ball(0.17 + 0.09 * glow, Source, 0.3, 0.0, 1).moved(0.0, 0.36, 0.05));
    m
}
fn output(s: &State) -> Mesh {
    let mut m = Mesh::default();
    m.add(block(0.0, 0.0, -0.1, 1.36, 1.72, 0.9, Output));
    let push = s.level.unwrap_or(0.0) * 0.18;
    for (cy, r, k) in [(0.58, 0.5, 1.0), (1.32, 0.26, 0.5)] {
        let n = if r > 0.4 { 12 } else { 8 };
        let ring = mesh::ngon(n, r, 0.0, 0.0, 0.0);
        let z0 = 0.355;
        m.face(
            ring.iter()
                .rev()
                .map(|&[x, y]| [x * 1.16, cy + y * 1.16, z0])
                .collect::<Vec<_>>(),
            Ink,
            0.1,
        );
        for i in 0..n {
            let [xa, ya] = ring[i];
            let [xb, yb] = ring[(i + 1) % n];
            let zc = z0 - 0.02 + push * k;
            m.face(
                vec![
                    [xb, cy + yb, z0 + 0.012],
                    [xa, cy + ya, z0 + 0.012],
                    [xa * 0.42, cy + ya * 0.42, zc + 0.035],
                    [xb * 0.42, cy + yb * 0.42, zc + 0.035],
                ],
                White,
                -0.34,
            );
        }
        m.face(
            ring.iter()
                .rev()
                .map(|&[x, y]| [x * 0.44, cy + y * 0.44, z0 + 0.04 + push * k])
                .collect::<Vec<_>>(),
            Ink,
            0.28,
        );
    }
    m
}
