pub mod catalogue;
pub mod document;
pub mod editor;
pub mod engine;
pub mod layout;
pub mod patch;
pub use ferritron_graph;

use document::Document;
use editor::Editor;
use ferritron::{gpu_view::FngAdapter, prelude::*};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

pub struct Shared {
    pub document: Document,
    pub link: Arc<engine::Link>,
    pub meters: Meters,
    restore: std::sync::Mutex<u64>,
}
impl Shared {
    pub fn sync_restore(&self, instance: &ferritron::InstanceHandle) -> Result<(), String> {
        let mut revision = self.restore.lock().unwrap();
        let current = instance.restore_revision();
        if current != *revision {
            if let Some(text) = instance.store().get_str("patch") {
                self.document.from_state(&text)?;
            }
            *revision = current;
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
    restore_revision: u64,
}
#[ferritron::plugin]
impl Process for PatchCanvas {
    fn init(&mut self, instance: &ferritron::InstanceHandle) {
        let link = Arc::new(engine::Link::new());
        let document = Document::new(link.clone());
        let handle = instance.clone();
        document.on_change(move |text| handle.store().set("patch", text.as_bytes()));
        instance.store().set("patch", document.to_state());
        let shared = Arc::new(Shared {
            document,
            link,
            meters: Meters::default(),
            restore: std::sync::Mutex::new(instance.restore_revision()),
        });
        let weak = Arc::downgrade(&shared);
        instance.on_notify(move |_, instance| {
            if let Some(s) = weak.upgrade() {
                let _ = s.sync_restore(instance);
            }
        });
        instance.attach(shared.clone());
        self.shared = Some(shared);
    }
    fn activate(&mut self, setup: &Setup) {
        if let Some(s) = &self.shared {
            s.link.configure(setup.sample_rate);
        }
    }
    fn process(&mut self, ctx: &mut Context) {
        let revision = ctx.instance().restore_revision();
        if revision != self.restore_revision && ctx.instance().notify(1) {
            self.restore_revision = revision;
        }
        ctx.io().for_each_sample(|s| *s = 0.0);
    }
    fn tail(&self) -> Tail {
        Tail::Infinite
    }
}

#[cfg(test)]
mod tests;
