//! Preset toys, in the same model units as the module solids.
use super::{
    mesh::{Mesh, ball, cuboid, plate},
    palette::Ramp,
    solids::{self, State},
};
use std::{
    f64::consts::{PI, TAU},
    sync::LazyLock,
};

fn cut(poly: &[[f64; 2]], z0: f64, z1: f64, ramp: Ramp, lift: f64) -> Mesh {
    let mut m = Mesh::default();
    m.face(
        poly.iter().map(|p| [p[0], p[1], z1]).collect::<Vec<_>>(),
        ramp,
        lift,
    );
    m.face(
        poly.iter()
            .rev()
            .map(|p| [p[0], p[1], z0])
            .collect::<Vec<_>>(),
        ramp,
        lift,
    );
    for i in 0..poly.len() {
        let [a, b] = poly[i];
        let [c, d] = poly[(i + 1) % poly.len()];
        m.face(
            vec![[a, b, z1], [a, b, z0], [c, d, z0], [c, d, z1]],
            ramp,
            lift,
        );
    }
    m
}
fn ellipse(n: usize, cx: f64, cy: f64, rx: f64, ry: f64, phase: f64) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let a = phase + TAU * i as f64 / n as f64;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}
fn box_(x: f64, y: f64, z: f64, w: f64, h: f64, d: f64, r: Ramp) -> Mesh {
    cuboid(x, y, z, w, h, d, r, None, 0.)
}
fn bass() -> Mesh {
    use Ramp::*;
    let mut g = Mesh::default();
    g.add(cut(
        &ellipse(8, 0., 0.5, 0.6, 0.5, PI / 8.),
        -0.15,
        0.15,
        Source,
        0.,
    ));
    g.add(cut(
        &ellipse(8, 0., 0.94, 0.42, 0.3, PI / 8.),
        -0.15,
        0.15,
        Source,
        0.,
    ));
    g.add(cut(
        &[[-0.42, 0.96], [-0.12, 1.08], [-0.34, 1.46], [-0.5, 1.34]],
        -0.15,
        0.15,
        Source,
        0.,
    ));
    g.add(cut(
        &[[0.12, 1.08], [0.42, 0.96], [0.5, 1.2], [0.36, 1.3]],
        -0.15,
        0.15,
        Source,
        0.,
    ));
    g.add(box_(0., 0.42, 0.17, 0.42, 0.6, 0.06, White));
    g.add(box_(0., 0.24, 0.17, 0.4, 0.12, 0.1, Ink));
    g.add(box_(0., 0.94, 0.14, 0.17, 1.14, 0.12, Ink));
    g.add(cut(
        &[[-0.13, 2.04], [0.12, 2.04], [0.2, 2.4], [-0.13, 2.46]],
        0.02,
        0.18,
        Source,
        0.,
    ));
    for y in [2.14, 2.32] {
        g.add(box_(-0.2, y, 0.1, 0.14, 0.08, 0.1, White));
        g.add(box_(0.24, y, 0.1, 0.14, 0.08, 0.1, White));
    }
    g.scaled(0.8, 0.8, 0.8)
        .turned(0.25, -0.12, 0.4)
        .moved(0.34, 0.03, 0.)
}
fn synth() -> Mesh {
    use Ramp::*;
    let mut m = Mesh::default();
    for x in [-1.02, 1.02] {
        m.add(
            plate(
                &[[-0.62, 0.34], [0.16, 0.34], [0.3, 1.12], [0.62, 1.12]],
                -0.06,
                0.06,
                Source,
                None,
                0.,
                None,
            )
            .turned(PI / 2., 0., 0.)
            .moved(x, 0., 0.),
        );
    }
    m.add(box_(0., 0., 0., 1.96, 0.18, 1.16, Ink));
    let w = 1.92 / 7.;
    for i in 0..7 {
        m.add(box_(
            -0.96 + w * (i as f64 + 0.5),
            0.18,
            0.27,
            w * 0.84,
            0.16,
            0.66,
            if i == 3 { Gate } else { White },
        ));
    }
    for i in [1, 2, 4, 5, 6] {
        m.add(box_(
            -0.96 + w * i as f64,
            0.3,
            0.12,
            w * 0.55,
            0.16,
            0.36,
            Ink,
        ));
    }
    let (a, b) = ((0.3, -0.14), (1.08, -0.34));
    m.face(
        vec![
            [-0.96, a.0, a.1],
            [0.96, a.0, a.1],
            [0.96, b.0, b.1],
            [-0.96, b.0, b.1],
        ],
        Shape,
        0.08,
    );
    m.face(
        vec![
            [-0.96, b.0, b.1],
            [0.96, b.0, b.1],
            [0.96, b.0, -0.6],
            [-0.96, b.0, -0.6],
        ],
        Shape,
        0.,
    );
    m.face(
        vec![
            [0.96, 0.1, -0.6],
            [-0.96, 0.1, -0.6],
            [-0.96, b.0, -0.6],
            [0.96, b.0, -0.6],
        ],
        Shape,
        0.,
    );
    for (j, v) in [0.3, 0.72].into_iter().enumerate() {
        for i in 0..5 {
            let (y, z) = (a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v);
            m.add(cuboid(
                -0.72 + i as f64 * 0.36,
                y - 0.07,
                z + 0.05,
                0.17,
                0.17,
                0.12,
                if (i, j) == (1, 1) { Gate } else { White },
                None,
                0.15,
            ));
        }
    }
    m
}
fn chord() -> Mesh {
    use Ramp::*;
    let mut m = Mesh::default();
    for x in [-0.5, 0.62] {
        m.add(box_(x + 0.3, 0.3, 0., 0.12, 1.5, 0.12, Ink));
        for (i, ramp) in [Control, Source, Gate].into_iter().enumerate() {
            m.add(
                ball(1., ramp, 0.05, 0., 1)
                    .turned(0.3, 0.5, 0.)
                    .scaled(0.36, 0.19, 0.3)
                    .turned(0., 0., 0.3)
                    .moved(x, 0.24 + 0.38 * i as f64, 0.),
            );
        }
    }
    m.add(box_(0.36, 1.62, 0., 1.24, 0.24, 0.14, Ink));
    m
}
fn pad() -> Mesh {
    let mut m = Mesh::default();
    for (i, (x, y, z, r)) in [
        (0.05, 1.02, -0.05, 0.6),
        (-0.62, 0.78, 0.05, 0.42),
        (0.68, 0.8, -0.02, 0.44),
        (0.3, 0.7, 0.34, 0.42),
        (-0.22, 0.68, 0.36, 0.46),
    ]
    .into_iter()
    .enumerate()
    {
        m.add(
            ball(r, Ramp::White, 0.04, 0.1, i as i32 + 1)
                .turned(i as f64 * 1.1, i as f64 * 0.6, 0.)
                .scaled(1., 0.82, 1.)
                .moved(x, y, z),
        );
    }
    m.moved(0., -0.28, 0.)
}
// Model coordinates from the reference, rather than approximations of pi.
#[allow(clippy::approx_constant)]
fn song() -> Mesh {
    use Ramp::*;
    let mut m = Mesh::default();
    m.add(box_(0., 0., 0., 2.1, 1.16, 0.62, Output));
    m.add(box_(0., 0.98, 0.04, 2.14, 0.08, 0.62, Ink));
    for x in [-0.66, 0.66] {
        m.face(
            ellipse(10, x, 0.5, 0.38, 0.38, PI / 10.)
                .iter()
                .map(|p| [p[0], p[1], 0.318])
                .collect::<Vec<_>>(),
            Ink,
            0.1,
        );
        m.face(
            ellipse(10, x, 0.5, 0.29, 0.29, PI / 10.)
                .iter()
                .map(|p| [p[0], p[1], 0.326])
                .collect::<Vec<_>>(),
            White,
            -0.12,
        );
        m.add(cut(
            &ellipse(6, x, 0.5, 0.12, 0.12, 0.),
            0.3,
            0.36,
            Ink,
            0.3,
        ));
    }
    m.add(cut(
        &[[-0.23, 0.3], [0.23, 0.3], [0.23, 0.72], [-0.23, 0.72]],
        0.3,
        0.35,
        White,
        0.,
    ));
    for x in [-0.1, 0.1] {
        m.add(cut(
            &ellipse(6, x, 0.52, 0.065, 0.065, 0.),
            0.35,
            0.37,
            Ink,
            0.,
        ));
    }
    for (i, r) in [Gate, White, White].into_iter().enumerate() {
        m.add(box_(-0.5 + i as f64 * 0.22, 1.16, 0.12, 0.16, 0.1, 0.16, r));
    }
    for x in [-0.9, 0.9] {
        m.add(box_(x, 1.16, -0.12, 0.1, 0.42, 0.1, Ink));
    }
    m.add(box_(0., 1.52, -0.12, 1.9, 0.11, 0.12, Ink));
    m
}
fn wind() -> Mesh {
    let mut m = Mesh::default();
    m.add(box_(0., 0., -0.06, 0.09, 1.1, 0.09, Ramp::Ink));
    for i in 0..4 {
        let mut v = Mesh::default();
        let a = [
            [0., 0., 0.05],
            [0.72, 0.06, 0.02],
            [0.66, 0.44, 0.],
            [0.3, 0.3, 0.24],
        ];
        for (tri, lift) in [([a[0], a[1], a[2]], 0.1), ([a[0], a[2], a[3]], -0.18)] {
            let ramp = if i % 2 == 0 { Ramp::Gate } else { Ramp::White };
            v.face(tri.to_vec(), ramp, lift);
            v.face(tri.into_iter().rev().collect::<Vec<_>>(), ramp, lift);
        }
        m.add(
            v.turned(0., 0., 0.2 + PI / 2. * i as f64)
                .moved(0., 1.08, 0.04),
        );
    }
    m.add(ball(0.1, Ramp::Source, 0.2, 0., 1).moved(0., 1.08, 0.22));
    m
}
fn loop_() -> Mesh {
    let mut ring = Mesh::default();
    let at = |i: usize, k: usize, s: f64| {
        let a = TAU * i as f64 / 14.;
        let b = TAU * (k % 5) as f64 / 5.;
        let q = 0.62 + 0.17 * s * b.cos();
        [a.cos() * q, a.sin() * q, 0.17 * s * b.sin()]
    };
    for i in 1..13 {
        for k in 0..5 {
            ring.face(
                vec![
                    at(i + 1, k, 1.),
                    at(i + 1, k + 1, 1.),
                    at(i, k + 1, 1.),
                    at(i, k, 1.),
                ],
                Ramp::Shape,
                0.05,
            );
        }
    }
    ring.face(
        (0..5).map(|k| at(1, k, 1.)).collect::<Vec<_>>(),
        Ramp::Shape,
        0.,
    );
    let a = TAU * 0.86 / 14.;
    let tip = [a.cos() * 0.62, a.sin() * 0.62, 0.];
    for k in 0..5 {
        ring.face(
            vec![at(13, k, 2.1), at(13, k + 1, 2.1), tip],
            Ramp::Gate,
            0.05,
        );
    }
    ring.face(
        (0..5).rev().map(|k| at(13, k, 2.1)).collect::<Vec<_>>(),
        Ramp::Gate,
        0.,
    );
    let mut m = Mesh::default();
    m.add(ring.turned(0.25, -0.2, 0.).moved(0., 0.96, 0.));
    m.add(box_(0., 0., 0., 0.5, 0.14, 0.4, Ramp::Ink));
    m
}
fn module(kind: &str, params: &[(&str, f32)], state: State) -> Mesh {
    let spec = crate::catalogue::spec(kind).unwrap();
    let values = spec
        .params
        .iter()
        .map(|p| {
            params
                .iter()
                .find(|(k, _)| *k == p.key)
                .map_or(p.default, |(_, v)| *v)
        })
        .collect::<Vec<_>>();
    solids::solid(spec, &values, &state)
}
pub fn toy(index: usize) -> &'static Mesh {
    static TOYS: LazyLock<[Mesh; 11]> = LazyLock::new(|| {
        [
            bass(),
            synth(),
            chord(),
            pad(),
            song(),
            module(
                "delay",
                &[("feedback", 0.55), ("mix", 0.6)],
                State::default(),
            ),
            module(
                "sequencer",
                &[
                    ("step_1", 0.),
                    ("step_2", 7.),
                    ("step_3", 12.),
                    ("step_4", 3.),
                    ("step_5", 0.),
                    ("step_6", 7.),
                    ("step_7", 12.),
                    ("step_8", 3.),
                ],
                State {
                    step: Some(2),
                    ..Default::default()
                },
            ),
            wind(),
            module(
                "midi_input",
                &[],
                State {
                    keys: 1 << 4,
                    ..Default::default()
                },
            ),
            loop_(),
            solids::knob(&State {
                value: Some(0.7),
                ..Default::default()
            }),
        ]
    });
    &TOYS[index]
}
