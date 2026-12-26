//! Bundled presets, parsed once outside the audio thread.
use crate::{catalogue::Text, patch::Patch};
use std::sync::{Arc, OnceLock};

pub struct Preset {
    pub id: &'static str,
    pub name: Text,
    pub text: &'static str,
    patch: OnceLock<Arc<Patch>>,
}
impl Preset {
    pub fn patch(&self) -> Arc<Patch> {
        self.patch
            .get_or_init(|| Arc::new(Patch::parse(self.text).expect("bundled preset")))
            .clone()
    }
}
/// The preset of a new instance: echo_pluck.
pub const START: usize = 5;

pub static PRESETS: [Preset; 11] = [
    Preset {
        id: "bass",
        name: Text {
            en: "Bass",
            ja: "ベース",
        },
        text: include_str!("../patches/bass.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "synth",
        name: Text {
            en: "Synth",
            ja: "シンセ",
        },
        text: include_str!("../patches/synth.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "chord",
        name: Text {
            en: "Chord",
            ja: "コード",
        },
        text: include_str!("../patches/chord.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "pad",
        name: Text {
            en: "Pad",
            ja: "パッド",
        },
        text: include_str!("../patches/pad.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "song",
        name: Text {
            en: "Song",
            ja: "曲",
        },
        text: include_str!("../patches/song.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "echo_pluck",
        name: Text {
            en: "Echo pluck",
            ja: "こだま",
        },
        text: include_str!("../patches/echo_pluck.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "acid_steps",
        name: Text {
            en: "Acid steps",
            ja: "アシッド",
        },
        text: include_str!("../patches/acid_steps.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "wind",
        name: Text {
            en: "Wind",
            ja: "風",
        },
        text: include_str!("../patches/wind.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "midi_lead",
        name: Text {
            en: "Keyboard lead",
            ja: "鍵盤で弾くリード",
        },
        text: include_str!("../patches/midi_lead.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "feedback_drone",
        name: Text {
            en: "Feedback drone",
            ja: "持続音",
        },
        text: include_str!("../patches/feedback_drone.patch"),
        patch: OnceLock::new(),
    },
    Preset {
        id: "macro_sweep",
        name: Text {
            en: "Macro sweep",
            ja: "つまみで動かす音",
        },
        text: include_str!("../patches/macro_sweep.patch"),
        patch: OnceLock::new(),
    },
];
