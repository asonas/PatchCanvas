use crate::{
    catalogue::{ModuleSpec, ParamKind},
    engine::{Note, Values},
};
use ferritron::dsp::{
    DelayLine,
    fastmath::{db_to_gain, exp2, tanh},
};
use std::f32::consts::{PI, TAU};
/// Prepared audio-thread processing; all storage is allocated by the factory.
pub trait Dsp: Send {
    /// Clock/lfo: phase 0..1; sequencer: step 0..15, or -1 before starting.
    /// Filter: modulated cutoff in Hz; vca: modulated gain.
    /// Midi_input: held pitch-class bitset (bit 0 is C); all others: zero.
    fn show(&self) -> f32 {
        0.0
    }

    fn process(&mut self, v: &Values, i: &[&[f32]], o: &mut [&mut [f32]]);
    fn reset(&mut self);
    fn restart(&mut self, _: &Values) {
        self.reset();
    }
    fn routing(&mut self, _: bool) {}
    fn note(&mut self, _: &Note) {}
    fn seek(&mut self, _: usize) {}
}

struct Comb {
    line: DelayLine,
    delay: usize,
    low: f32,
}

struct Verb {
    comb: Vec<Comb>,
    all: Vec<Comb>,
}

impl Verb {
    fn new(rate: f32, spread: usize) -> Self {
        let make = |n: usize| {
            let delay = ((n + spread) as f32 * rate / 44100.).round() as usize;
            Comb {
                line: DelayLine::new(delay),
                delay,
                low: 0.,
            }
        };
        Self {
            comb: [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617]
                .into_iter()
                .map(make)
                .collect(),
            all: [556, 441, 341, 225].into_iter().map(make).collect(),
        }
    }

    fn tick(&mut self, x: f32, size: f32, damp: f32) -> f32 {
        let mut y = 0.;
        for c in &mut self.comb {
            let z = c.line.read(c.delay - 1);
            c.low = z * (1. - damp) + c.low * damp;
            c.line.push(x * 0.015 + c.low * (0.7 + size * 0.28));
            y += z;
        }
        for a in &mut self.all {
            let z = a.line.read(a.delay - 1);
            a.line.push(y + z * 0.5);
            y = z - y;
        }
        y
    }

    fn clear(&mut self) {
        for c in self.comb.iter_mut().chain(&mut self.all) {
            c.line.clear();
            c.low = 0.;
        }
    }
}

struct Smooth<const N: usize> {
    log: [bool; N],
    choice: [bool; N],
    rate: f32,
    p: [f32; N],
    delta: [f32; N],
    smooth: usize,
}

impl<const N: usize> Smooth<N> {
    fn new(spec: &'static ModuleSpec, rate: f64, values: &[f32]) -> Self {
        let mut s = Self {
            log: std::array::from_fn(|j| {
                matches!(spec.params[j].kind, ParamKind::Number { log: true, .. })
            }),
            choice: std::array::from_fn(|j| matches!(spec.params[j].kind, ParamKind::Choice(_))),
            rate: rate as f32,
            p: [0.; N],
            delta: [0.; N],
            smooth: 0,
        };
        for (j, v) in values.iter().enumerate() {
            s.p[j] = s.encode(j, *v);
        }
        s
    }

    fn encode(&self, j: usize, x: f32) -> f32 {
        if self.log[j] { x.ln() } else { x }
    }

    fn params(&mut self, v: &Values) -> [f32; N] {
        // Fixed control ticks keep interpolation independent of host block boundaries.
        if self.smooth == 0 {
            let n = (self.rate * 0.001).round().max(1.) as usize;
            for j in 0..N {
                let t = self.encode(j, v.get(j));
                if self.choice[j] {
                    self.p[j] = t;
                    self.delta[j] = 0.;
                } else {
                    self.delta[j] = (t - self.p[j]) * (1. - (-0.1f32).exp()) / n as f32;
                }
            }
            self.smooth = n;
        }
        self.smooth -= 1;
        let mut p = self.p;
        for (j, x) in p.iter_mut().enumerate().take(N) {
            self.p[j] += self.delta[j];
            *x = if self.log[j] {
                self.p[j].exp()
            } else {
                self.p[j]
            };
        }
        p
    }
}

