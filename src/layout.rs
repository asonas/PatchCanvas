use crate::{catalogue::ModuleSpec, patch::Patch};
// The patch parser uses file units for overlap recovery.
pub fn size(_spec: &ModuleSpec) -> [f32; 2] {
    [
        crate::look::paint::TILE as f32 * 2.0,
        crate::look::paint::TALL as f32 * 2.0,
    ]
}
pub fn bounds(patch: &Patch) -> Option<[f32; 4]> {
    if patch.modules.is_empty() {
        return None;
    }
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for m in &patch.modules {
        let b = crate::look::paint::Place::module(m, (0.0, 0.0), 1.0);
        let at = [b.x as f32, b.y as f32];
        let end = [b.r as f32, b.b as f32];
        for i in 0..2 {
            lo[i] = lo[i].min(at[i]);
            hi[i] = hi[i].max(end[i]);
        }
    }
    Some([lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]])
}
pub fn arrange(p: &mut Patch) {
    let feedback = p.feedback_cables();
    let n = p.modules.len();
    let mut depth = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for (c, &skip) in p.cables.iter().zip(&feedback) {
            if skip {
                continue;
            }
            let a = p
                .modules
                .iter()
                .position(|m| m.id == c.from.module)
                .unwrap();
            let b = p.modules.iter().position(|m| m.id == c.to.module).unwrap();
            if depth[b] < depth[a] + 1 {
                depth[b] = depth[a] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut heights = vec![0.0f32; depth.iter().copied().max().unwrap_or(0) + 1];
    for &d in &depth {
        heights[d] += 184.0;
    }
    for h in &mut heights {
        *h = (*h - 48.0).max(0.0);
    }
    let max = heights.iter().copied().fold(0.0, f32::max);
    let mut y: Vec<_> = heights.iter().map(|h| (max - h) / 2.0).collect();
    for (m, &d) in p.modules.iter_mut().zip(&depth) {
        m.at = [d as f32 * 208.0, y[d]];
        y[d] += 184.0;
    }
}
