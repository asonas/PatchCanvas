use crate::{
    catalogue::Signal,
    engine::{Activity, Link, Trace},
    look::solids::State,
    patch::{Module, Patch, Port},
};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::Duration,
};

const LIMIT: usize = 700;
struct History {
    signal: Signal,
    samples: VecDeque<(f64, f64)>,
    range: (f64, f64),
    changed: bool,
}

struct Entry {
    kind: &'static str,
    trace: Arc<Trace>,
    latest: Option<Activity>,
    outputs: Vec<History>,
}
#[derive(Default)]
pub struct Live {
    entries: HashMap<String, Entry>,
    time: f64,
    last: Duration,
}
fn audio(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.;
    }
    (1. + 20. * v.abs().log10() / 48.).clamp(0., 1.)
}
fn param(module: &Module, key: &str) -> f64 {
    module
        .spec
        .params
        .iter()
        .position(|p| p.key == key)
        .map_or(0., |i| {
            module
                .values
                .get(i)
                .copied()
                .unwrap_or(module.spec.params[i].default) as f64
        })
}
impl Live {
    pub fn new() -> Self {
        Self::default()
    }
    /// Takes activity since the last call; idle calls leave picture time still.
    pub fn update(&mut self, link: &Link, patch: &Patch, now: Duration) -> bool {
        let elapsed = now.saturating_sub(self.last).as_secs_f64().min(0.1);
        self.last = now;
        self.entries.retain(|id, e| {
            patch.modules.iter().any(|m| {
                m.id == *id
                    && m.spec.kind == e.kind
                    && link
                        .trace(id, e.kind)
                        .is_some_and(|t| Arc::ptr_eq(&t, &e.trace))
            })
        });
        let mut played = false;
        for m in &patch.modules {
            if !self.entries.contains_key(&m.id)
                && let Some(trace) = link.trace(&m.id, m.spec.kind)
            {
                self.entries.insert(
                    m.id.clone(),
                    Entry {
                        kind: m.spec.kind,
                        trace,
                        latest: None,
                        outputs: m
                            .spec
                            .outputs
                            .iter()
                            .map(|p| History {
                                signal: p.signal,
                                samples: VecDeque::with_capacity(LIMIT),
                                range: (f64::INFINITY, f64::NEG_INFINITY),
                                changed: false,
                            })
                            .collect(),
                    },
                );
            }
            if let Some(e) = self.entries.get_mut(&m.id)
                && let Some(a) = e.trace.take()
            {
                played = true;
                e.latest = Some(a);
                for (i, h) in e.outputs.iter_mut().enumerate() {
                    if let Some(&v) = a.peak.get(i).filter(|v| v.is_finite()) {
                        while h.samples.len() >= LIMIT {
                            h.samples.pop_front();
                        }
                        h.samples.push_back((self.time + elapsed, v as f64));
                        h.changed = true;
                    }
                }
            }
        }
        if played {
            self.time += elapsed;
        }
        for e in self.entries.values_mut() {
            for h in &mut e.outputs {
                while h.samples.front().is_some_and(|s| s.0 < self.time - 20.) {
                    h.samples.pop_front();
                    h.changed = true;
                }
                if h.changed {
                    h.range = h
                        .samples
                        .iter()
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
                            (lo.min(s.1), hi.max(s.1))
                        });
                    h.changed = false;
                }
            }
        }
        played
    }
    /// Seconds of processing seen by the picture.
    pub fn time(&self) -> f64 {
        self.time
    }
    /// Signal strength at the last sample no later than the requested time.
    pub fn wave(&self, output: &Port, ago: f64) -> f64 {
        if !ago.is_finite() {
            return 0.;
        }
        let Some(h) = self
            .entries
            .get(&output.module)
            .and_then(|e| e.outputs.get(output.port))
        else {
            return 0.;
        };
        let end = h.samples.partition_point(|s| s.0 <= self.time - ago);
        let Some(&(_, v)) = end.checked_sub(1).and_then(|i| h.samples.get(i)) else {
            return 0.;
        };
        match h.signal {
            Signal::Audio => audio(v),
            Signal::Gate => f64::from(v.abs() > 0.5),
            Signal::Control => {
                let (lo, hi) = h.range;
                if hi - lo < 0.02 {
                    0.5
                } else {
                    ((v - lo) / (hi - lo)).clamp(0., 1.)
                }
            }
        }
    }
    /// Activity shown by the module's solid.
    pub fn state(&self, module: &Module, patch: &Patch, macros: &[f64; 8]) -> State {
        let mut s = State {
            time: self.time,
            ..State::default()
        };
        if module.spec.kind == "macro" {
            let n = param(module, "number");
            s.value = (n.is_finite() && n >= 0.)
                .then(|| macros.get(n as usize).copied())
                .flatten()
                .filter(|v| v.is_finite());
        }
        let Some(a) = self
            .entries
            .get(&module.id)
            .filter(|e| e.kind == module.spec.kind)
            .and_then(|e| e.latest)
        else {
            return s;
        };
        let show = a.show as f64;
        match module.spec.kind {
            "clock" | "lfo" => s.phase = show.is_finite().then_some(show),
            "sequencer" => s.step = (show.is_finite() && show >= 0.).then_some(show as usize),
            "midi_input" => {
                if show.is_finite() {
                    s.keys = show as u16;
                }
            }
            "adsr_envelope" => {
                s.level = a.peak[0]
                    .is_finite()
                    .then_some((a.peak[0] as f64).clamp(0., 1.))
            }
            "filter" => {
                let shift = (show / param(module, "cutoff")).log2() / 1000_f64.log2();
                if shift.is_finite() {
                    s.shift = shift;
                }
            }
            "vca" => s.level = Some(show - param(module, "gain")).filter(|v| v.is_finite()),
            "noise" | "reverb" | "output" => {
                s.level = Some(a.peak.iter().map(|&v| audio(v as f64)).fold(0., f64::max))
            }
            "delay" => {
                if let Some(c) = patch
                    .cables
                    .iter()
                    .find(|c| c.to.module == module.id && c.to.port == 0)
                {
                    let delay = param(module, "time");
                    let feedback = param(module, "feedback");
                    for (i, echo) in s.echo.iter_mut().enumerate() {
                        let loss = if i < 2 {
                            0.
                        } else if feedback > 0. && feedback.is_finite() {
                            -((i - 1) as f64) * 20. * feedback.log10() / 48.
                        } else {
                            f64::INFINITY
                        };
                        *echo = (self.wave(&c.from, i as f64 * delay) - loss).clamp(0., 1.);
                    }
                }
            }
            _ => {}
        }
        s
    }
}

#[cfg(test)]
mod tests;