fn wave(phase: &mut f64, rate: f32, f: f32, w: usize) -> f32 {
    let dt = (f / rate).clamp(0., 0.45);
    let t = *phase as f32;
    let square = if t < 0.5 { 1. } else { -1. };
    let y = match w {
        0 => (TAU * t).sin(),
        1 => {
            let blamp = |t: f32| {
                if t < dt {
                    (1. - t / dt).powi(3) / 3.
                } else if t > 1. - dt {
                    (1. + (t - 1.) / dt).powi(3) / 3.
                } else {
                    0.
                }
            };
            1. - 4. * (t - 0.5).abs() + 4. * dt * (blamp(t) - blamp((t + 0.5).fract()))
        }
        2 => 2. * t - 1. - blep(t, dt),
        _ => square + blep(t, dt) - blep((t + 0.5).fract(), dt),
    };
    *phase = (*phase + dt as f64).fract();
    y
}

fn blep(t: f32, d: f32) -> f32 {
    if d == 0. {
        0.
    } else if t < d {
        let x = t / d;
        2. * x - x * x - 1.
    } else if t > 1. - d {
        let x = (t - 1.) / d;
        x * x + 2. * x + 1.
    } else {
        0.
    }
}

trait Kernel: Send {
    /// Clock/lfo: phase 0..1. The sequencer implements Dsp directly.
    /// Filter: modulated cutoff in Hz; vca: modulated gain.
    /// Midi_input: held pitch-class bitset (bit 0 is C); all others: zero.
    fn show(&self) -> f32 {
        0.0
    }

    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3];
    fn reset(&mut self) {}
    fn note(&mut self, _: &Note) {}
    fn restart(&mut self) {
        self.reset();
    }
    fn routing(&mut self, _: bool) {}
}

struct Module<K, const N: usize> {
    smooth: Smooth<N>,
    kernel: K,
}

impl<K: Kernel + 'static, const N: usize> Module<K, N> {
    fn boxed(spec: &'static ModuleSpec, rate: f64, values: &[f32], kernel: K) -> Box<dyn Dsp> {
        Box::new(Self {
            smooth: Smooth::new(spec, rate, values),
            kernel,
        })
    }
}

impl<K: Kernel, const N: usize> Dsp for Module<K, N> {
    fn show(&self) -> f32 {
        self.kernel.show()
    }

    fn reset(&mut self) {
        self.kernel.reset();
    }

    fn restart(&mut self, v: &Values) {
        self.kernel.restart();
        self.smooth.smooth = 0;
        self.smooth.delta.fill(0.);
        for j in 0..N {
            self.smooth.p[j] = self.smooth.encode(j, v.get(j));
        }
    }

    fn note(&mut self, n: &Note) {
        self.kernel.note(n);
    }

    fn routing(&mut self, r: bool) {
        self.kernel.routing(r);
    }

    fn process(&mut self, v: &Values, i: &[&[f32]], o: &mut [&mut [f32]]) {
        for j in 0..N {
            if self.smooth.choice[j] {
                self.smooth.p[j] = v.get(j);
                self.smooth.delta[j] = 0.;
            }
        }
        for k in 0..o[0].len() {
            let p = self.smooth.params(v);
            let x = std::array::from_fn(|j| i.get(j).map_or(0., |c| c[k]));
            let y = self.kernel.tick(&p, &x);
            for (j, out) in o.iter_mut().enumerate() {
                out[k] = y[j];
            }
        }
    }
}

struct Oscillator {
    phase: f64,
    rate: f32,
}

impl Kernel for Oscillator {
    fn reset(&mut self) {
        self.phase = 0.;
    }

    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        y[0] = wave(
            &mut self.phase,
            self.rate,
            (p[1] * exp2(x[0])).min(self.rate * 0.45),
            p[0] as usize,
        ) * p[2];
        // The private rest input sums all directly connected sequencers.
        // Keep the oscillator running so that unmuting preserves its phase.
        if x[1] > 0.5 {
            y[0] = 0.;
        }
        y
    }
}

struct Lfo {
    phase: f64,
    rate: f32,
}

