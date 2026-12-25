use crate::patch::Patch;

#[derive(Default)]
pub struct Link;

impl Link {
    pub fn new() -> Self {
        Self
    }
    pub fn apply(&self, _patch: &Patch) {}
    pub fn configure(&self, _sample_rate: f64) {}
    pub fn collect(&self) {}
}
