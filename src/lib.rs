mod bridge;
pub mod catalogue;
#[cfg(target_os = "macos")]
mod dialog;
pub mod document;
pub mod dsp;
pub mod editor;
pub mod engine;
pub mod layout;
pub mod look;
pub mod message;
pub mod patch;
pub mod presets;
mod watch;
pub use ferritron_graph;

use document::Document;
use ferritron::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

pub struct Shared {
    pub standalone: std::sync::atomic::AtomicBool,
    pub document: Document,
    pub link: Arc<engine::Link>,
    pub meters: Meters,
    restore: std::sync::Mutex<()>,
    restored: Arc<std::sync::atomic::AtomicU64>,
    argument: std::sync::Mutex<Option<std::path::PathBuf>>,
    argument_opened: std::sync::atomic::AtomicBool,
}

impl Shared {
    /// Synchronizes host state off the audio thread, except during offline rendering.
    pub fn sync_restore(
        &self,
        instance: &ferritron::InstanceHandle,
    ) -> Result<(), message::Message> {
        let _guard = self
            .restore
            .lock()
            .map_err(|e| message::Message::new(e.to_string(), "復元処理をロックできません"))?;
        let current = instance.restore_revision();
        let restoring = current != self.restored.load(Ordering::Acquire);
        if restoring {
            if let Some(text) = instance.store().get_str("patch")
                && let Err(e) = self.document.from_state(&text)
            {
                self.document.report(
                    e.prefix("Could not restore patch: ", "パッチを復元できません: "),
                    true,
                );
            }
            self.restored.store(current, Ordering::Release);
        }
        let mut argument = self.argument.lock().unwrap();
        if let Some(path) = argument.as_ref()
            && (restoring || !self.argument_opened.load(Ordering::Acquire))
        {
            if let Err(e) = self.document.open(path) {
                self.document.report(
                    e.prefix("Could not open patch: ", "パッチを読み込めません: "),
                    true,
                );
                self.argument_opened.store(true, Ordering::Release);
                *argument = None;
                return Ok(());
            }
            self.argument_opened.store(true, Ordering::Release);
            instance.store().set("patch", self.document.to_state());
        }
        if restoring {
            *argument = None;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Meters {
    left: AtomicU32,
    right: AtomicU32,
    load: AtomicU32,
}

impl Meters {
    pub fn push(&self, left: f32, right: f32) {
        for (meter, v) in [(&self.left, left), (&self.right, right)] {
            if v.is_finite() {
                meter.fetch_max(v.abs().to_bits(), Ordering::Relaxed);
            }
        }
    }

    pub fn take(&self) -> [f32; 2] {
        [
            f32::from_bits(self.left.swap(0, Ordering::Relaxed)),
            f32::from_bits(self.right.swap(0, Ordering::Relaxed)),
        ]
    }

    pub fn set_load(&self, load: f32) {
        self.load.store(
            if load.is_finite() { load.max(0.0) } else { 0.0 }.to_bits(),
            Ordering::Relaxed,
        );
    }

    pub fn load(&self) -> f32 {
        f32::from_bits(self.load.load(Ordering::Relaxed))
    }
}

#[derive(Default)]
pub struct PatchCanvas {
    shared: Option<Arc<Shared>>,
    instance: Option<ferritron::InstanceHandle>,
    engine: Option<engine::Engine>,
    watch: Option<watch::Watch>,
    left: Vec<f32>,
    right: Vec<f32>,
    ramp: Vec<f32>,
    offline: bool,
    running: f32,
    load: f32,
}

#[ferritron::plugin]
impl Process for PatchCanvas {
    fn init(&mut self, instance: &ferritron::InstanceHandle) {
        self.instance = Some(instance.clone());
        let link = Arc::new(engine::Link::new());
        let document = Document::new(link.clone());
        let handle = instance.clone();
        let restored = Arc::new(std::sync::atomic::AtomicU64::new(
            instance.restore_revision(),
        ));
        let seen = restored.clone();
        document.on_change(move |text| {
            if handle.restore_revision() == seen.load(Ordering::Acquire) {
                handle.store().set("patch", text.as_bytes());
            }
        });
        instance.store().set("patch", document.to_state());
        let shared = Arc::new(Shared {
            standalone: std::sync::atomic::AtomicBool::new(is_standalone(
                std::env::current_exe().ok().as_deref(),
            )),
            document,
            link,
            meters: Meters::default(),
            restore: std::sync::Mutex::new(()),
            restored,
            argument_opened: std::sync::atomic::AtomicBool::new(false),
            argument: std::sync::Mutex::new(
                std::env::args_os()
                    .skip(1)
                    .map(std::path::PathBuf::from)
                    .find(|p| p.extension().is_some_and(|x| x == "patch")),
            ),
        });
        let weak = Arc::downgrade(&shared);
        instance.on_notify(move |_, instance| {
            if let Some(s) = weak.upgrade() {
                let _ = s.sync_restore(instance);
            }
        });
        instance.attach(shared.clone());
        bridge::install(instance, &shared);
        self.engine = Some(engine::Engine::new(shared.link.clone()));
        self.watch = Some(watch::Watch::new(shared.clone(), instance.clone()));
        self.shared = Some(shared);
    }

    fn activate(&mut self, setup: &Setup) {
        self.offline = setup.offline;
        self.left.resize(setup.max_block_size, 0.);
        self.right.resize(setup.max_block_size, 0.);
        self.ramp.resize(setup.max_block_size, 0.);
        if let Some(s) = &self.shared {
            if let Some(instance) = &self.instance {
                let _ = s.sync_restore(instance);
            }
            s.link.configure(setup.sample_rate);
        }
    }

    fn process(&mut self, ctx: &mut Context) {
        let start = std::time::Instant::now();
        let shared = self.shared.as_ref().unwrap();
        if self.offline {
            let _ = shared.sync_restore(ctx.instance());
            shared.link.collect();
        }
        let n = ctx.io().frames();
        let run = ctx.params().run.value();
        let macros = [
            ctx.params().macro1.value(),
            ctx.params().macro2.value(),
            ctx.params().macro3.value(),
            ctx.params().macro4.value(),
            ctx.params().macro5.value(),
            ctx.params().macro6.value(),
            ctx.params().macro7.value(),
            ctx.params().macro8.value(),
        ];
        ctx.ramp(&ctx.params().level, &mut self.ramp[..n]);
        let engine = self.engine.as_mut().unwrap();
        if run && self.running == 0. {
            engine.restart();
        }
        let notes = ctx.notes();
        let mut at = 0;
        let mut ni = 0;
        let mut peak = [0f32; 2];
        while at < n {
            let mut events = [engine::Note::default(); 128];
            let mut count = 0;
            while ni < notes.len() && notes[ni].offset as usize <= at {
                let note = &notes[ni];
                events[count] = engine::Note {
                    offset: 0,
                    key: note.key,
                    velocity: note.velocity,
                    on: note.kind == ferritron::NoteKind::On,
                };
                count += 1;
                ni += 1;
                if count == events.len() {
                    break;
                }
            }
            let mut end = notes
                .get(ni)
                .map_or(n, |v| (v.offset as usize).min(n))
                .max(at);
            if !run && self.running > 0. {
                let remaining = (self.running * ctx.sample_rate() as f32 * 0.01).ceil() as usize;
                end = end.min(at + remaining.max(1));
            }
            if run || self.running > 0. {
                engine.process(engine::Block {
                    notes: &events[..count],
                    macros,
                    left: &mut self.left[at..end],
                    right: &mut self.right[at..end],
                });
            } else {
                if count > 0 {
                    engine.process(engine::Block {
                        notes: &events[..count],
                        macros,
                        left: &mut [],
                        right: &mut [],
                    });
                }
                self.left[at..end].fill(0.);
                self.right[at..end].fill(0.);
            }
            for k in at..end {
                let target = if run { 1. } else { 0. };
                let step = 1. / (ctx.sample_rate() as f32 * 0.01);
                self.running += (target - self.running).clamp(-step, step);
                let gain = ferritron::dsp::fastmath::db_to_gain(self.ramp[k]) * self.running;
                self.left[k] *= gain;
                self.right[k] *= gain;
                peak[0] = peak[0].max(self.left[k].abs());
                peak[1] = peak[1].max(self.right[k].abs());
            }
            at = end;
        }
        shared.meters.push(peak[0], peak[1]);
        let channels = ctx.io().num_channels();
        if channels == 1 {
            for (k, v) in ctx.io().channel_mut(0).iter_mut().enumerate() {
                *v = (self.left[k] + self.right[k]) * 0.5;
            }
        } else {
            if channels > 0 {
                ctx.io().channel_mut(0).copy_from_slice(&self.left[..n]);
            }
            if channels > 1 {
                ctx.io().channel_mut(1).copy_from_slice(&self.right[..n]);
            }
            for ch in 2..channels {
                ctx.io().channel_mut(ch).fill(0.);
            }
        }
        if n > 0 {
            let load = (start.elapsed().as_secs_f64() * ctx.sample_rate() / n as f64) as f32;
            self.load += 0.05 * (load - self.load);
            shared.meters.set_load(self.load);
        }
    }

    fn reset(&mut self) {
        if let Some(e) = &mut self.engine {
            e.reset();
        }
        self.running = 0.;
    }

    fn tail(&self) -> Tail {
        Tail::Infinite
    }
}

fn is_standalone(exe: Option<&std::path::Path>) -> bool {
    exe.and_then(std::path::Path::file_stem)
        .is_some_and(|stem| stem == "Patch Canvas")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod engine_tests;
#[cfg(all(test, feature = "alloc-check"))]
#[global_allocator]
static ALLOC: ferritron::testing::AllocGuard = ferritron::testing::AllocGuard;
