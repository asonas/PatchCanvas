use crate::catalogue::{ModuleSpec, ParamKind};

pub const WAVES: [&str; 4] = [
    "waveform_sine",
    "waveform_triangle",
    "waveform_saw",
    "waveform_square",
];
pub const MODES: [&str; 3] = ["mode_lowpass", "mode_highpass", "mode_bandpass"];
pub const NUMBERS: [&str; 8] = [
    "number_1", "number_2", "number_3", "number_4", "number_5", "number_6", "number_7", "number_8",
];

#[derive(Debug)]
pub struct Cell {
    pub icon: &'static str,
    pub unit: f64,
    pub text: String,
    pub choices: &'static [&'static str],
    pub selected: usize,
    pub both: bool,
}
/// The legacy tile only draws the length and the first eight steps.
pub(crate) fn cell_count(spec: &ModuleSpec) -> usize {
    if spec.kind == "sequencer" {
        9
    } else {
        spec.params.len()
    }
}

pub fn cells(spec: &ModuleSpec, values: &[f32]) -> Vec<Cell> {
    spec.params
        .iter()
        .take(cell_count(spec))
        .enumerate()
        .map(|(i, param)| {
            let value = values.get(i).copied().unwrap_or(param.default);
            let selected = value.round().max(0.0) as usize;
            let choices: &'static [&'static str] = match param.key {
                "waveform" => &WAVES,
                "mode" => &MODES,
                "number" => &NUMBERS,
                "color" => &["color", "color"],
                _ => &[],
            };
            let icon = if !choices.is_empty() {
                choices[selected.min(choices.len() - 1)]
            } else {
                match param.key {
                    "scale" | "amount" => "amount",
                    "depth" => "amplitude",
                    "level" => "speaker_small",
                    "level_1" => "number_1",
                    "level_2" => "number_2",
                    "level_3" => "number_3",
                    "level_4" => "number_4",
                    "step_1" => "number_1",
                    "step_2" => "number_2",
                    "step_3" => "number_3",
                    "step_4" => "number_4",
                    "step_5" => "number_5",
                    "step_6" => "number_6",
                    "step_7" => "number_7",
                    "step_8" => "number_8",
                    key => key,
                }
            };
            let both = matches!(param.kind,ParamKind::Number{min,max,..} if min<0.0 && min == -max);
            Cell {
                icon,
                unit: param.to_unit(value) as f64,
                text: param.display(value),
                choices,
                selected,
                both,
            }
        })
        .collect()
}
