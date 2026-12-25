use crate::{
    catalogue::ModuleSpec,
    patch::{Module, Patch},
};
pub const WIDTH: f32 = 180.0;
pub const TEXT_MARGIN: f32 = 10.0;
pub fn title_y() -> f32 {
    17.0
}
pub fn param_y(i: usize) -> f32 {
    36.0 + i as f32 * 14.0
}
pub fn port_y(spec: &ModuleSpec, i: usize) -> f32 {
    (if spec.params.is_empty() {
        title_y()
    } else {
        param_y(spec.params.len() - 1)
    }) + 19.0
        + i as f32 * 14.0
}
pub fn size(spec: &ModuleSpec) -> [f32; 2] {
    let rows = spec.inputs.len().max(spec.outputs.len());
    [
        WIDTH,
        if rows == 0 {
            if spec.params.is_empty() {
                title_y() + 14.0
            } else {
                param_y(spec.params.len() - 1) + 14.0
            }
        } else {
            port_y(spec, rows - 1) + 14.0
        },
    ]
}
pub fn input_at(module: &Module, i: usize) -> [f32; 2] {
    [module.at[0], module.at[1] + port_y(module.spec, i)]
}
pub fn output_at(module: &Module, i: usize) -> [f32; 2] {
    [module.at[0] + WIDTH, module.at[1] + port_y(module.spec, i)]
}
pub fn bounds(patch: &Patch) -> Option<[f32; 4]> {
    if patch.modules.is_empty() {
        return None;
    }
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for m in &patch.modules {
        let s = size(m.spec);
        for i in 0..2 {
            lo[i] = lo[i].min(m.at[i]);
            hi[i] = hi[i].max(m.at[i] + s[i]);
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
    for (m, &d) in p.modules.iter().zip(&depth) {
        heights[d] += size(m.spec)[1] + 36.0;
    }
    for h in &mut heights {
        *h = (*h - 36.0).max(0.0);
    }
    let max = heights.iter().copied().fold(0.0, f32::max);
    let mut y: Vec<_> = heights.iter().map(|h| (max - h) / 2.0).collect();
    for (m, &d) in p.modules.iter_mut().zip(&depth) {
        m.at = [d as f32 * 256.0, y[d]];
        y[d] += size(m.spec)[1] + 36.0;
    }
}