impl Kernel for Lfo {
    fn show(&self) -> f32 {
        self.phase as f32
    }
    fn reset(&mut self) {
        self.phase = 0.;
    }

    fn tick(&mut self, p: &[f32], _x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            let t = self.phase as f32;
            let w = match p[1] as usize {
                0 => (TAU * t).sin(),
                1 => 1. - 4. * (t - 0.5).abs(),
                2 => 2. * t - 1.,
                _ => {
                    if t < 0.5 {
                        1.
                    } else {
                        -1.
                    }
                }
            };
            y[0] = w * p[2] + p[3];
            self.phase = (self.phase + p[0] as f64 / self.rate as f64).fract();
        };
        y
    }
}

struct Noise {
    pink: [f32; 7],
    rng: u32,
    seed: u32,
}

impl Kernel for Noise {
    fn reset(&mut self) {
        self.pink = [0.; 7];
        self.rng = self.seed;
    }

    fn tick(&mut self, p: &[f32], _x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            let w = self.rng as f32 / u32::MAX as f32 * 2. - 1.;
            y[0] = if p[0] < 0.5 {
                w
            } else {
                let b = &mut self.pink;
                b[0] = 0.99886 * b[0] + w * 0.0555179;
                b[1] = 0.99332 * b[1] + w * 0.0750759;
                b[2] = 0.969 * b[2] + w * 0.153852;
                b[3] = 0.8665 * b[3] + w * 0.3104856;
                b[4] = 0.55 * b[4] + w * 0.5329522;
                b[5] = -0.7616 * b[5] - w * 0.016898;
                let z = (b.iter().sum::<f32>() + w * 0.5362) * 0.11;
                b[6] = w * 0.115926;
                z
            };
            y[0] *= p[1];
        };
        y
    }
}

struct Clock {
    phase: f64,
    rate: f32,
}

impl Kernel for Clock {
    fn show(&self) -> f32 {
        self.phase as f32
    }
    fn reset(&mut self) {
        self.phase = 0.;
    }

    fn tick(&mut self, p: &[f32], _x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            y[0] = f32::from(self.phase < (p[1] as f64));
            self.phase = (self.phase + p[0] as f64 / self.rate as f64).fract();
        };
        y
    }
}

struct Macro {}

impl Kernel for Macro {
    fn reset(&mut self) {}
    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        y[0] = x[(p[0] as usize).min(7)] * p[1] + p[2];
        y
    }
}

struct Scale {}

impl Kernel for Scale {
    fn reset(&mut self) {}
    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        y[0] = x[0] * p[0] + p[1];
        y
    }
}

struct Vca {
    gain: f32,
}

impl Kernel for Vca {
    fn show(&self) -> f32 {
        self.gain
    }
    fn reset(&mut self) {}
    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        self.gain = (p[0] + x[1]).max(0.);
        y[0] = x[0] * self.gain;
        y
    }
}

struct Mixer {}

impl Kernel for Mixer {
    fn reset(&mut self) {}
    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        y[0] = (0..4).map(|j| x[j] * p[j]).sum();
        y
    }
}

struct Drive {}

impl Kernel for Drive {
    fn reset(&mut self) {}
    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            let g = db_to_gain(p[0]);
            y[0] = x[0] * (1. - p[1]) + tanh(x[0] * g) / g.sqrt() * p[1];
        };
        y
    }
}

#[derive(Default)]
struct Sequencer {
    gate: bool,
    started: bool,
    step: usize,
}

// Steps and the bit mask are discrete. Interpolating them would produce
// unintended intermediate lengths, pitches and rests during a live edit.
impl Dsp for Sequencer {
    fn show(&self) -> f32 {
        if self.started { self.step as f32 } else { -1. }
    }
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn seek(&mut self, step: usize) {
        self.step = step;
        self.started = true;
        // A clock already high on the first sample must not skip this step.
        self.gate = true;
    }

