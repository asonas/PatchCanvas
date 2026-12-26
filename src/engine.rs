use crate::{
    dsp::{Dsp, Synth},
    patch::Patch,
};
use ferritron_graph::{Graph, Node, NodeId};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
};
/// Feedback latency and maximum graph processing slice, in samples.
pub const CHUNK: usize = 64;
fn key(value: &impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// Parameter targets shared with the editing thread as float bit patterns.
pub struct Values(pub Vec<AtomicU32>);

/// Per-module communication between the audio thread and the editor.
#[derive(Default)]
pub struct Trace {
    peak: [AtomicU64; 3],
    show: AtomicU32,
    played: AtomicBool,
    // Editor -> audio thread. Zero means no pending request.
    seek: AtomicU32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Activity {
    /// Signed value furthest from zero on each output since the last take.
    pub peak: [f32; 3],
    /// Module state, as documented by Dsp::show.
    pub show: f32,
}

impl Trace {
    fn push(&self, outputs: &[&mut [f32]], show: f32) {
        for (slot, output) in self.peak.iter().zip(outputs) {
            let mut peak = 0f32;
            for &value in output.iter() {
                if value.is_finite() && value.abs() > peak.abs() {
                    peak = value;
                }
            }
            // Magnitude sorts first; the low bits retain sign and presence.
            let encoded = ((peak.abs().to_bits() as u64) << 2)
                | (u64::from(peak.is_sign_negative()) << 1)
                | 1;
            slot.fetch_max(encoded, Ordering::Relaxed);
        }
        if show.is_finite() {
            self.show.store(show.to_bits(), Ordering::Relaxed);
        }
        self.played.store(true, Ordering::Release);
    }

    /// None when no processing has been published since the last call.
    pub fn take(&self) -> Option<Activity> {
        let played = self.played.swap(false, Ordering::Acquire);
        // Drain every slot even if publication overlaps this read. A peak is
        // consumed by exactly one take, never cleared by the audio writer.
        let bits = self
            .peak
            .each_ref()
            .map(|slot| slot.swap(0, Ordering::Relaxed));
        (played || bits.iter().any(|bits| *bits != 0)).then(|| Activity {
            peak: bits.map(|bits| {
                let value = f32::from_bits((bits >> 2) as u32);
                if bits & 2 != 0 { -value } else { value }
            }),
            show: f32::from_bits(self.show.load(Ordering::Relaxed)),
        })
    }
}

impl Values {
    pub fn get(&self, i: usize) -> f32 {
        f32::from_bits(self.0[i].load(Ordering::Relaxed))
    }
}

#[derive(Clone, Copy, Default)]
/// Offsets are relative to the block; notes must be ordered by offset.
pub struct Note {
    pub offset: u32,
    pub key: u8,
    pub velocity: f32,
    pub on: bool,
}

pub struct Block<'a> {
    pub notes: &'a [Note],
    pub macros: [f32; 8],
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
}

struct Control {
    generation: u64,
    patch: Option<Patch>,
    rate: f64,
    values: HashMap<u64, Arc<Values>>,
    traces: HashMap<u64, Arc<Trace>>,
}

/// Owns graph publication and reclamation outside the audio thread.
pub struct Link {
    pending: AtomicPtr<Render>,
    retired: AtomicPtr<Render>,
    control: Mutex<Control>,
    builds: AtomicUsize,
    consumer: AtomicBool,
}

impl Default for Link {
    fn default() -> Self {
        Self::new()
    }
}

impl Link {
    pub fn new() -> Self {
        Self {
            pending: AtomicPtr::new(ptr::null_mut()),
            retired: AtomicPtr::new(ptr::null_mut()),
            control: Mutex::new(Control {
                generation: 0,
                patch: None,
                rate: 48000.,
                values: HashMap::new(),
                traces: HashMap::new(),
            }),
            builds: AtomicUsize::new(0),
            consumer: AtomicBool::new(false),
        }
    }

    pub fn apply(&self, patch: &Patch) {
        self.update(patch, false);
    }

    pub fn open(&self, patch: &Patch) {
        self.update(patch, true);
    }

    fn update(&self, patch: &Patch, restart: bool) {
        self.collect();
        let mut c = self.control.lock().unwrap();
        if restart {
            c.generation = c.generation.wrapping_add(1);
            c.values.clear();
            c.traces.clear();
        }
        for m in &patch.modules {
            c.traces
                .entry(key(&(m.id.as_str(), m.spec.kind)))
                .or_default();
            let v = c
                .values
                .entry(key(&(m.id.as_str(), m.spec.kind)))
                .or_insert_with(|| {
                    Arc::new(Values(
                        m.values
                            .iter()
                            .map(|v| AtomicU32::new(v.to_bits()))
                            .collect(),
                    ))
                });
            for (a, b) in v.0.iter().zip(&m.values) {
                a.store(b.to_bits(), Ordering::Relaxed);
            }
        }
        let rebuild = restart || c.patch.as_ref().is_none_or(|p| !p.same_structure(patch));
        c.patch = Some(patch.clone());
        if rebuild {
            self.publish(&c);
        }
    }

    fn publish(&self, c: &Control) {
        if let Some(p) = &c.patch {
            let next = Box::into_raw(Box::new(Render::new(
                p,
                c.rate,
                &c.values,
                &c.traces,
                c.generation,
            )));
            let old = self.pending.swap(next, Ordering::AcqRel);
            dispose(old);
            self.builds.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn configure(&self, rate: f64) {
        assert!(rate.is_finite() && rate >= 100.);
        let mut c = self.control.lock().unwrap();
        if c.rate != rate {
            c.rate = rate;
            self.publish(&c);
        }
    }

    /// Reclaims graphs returned by the audio thread.
    pub fn collect(&self) {
        dispose(self.retired.swap(ptr::null_mut(), Ordering::AcqRel));
    }

    pub fn build_count(&self) -> usize {
        self.builds.load(Ordering::Relaxed)
    }

    /// Request a zero-based step (0..16) from the editing thread. The newest
    /// request wins and wraps to the active length on the next audio slice.
    pub fn seek(&self, id: &str, step: usize) -> bool {
        let c = self.control.lock().unwrap();
        if step >= 16
            || !c
                .patch
                .as_ref()
                .and_then(|p| p.module(id))
                .is_some_and(|m| m.spec.kind == "sequencer")
        {
            return false;
        }
        c.traces[&key(&(id, "sequencer"))]
            .seek
            .store(step as u32 + 1, Ordering::Release);
        true
    }

    pub fn trace(&self, id: &str, kind: &str) -> Option<Arc<Trace>> {
        self.control
            .lock()
            .unwrap()
            .traces
            .get(&key(&(id, kind)))
            .cloned()
    }
}

fn dispose(p: *mut Render) {
    if !p.is_null() {
        // SAFETY: atomic exchange transfers sole ownership to this caller.
        unsafe {
            drop(Box::from_raw(p));
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        dispose(*self.pending.get_mut());
        dispose(*self.retired.get_mut());
    }
}

struct ModuleNode {
    key: u64,
    dsp: Box<dyn Dsp>,
    values: Arc<Values>,
    trace: Option<Arc<Trace>>,
    sequencer: bool,
    ins: usize,
    outs: usize,
    right: bool,
}

impl Node for ModuleNode {
    fn inputs(&self) -> usize {
        self.ins
    }

    fn outputs(&self) -> usize {
        self.outs
    }

    fn reset(&mut self) {
        self.dsp.reset();
    }

    fn process(&mut self, i: &[&[f32]], o: &mut [&mut [f32]]) {
        if self.sequencer
            && let Some(trace) = &self.trace
        {
            let request = trace.seek.swap(0, Ordering::Acquire);
            if request != 0 {
                self.dsp.seek((request - 1) as usize);
            }
        }
        self.dsp.routing(self.right);
        self.dsp.process(&self.values, i, o);
        if let Some(trace) = &self.trace {
            let visible = if self.sequencer { &o[..1] } else { &o[..] };
            trace.push(visible, self.dsp.show());
        }
    }
}

struct Render {
    generation: u64,
    graph: Graph,
    nodes: Vec<NodeId>,
    rate: f64,
}

impl Render {
    fn new(
        p: &Patch,
        rate: f64,
        values: &HashMap<u64, Arc<Values>>,
        traces: &HashMap<u64, Arc<Trace>>,
        generation: u64,
    ) -> Self {
        let mut g = Graph::new(8, 2);
        let mut nodes = Vec::new();
        let mut ids = HashMap::new();
        for m in &p.modules {
            let key = key(&(m.id.as_str(), m.spec.kind));
            let right = p
                .cables
                .iter()
                .any(|c| c.to.module == m.id && c.to.port == 1);
            let id = g.add(ModuleNode {
                key,
                dsp: Synth::seeded(
                    m.spec,
                    rate,
                    right,
                    &m.values,
                    (key as u32 ^ (key >> 32) as u32).max(1),
                ),
                values: values[&key].clone(),
                trace: Some(traces[&key].clone()),
                sequencer: m.spec.kind == "sequencer",
                right,
                ins: match m.spec.kind {
                    "macro" => 8,
                    "oscillator" => 2,
                    _ => m.spec.inputs.len(),
                },
                outs: match m.spec.kind {
                    "output" | "sequencer" => 2,
                    _ => m.spec.outputs.len(),
                },
            });
            nodes.push(id);
            ids.insert(m.id.as_str(), id);
            if m.spec.kind == "output" {
                g.connect_all(id, Graph::OUTPUT).unwrap();
            }
            if m.spec.kind == "macro" {
                for k in 0..8 {
                    g.connect(Graph::INPUT, k, id, k).unwrap();
                }
            }
        }
        for (c, feedback) in p.cables.iter().zip(p.feedback_cables()) {
            // Only direct pitch cables carry the private rest flag on channel
            // one. Follow the same feedback delay as pitch, including cycles.
            let carries_rest = p.module(&c.from.module).unwrap().spec.kind == "sequencer"
                && p.module(&c.to.module).unwrap().spec.kind == "oscillator";
            for (from, to) in [(c.from.port, c.to.port), (1, 1)]
                .into_iter()
                .take(1 + usize::from(carries_rest))
            {
                if feedback {
                    // Separate halves prevent writes overtaking reads in either node order.
                    let ring = Arc::new(std::array::from_fn::<_, { CHUNK * 2 }, _>(|_| {
                        AtomicU32::new(0)
                    }));
                    for write in [false, true] {
                        let key = key(&(
                            "feedback",
                            c.from.module.as_str(),
                            from,
                            c.to.module.as_str(),
                            to,
                            write,
                        ));
                        let id = g.add(ModuleNode {
                            key,
                            dsp: Box::new(Feedback {
                                ring: ring.clone(),
                                pos: 0,
                                write,
                            }),
                            values: Arc::new(Values(vec![])),
                            trace: None,
                            sequencer: false,
                            right: false,
                            ins: usize::from(write),
                            outs: usize::from(!write),
                        });
                        nodes.push(id);
                        if write {
                            g.connect(ids[c.from.module.as_str()], from, id, 0).unwrap();
                        } else {
                            g.connect(id, 0, ids[c.to.module.as_str()], to).unwrap();
                        }
                    }
                } else {
                    g.connect(
                        ids[c.from.module.as_str()],
                        from,
                        ids[c.to.module.as_str()],
                        to,
                    )
                    .unwrap();
                }
            }
        }
        g.prepare(CHUNK).unwrap();
        Self {
            generation,
            graph: g,
            nodes,
            rate,
        }
    }

    fn inherit(&mut self, old: &mut Self) {
        if self.rate != old.rate || self.generation != old.generation {
            return;
        }
        for &a in &self.nodes {
            for &b in &old.nodes {
                let n = self.graph.node_mut::<ModuleNode>(a).unwrap();
                let o = old.graph.node_mut::<ModuleNode>(b).unwrap();
                if n.key == o.key {
                    std::mem::swap(&mut n.dsp, &mut o.dsp);
                    break;
                }
            }
        }
    }

    fn note(&mut self, n: &Note) {
        for &id in &self.nodes {
            self.graph.node_mut::<ModuleNode>(id).unwrap().dsp.note(n);
        }
    }
}

struct Feedback {
    ring: Arc<[AtomicU32; CHUNK * 2]>,
    pos: usize,
    write: bool,
}

impl Dsp for Feedback {
    fn process(&mut self, _: &Values, i: &[&[f32]], o: &mut [&mut [f32]]) {
        let n = if self.write { i[0].len() } else { o[0].len() };
        for k in 0..n {
            let slot = &self.ring[(self.pos + if self.write { CHUNK } else { 0 }) % (CHUNK * 2)];
            if self.write {
                slot.store((2. * (i[0][k] * 0.5).tanh()).to_bits(), Ordering::Relaxed);
            } else {
                o[0][k] = f32::from_bits(slot.load(Ordering::Relaxed));
            }
            self.pos = (self.pos + 1) % (CHUNK * 2);
        }
    }

    fn reset(&mut self) {
        for v in self.ring.iter() {
            v.store(0, Ordering::Relaxed);
        }
        self.pos = 0;
    }
}

/// Exactly one engine may consume a link at a time.
pub struct Engine {
    link: Arc<Link>,
    current: *mut Render,
    last: [f32; 2],
    correction: [f32; 2],
    remaining: usize,
    nonfinite: bool,
    switched: bool,
}
// SAFETY: only this Engine accesses current; atomics transfer exclusive ownership.
unsafe impl Send for Engine {}
impl Engine {
    pub fn new(link: Arc<Link>) -> Self {
        assert!(
            !link.consumer.swap(true, Ordering::AcqRel),
            "Link already has an Engine"
        );
        Self {
            link,
            current: ptr::null_mut(),
            last: [0.; 2],
            correction: [0.; 2],
            remaining: 0,
            nonfinite: false,
            switched: false,
        }
    }

    pub fn reset(&mut self) {
        if !self.current.is_null() {
            // SAFETY: current is exclusively owned by this Engine.
            unsafe {
                (*self.current).graph.reset();
            }
        }
        self.last = [0.; 2];
        self.correction = [0.; 2];
        self.remaining = 0;
        self.switched = false;
    }

    /// Rewind prepared storage while retaining held MIDI keys.
    pub fn restart(&mut self) {
        if !self.current.is_null() {
            // SAFETY: current is exclusively owned by this engine.
            let r = unsafe { &mut *self.current };
            for &id in &r.nodes {
                let n = r.graph.node_mut::<ModuleNode>(id).unwrap();
                n.dsp.restart(&n.values);
            }
        }
        self.last = [0.; 2];
        self.correction = [0.; 2];
        self.remaining = 0;
        self.switched = false;
    }

    /// Reports invalid output before the last block was silenced.
    pub fn had_nonfinite(&self) -> bool {
        self.nonfinite
    }

    pub fn process(&mut self, b: Block<'_>) {
        self.nonfinite = false;

        if self.link.retired.load(Ordering::Acquire).is_null() {
            let next = self.link.pending.swap(ptr::null_mut(), Ordering::AcqRel);
            if !next.is_null() {
                if !self.current.is_null() {
                    // SAFETY: both graphs are exclusively owned until retired is published.
                    unsafe {
                        (*next).inherit(&mut *self.current);
                    }
                }
                let old = std::mem::replace(&mut self.current, next);
                self.link.retired.store(old, Ordering::Release);
                self.switched |= !old.is_null();
            }
        }
        b.left.fill(0.);
        b.right.fill(0.);
        if self.current.is_null() {
            return;
        }
        // SAFETY: current remains owned by this Engine for the entire call.
        let r = unsafe { &mut *self.current };
        let fade = (r.rate * 0.004).round().max(1.) as usize;
        if b.left.is_empty() || b.right.is_empty() {
            for n in b.notes {
                r.note(n);
            }
            return;
        }
        let mut at = 0;
        let mut ni = 0;
        while at < b.left.len().min(b.right.len()) {
            while ni < b.notes.len() && b.notes[ni].offset as usize <= at {
                r.note(&b.notes[ni]);
                ni += 1;
            }
            let end = (at + CHUNK)
                .min(b.left.len().min(b.right.len()))
                .min(b.notes.get(ni).map_or(usize::MAX, |n| n.offset as usize));
            if end <= at {
                break;
            }
            let n = end - at;
            let input = b.macros.map(|v| [v; CHUNK]);
            let refs: [&[f32]; 8] = std::array::from_fn(|i| &input[i][..n]);
            r.graph
                .process(&refs, &mut [&mut b.left[at..end], &mut b.right[at..end]]);
            for k in at..end {
                let mut x = [b.left[k], b.right[k]];
                if self.switched {
                    for (j, v) in x.iter().enumerate() {
                        self.correction[j] = self.last[j] - v;
                    }
                    self.remaining = fade;
                    self.switched = false;
                }
                if self.remaining > 0 {
                    for (j, v) in x.iter_mut().enumerate() {
                        *v += self.correction[j] * self.remaining as f32 / fade as f32;
                    }
                    self.remaining -= 1;
                }
                b.left[k] = x[0];
                b.right[k] = x[1];
                self.last = x;
            }
            at = end;
        }
        if b.left.iter().chain(b.right.iter()).any(|v| !v.is_finite()) {
            b.left.fill(0.);
            b.right.fill(0.);
            self.reset();
            self.nonfinite = true;
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        dispose(self.current);
        self.link.consumer.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_never_changes_the_values_used_by_the_previous_render() {
        let link = Link::new();
        let old = crate::presets::PRESETS[5].patch();
        link.open(&old);
        let k = key(&("osc", "oscillator"));
        let values = link.control.lock().unwrap().values[&k].clone();
        let before = values.get(2);
        let mut next = (*old).clone();
        next.module_mut("osc").unwrap().values[2] = 0.123;
        link.open(&next);
        let c = link.control.lock().unwrap();
        assert!(!Arc::ptr_eq(&values, &c.values[&k]));
        assert_eq!(values.get(2), before);
        assert_eq!(c.values[&k].get(2), 0.123);
    }
}