    fn process(&mut self, v: &Values, i: &[&[f32]], o: &mut [&mut [f32]]) {
        let count = (v.get(0) as usize).clamp(1, 16);
        // Older isolated DSP clients provide only the original nine values.
        let mask = if v.0.len() > 17 { v.get(17) as u16 } else { 0 };
        self.step %= count;
        for k in 0..o[0].len() {
            let gate = i.first().is_some_and(|clock| clock[k] > 0.5);
            if gate && !self.gate {
                if self.started {
                    self.step = (self.step + 1) % count;
                }
                self.started = true;
            }
            self.gate = gate;
            let rest = mask & (1 << self.step) != 0;
            o[0][k] = if rest { 0. } else { v.get(1 + self.step) / 12. };
            if let Some(mute) = o.get_mut(1) {
                mute[k] = f32::from(rest);
            }
        }
    }
}

struct AdsrEnvelope {
    attack: f32,
    env: f32,
    gate: bool,
    stage: u8,
    rate: f32,
}

impl Kernel for AdsrEnvelope {
    fn reset(&mut self) {
        self.attack = 0.;
        self.env = 0.;
        self.gate = false;
        self.stage = 0;
    }

    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            let gate = x[0] > 0.5;
            if gate && !self.gate {
                self.stage = 1;
                self.attack = (1. - self.env) / (p[0] * self.rate).max(1.);
            }
            if !gate && self.gate {
                self.stage = 3;
            }
            self.gate = gate;
            match self.stage {
                1 => {
                    self.env = (self.env + self.attack).min(1.);
                    if self.env >= 0.999999 {
                        self.stage = 2;
                    }
                }
                2 => self.env = p[2] + (self.env - p[2]) * (-4.6051702 / (p[1] * self.rate)).exp(),
                3 => self.env *= (-4.6051702 / (p[3] * self.rate)).exp(),
                _ => {}
            }
            y[0] = self.env;
        };
        y
    }
}

struct Filter {
    cutoff: f32,
    ic: [f32; 2],
    rate: f32,
}

impl Kernel for Filter {
    fn show(&self) -> f32 {
        self.cutoff
    }
    fn reset(&mut self) {
        self.ic = [0.; 2];
    }

    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            let f = (p[1] * exp2(x[1])).clamp(20., self.rate * 0.45);
            self.cutoff = f;
            let g = (PI * f / self.rate).tan();
            let q = 2. - 1.95 * p[2];
            let a = 1. / (1. + g * (g + q));
            let v1 = a * (self.ic[0] + g * (x[0] - self.ic[1]));
            let v2 = self.ic[1] + g * v1;
            self.ic[0] = 2. * v1 - self.ic[0];
            self.ic[1] = 2. * v2 - self.ic[1];
            y[0] = match p[0] as usize {
                0 => v2,
                1 => x[0] - q * v1 - v2,
                _ => v1,
            };
        };
        y
    }
}

struct Delay {
    delay: DelayLine,
    rate: f32,
}

impl Kernel for Delay {
    fn reset(&mut self) {
        self.delay.clear();
    }

    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            let d = &mut self.delay;
            let wet = d.read_frac((p[0] * self.rate - 1.).max(0.));
            d.push(x[0] + wet * p[1]);
            y[0] = x[0] * (1. - p[2]) + wet * p[2];
        };
        y
    }
}

struct Reverb {
    verb: [Verb; 2],
}

impl Kernel for Reverb {
    fn reset(&mut self) {
        for v in &mut self.verb {
            v.clear();
        }
    }

    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            let verbs = &mut self.verb;
            for j in 0..2 {
                y[j] = x[0] * (1. - p[2]) + verbs[j].tick(x[0], p[0], p[1] * 0.4) * p[2];
            }
        };
        y
    }
}

struct MidiInput {
    count: usize,
    keys: [u8; 128],
    pitch: f32,
    retrigger: bool,
    vel: [f32; 128],
    rate: f32,
}

impl Kernel for MidiInput {
    fn restart(&mut self) {
        self.pitch = 0.;
        self.retrigger = false;
    }
    fn show(&self) -> f32 {
        self.keys[..self.count]
            .iter()
            .fold(0u16, |bits, key| bits | (1 << (key % 12))) as f32
    }
    fn note(&mut self, n: &Note) {
        if n.key > 127 {
            return;
        }
        let held = self.count > 0;
        if let Some(k) = self.keys[..self.count].iter().position(|k| *k == n.key) {
            self.keys.copy_within(k + 1..self.count, k);
            self.count -= 1;
        }
        if n.on && n.velocity > 0. {
            self.retrigger |= held;
            self.keys[self.count] = n.key;
            self.count += 1;
            self.vel[n.key as usize] = n.velocity.clamp(0., 1.);
        }
    }

    fn reset(&mut self) {
        self.count = 0;
        self.keys = [0; 128];
        self.pitch = 0.;
        self.retrigger = false;
        self.vel = [0.; 128];
    }

    fn tick(&mut self, p: &[f32], _x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            if self.count > 0 {
                let key = self.keys[self.count - 1];
                let target = (key as f32 - 57.) / 12.;
                self.pitch = if p[0] <= 0. {
                    target
                } else {
                    target + (self.pitch - target) * (-1. / (p[0] * self.rate)).exp()
                };
                y[1] = if self.retrigger { 0. } else { 1. };
                y[2] = self.vel[key as usize];
            }
            self.retrigger = false;
            y[0] = self.pitch;
        };
        y
    }
}

struct Output {
    right: bool,
}

impl Kernel for Output {
    fn routing(&mut self, r: bool) {
        self.right = r;
    }

    fn reset(&mut self) {
        self.right = false;
    }

    fn tick(&mut self, p: &[f32], x: &[f32; 8]) -> [f32; 3] {
        let mut y = [0.; 3];
        {
            let g = db_to_gain(p[0]);
            y[0] = x[0] * g;
            y[1] = if self.right { x[1] * g } else { y[0] };
        };
        y
    }
}

/// Builds one module with parameter smoothing and an independent kernel.
pub struct Synth;

impl Synth {
    /// Uses a fixed seed for isolated DSP tests.
    pub fn create(
        spec: &'static ModuleSpec,
        rate: f64,
        right: bool,
        values: &[f32],
    ) -> Box<dyn Dsp> {
        Self::seeded(spec, rate, right, values, 0x12345678)
    }

    /// The engine derives the seed from the module key.
    pub fn seeded(
        spec: &'static ModuleSpec,
        rate: f64,
        right: bool,
        values: &[f32],
        seed: u32,
    ) -> Box<dyn Dsp> {
        macro_rules! module {
            ($n:literal,$kernel:expr) => {
                Module::<_, $n>::boxed(spec, rate, values, $kernel)
            };
        }
        match spec.kind {
            "oscillator" => module!(
                3,
                Oscillator {
                    phase: 0.,
                    rate: rate as f32,
                }
            ),
            "lfo" => module!(
                4,
                Lfo {
                    phase: 0.,
                    rate: rate as f32,
                }
            ),
            "noise" => module!(
                2,
                Noise {
                    pink: [0.; 7],
                    rng: seed,
                    seed,
                }
            ),
            "clock" => module!(
                2,
                Clock {
                    phase: 0.,
                    rate: rate as f32,
                }
            ),
            "macro" => module!(3, Macro {}),
            "scale" => module!(2, Scale {}),
            "vca" => module!(1, Vca { gain: 0. }),
            "mixer" => module!(4, Mixer {}),
            "drive" => module!(2, Drive {}),
            "sequencer" => Box::<Sequencer>::default(),
            "adsr_envelope" => module!(
                4,
                AdsrEnvelope {
                    gate: false,
                    attack: 0.,
                    env: 0.,
                    stage: 0,
                    rate: rate as f32,
                }
            ),
            "filter" => module!(
                3,
                Filter {
                    cutoff: 0.,
                    ic: [0.; 2],
                    rate: rate as f32,
                }
            ),
            "delay" => module!(
                3,
                Delay {
                    delay: DelayLine::new((rate * 2.).ceil() as usize),
                    rate: rate as f32,
                }
            ),
            "reverb" => module!(
                3,
                Reverb {
                    verb: [Verb::new(rate as f32, 0), Verb::new(rate as f32, 23)],
                }
            ),
            "midi_input" => module!(
                1,
                MidiInput {
                    retrigger: false,
                    vel: [0.; 128],
                    keys: [0; 128],
                    pitch: 0.,
                    count: 0,
                    rate: rate as f32,
                }
            ),
            "output" => module!(1, Output { right }),
            _ => unreachable!(),
        }
    }
}
