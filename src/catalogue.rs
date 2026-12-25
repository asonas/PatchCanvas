#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Audio,
    Control,
    Gate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Source,
    Control,
    Shape,
    Output,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Text {
    pub en: &'static str,
    pub ja: &'static str,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ModuleSpec {
    pub kind: &'static str,
    pub title: &'static str,
    pub group: Group,
    pub help: Text,
    pub params: &'static [ParamSpec],
    pub inputs: &'static [PortSpec],
    pub outputs: &'static [PortSpec],
}
#[derive(Clone, Debug, PartialEq)]
pub struct PortSpec {
    pub signal: Signal,
    pub key: &'static str,
    pub help: Text,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ParamSpec {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: ParamKind,
    pub default: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    Number {
        min: f32,
        max: f32,
        unit: &'static str,
        log: bool,
        step: f32,
    },
    Choice(&'static [&'static str]),
}
pub static CATALOGUE: &[ModuleSpec] = &[
    ModuleSpec {
        kind: "oscillator",
        title: "OSCILLATOR",
        group: Group::Source,
        help: Text {
            en: "Generates a band-limited waveform. Frequency is set in Hz and modulated exponentially through the pitch CV input.",
            ja: "帯域制限した波形を生成します。周波数は Hz で指定し、pitch CV で指数変調します。",
        },
        params: &[
            ParamSpec {
                key: "waveform",
                name: "Waveform",
                kind: ParamKind::Choice(&["sine", "triangle", "saw", "square"]),
                default: 2.0,
            },
            ParamSpec {
                key: "frequency",
                name: "Frequency",
                kind: ParamKind::Number {
                    min: 20.0,
                    max: 20000.0,
                    unit: "Hz",
                    log: true,
                    step: 0.0,
                },
                default: 220.0,
            },
            ParamSpec {
                key: "amplitude",
                name: "Amplitude",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.25,
            },
        ],
        inputs: &[PortSpec {
            signal: Signal::Control,
            key: "pitch_cv",
            help: Text {
                en: "Pitch in octaves; 1.0 raises pitch by one octave.",
                ja: "オクターブ単位。1.0 で 1 オクターブ上。",
            },
        }],
        outputs: &[PortSpec {
            signal: Signal::Audio,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "noise",
        title: "NOISE",
        group: Group::Source,
        help: Text {
            en: "Generates white or pink noise.",
            ja: "白色またはピンクノイズを生成します。",
        },
        params: &[
            ParamSpec {
                key: "color",
                name: "Color",
                kind: ParamKind::Choice(&["white", "pink"]),
                default: 0.0,
            },
            ParamSpec {
                key: "amplitude",
                name: "Amplitude",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.25,
            },
        ],
        inputs: &[],
        outputs: &[PortSpec {
            signal: Signal::Audio,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "midi_input",
        title: "MIDI_INPUT",
        group: Group::Control,
        help: Text {
            en: "Converts MIDI notes to pitch, gate and velocity. A3 (MIDI 57, 220 Hz) is zero octaves.",
            ja: "MIDI を音高、ゲート、ベロシティへ変換します。A3（MIDI 57、220 Hz）が 0 オクターブです。",
        },
        params: &[ParamSpec {
            key: "glide",
            name: "Glide",
            kind: ParamKind::Number {
                min: 0.0,
                max: 2.0,
                unit: "s",
                log: false,
                step: 0.0,
            },
            default: 0.0,
        }],
        inputs: &[],
        outputs: &[
            PortSpec {
                signal: Signal::Control,
                key: "pitch_cv",
                help: Text {
                    en: "Pitch in octaves; 1.0 raises pitch by one octave.",
                    ja: "オクターブ単位。1.0 で 1 オクターブ上。",
                },
            },
            PortSpec {
                signal: Signal::Gate,
                key: "gate",
                help: Text {
                    en: "Gate: zero or one.",
                    ja: "ゲート。0 または 1。",
                },
            },
            PortSpec {
                signal: Signal::Control,
                key: "velocity",
                help: Text {
                    en: "MIDI velocity, zero to one.",
                    ja: "MIDI ベロシティ。0〜1。",
                },
            },
        ],
    },
    ModuleSpec {
        kind: "macro",
        title: "MACRO",
        group: Group::Control,
        help: Text {
            en: "Outputs a DAW Macro 1–8 value, scaled and offset.",
            ja: "DAW の Macro 1〜8 の値に倍率とオフセットを適用します。",
        },
        params: &[
            ParamSpec {
                key: "number",
                name: "Number",
                kind: ParamKind::Choice(&["1", "2", "3", "4", "5", "6", "7", "8"]),
                default: 0.0,
            },
            ParamSpec {
                key: "scale",
                name: "Scale",
                kind: ParamKind::Number {
                    min: -10.0,
                    max: 10.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
            ParamSpec {
                key: "offset",
                name: "Offset",
                kind: ParamKind::Number {
                    min: -10.0,
                    max: 10.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.0,
            },
        ],
        inputs: &[],
        outputs: &[PortSpec {
            signal: Signal::Control,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "clock",
        title: "CLOCK",
        group: Group::Control,
        help: Text {
            en: "Generates a periodic gate. Width is its duty cycle.",
            ja: "周期的なゲートを生成します。Width はオンの割合です。",
        },
        params: &[
            ParamSpec {
                key: "rate",
                name: "Rate",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 50.0,
                    unit: "Hz",
                    log: true,
                    step: 0.0,
                },
                default: 2.0,
            },
            ParamSpec {
                key: "width",
                name: "Width",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 0.99,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.25,
            },
        ],
        inputs: &[],
        outputs: &[PortSpec {
            signal: Signal::Gate,
            key: "gate",
            help: Text {
                en: "Gate: zero or one.",
                ja: "ゲート。0 または 1。",
            },
        }],
    },
    ModuleSpec {
        kind: "sequencer",
        title: "SEQUENCER",
        group: Group::Control,
        help: Text {
            en: "Advances one step at each rising clock edge. Step values are semitones.",
            ja: "clock の立ち上がりごとに次の段へ進みます。各段の値は半音単位です。",
        },
        params: &[
            ParamSpec {
                key: "steps",
                name: "Steps",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 8.0,
                    unit: "",
                    log: false,
                    step: 1.0,
                },
                default: 8.0,
            },
            ParamSpec {
                key: "step_1",
                name: "Step 1",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
            ParamSpec {
                key: "step_2",
                name: "Step 2",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
            ParamSpec {
                key: "step_3",
                name: "Step 3",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
            ParamSpec {
                key: "step_4",
                name: "Step 4",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
            ParamSpec {
                key: "step_5",
                name: "Step 5",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
            ParamSpec {
                key: "step_6",
                name: "Step 6",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
            ParamSpec {
                key: "step_7",
                name: "Step 7",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
            ParamSpec {
                key: "step_8",
                name: "Step 8",
                kind: ParamKind::Number {
                    min: -36.0,
                    max: 36.0,
                    unit: "st",
                    log: false,
                    step: 1.0,
                },
                default: 0.0,
            },
        ],
        inputs: &[PortSpec {
            signal: Signal::Gate,
            key: "clock",
            help: Text {
                en: "Advance on a rising edge.",
                ja: "立ち上がりで次の段へ。",
            },
        }],
        outputs: &[PortSpec {
            signal: Signal::Control,
            key: "pitch_cv",
            help: Text {
                en: "Pitch in octaves; 1.0 raises pitch by one octave.",
                ja: "オクターブ単位。1.0 で 1 オクターブ上。",
            },
        }],
    },
    ModuleSpec {
        kind: "lfo",
        title: "LFO",
        group: Group::Control,
        help: Text {
            en: "Generates a low-frequency modulation waveform.",
            ja: "低周波の変調波形を生成します。",
        },
        params: &[
            ParamSpec {
                key: "rate",
                name: "Rate",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 50.0,
                    unit: "Hz",
                    log: true,
                    step: 0.0,
                },
                default: 0.5,
            },
            ParamSpec {
                key: "waveform",
                name: "Waveform",
                kind: ParamKind::Choice(&["sine", "triangle", "saw", "square"]),
                default: 0.0,
            },
            ParamSpec {
                key: "depth",
                name: "Depth",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
            ParamSpec {
                key: "offset",
                name: "Offset",
                kind: ParamKind::Number {
                    min: -10.0,
                    max: 10.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.0,
            },
        ],
        inputs: &[],
        outputs: &[PortSpec {
            signal: Signal::Control,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "adsr_envelope",
        title: "ADSR_ENVELOPE",
        group: Group::Control,
        help: Text {
            en: "Generates an attack, decay, sustain and release envelope from a gate.",
            ja: "ゲートから ADSR エンベロープを生成します。",
        },
        params: &[
            ParamSpec {
                key: "attack",
                name: "Attack",
                kind: ParamKind::Number {
                    min: 0.001,
                    max: 10.0,
                    unit: "s",
                    log: true,
                    step: 0.0,
                },
                default: 0.005,
            },
            ParamSpec {
                key: "decay",
                name: "Decay",
                kind: ParamKind::Number {
                    min: 0.001,
                    max: 10.0,
                    unit: "s",
                    log: true,
                    step: 0.0,
                },
                default: 0.12,
            },
            ParamSpec {
                key: "sustain",
                name: "Sustain",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.25,
            },
            ParamSpec {
                key: "release",
                name: "Release",
                kind: ParamKind::Number {
                    min: 0.001,
                    max: 10.0,
                    unit: "s",
                    log: true,
                    step: 0.0,
                },
                default: 0.15,
            },
        ],
        inputs: &[PortSpec {
            signal: Signal::Gate,
            key: "gate",
            help: Text {
                en: "Gate: zero or one.",
                ja: "ゲート。0 または 1。",
            },
        }],
        outputs: &[PortSpec {
            signal: Signal::Control,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "scale",
        title: "SCALE",
        group: Group::Control,
        help: Text {
            en: "Multiplies the input by Amount and adds Offset.",
            ja: "入力に Amount を掛け、Offset を加えます。",
        },
        params: &[
            ParamSpec {
                key: "amount",
                name: "Amount",
                kind: ParamKind::Number {
                    min: -10.0,
                    max: 10.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
            ParamSpec {
                key: "offset",
                name: "Offset",
                kind: ParamKind::Number {
                    min: -10.0,
                    max: 10.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.0,
            },
        ],
        inputs: &[PortSpec {
            signal: Signal::Control,
            key: "in",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
        outputs: &[PortSpec {
            signal: Signal::Control,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "filter",
        title: "FILTER",
        group: Group::Shape,
        help: Text {
            en: "Resonant filter with lowpass, highpass and bandpass modes. Cutoff can be modulated through the cutoff CV input.",
            ja: "共振付きのローパス、ハイパス、バンドパスフィルターです。cutoff CV でカットオフを変調できます。",
        },
        params: &[
            ParamSpec {
                key: "mode",
                name: "Mode",
                kind: ParamKind::Choice(&["lowpass", "highpass", "bandpass"]),
                default: 0.0,
            },
            ParamSpec {
                key: "cutoff",
                name: "Cutoff",
                kind: ParamKind::Number {
                    min: 20.0,
                    max: 20000.0,
                    unit: "Hz",
                    log: true,
                    step: 0.0,
                },
                default: 800.0,
            },
            ParamSpec {
                key: "resonance",
                name: "Resonance",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.4,
            },
        ],
        inputs: &[
            PortSpec {
                signal: Signal::Audio,
                key: "in",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
            PortSpec {
                signal: Signal::Control,
                key: "cutoff_cv",
                help: Text {
                    en: "Cutoff modulation in octaves.",
                    ja: "オクターブ単位のカットオフ変調。",
                },
            },
        ],
        outputs: &[PortSpec {
            signal: Signal::Audio,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "vca",
        title: "VCA",
        group: Group::Shape,
        help: Text {
            en: "Outputs in × (Gain + cv).",
            ja: "in × (Gain + cv) を出力します。",
        },
        params: &[ParamSpec {
            key: "gain",
            name: "Gain",
            kind: ParamKind::Number {
                min: 0.0,
                max: 2.0,
                unit: "",
                log: false,
                step: 0.0,
            },
            default: 0.0,
        }],
        inputs: &[
            PortSpec {
                signal: Signal::Audio,
                key: "in",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
            PortSpec {
                signal: Signal::Control,
                key: "cv",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
        ],
        outputs: &[PortSpec {
            signal: Signal::Audio,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "mixer",
        title: "MIXER",
        group: Group::Shape,
        help: Text {
            en: "Sums four inputs with individual levels.",
            ja: "4 入力を個別の音量で足し合わせます。",
        },
        params: &[
            ParamSpec {
                key: "level_1",
                name: "Level 1",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
            ParamSpec {
                key: "level_2",
                name: "Level 2",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
            ParamSpec {
                key: "level_3",
                name: "Level 3",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
            ParamSpec {
                key: "level_4",
                name: "Level 4",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
        ],
        inputs: &[
            PortSpec {
                signal: Signal::Audio,
                key: "in1",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
            PortSpec {
                signal: Signal::Audio,
                key: "in2",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
            PortSpec {
                signal: Signal::Audio,
                key: "in3",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
            PortSpec {
                signal: Signal::Audio,
                key: "in4",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
        ],
        outputs: &[PortSpec {
            signal: Signal::Audio,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "drive",
        title: "DRIVE",
        group: Group::Shape,
        help: Text {
            en: "Applies distortion with a dry/wet mix.",
            ja: "歪みを加え、原音と混ぜます。",
        },
        params: &[
            ParamSpec {
                key: "drive",
                name: "Drive",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 36.0,
                    unit: "dB",
                    log: false,
                    step: 0.0,
                },
                default: 12.0,
            },
            ParamSpec {
                key: "mix",
                name: "Mix",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 1.0,
            },
        ],
        inputs: &[PortSpec {
            signal: Signal::Audio,
            key: "in",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
        outputs: &[PortSpec {
            signal: Signal::Audio,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "delay",
        title: "DELAY",
        group: Group::Shape,
        help: Text {
            en: "Delays the input with feedback and a dry/wet mix.",
            ja: "入力を遅らせ、フィードバックと原音を混ぜます。",
        },
        params: &[
            ParamSpec {
                key: "time",
                name: "Time",
                kind: ParamKind::Number {
                    min: 0.001,
                    max: 2.0,
                    unit: "s",
                    log: true,
                    step: 0.0,
                },
                default: 0.22,
            },
            ParamSpec {
                key: "feedback",
                name: "Feedback",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 0.95,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.35,
            },
            ParamSpec {
                key: "mix",
                name: "Mix",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.35,
            },
        ],
        inputs: &[PortSpec {
            signal: Signal::Audio,
            key: "in",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
        outputs: &[PortSpec {
            signal: Signal::Audio,
            key: "out",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
    },
    ModuleSpec {
        kind: "reverb",
        title: "REVERB",
        group: Group::Shape,
        help: Text {
            en: "Produces a stereo reverberation.",
            ja: "ステレオの残響を生成します。",
        },
        params: &[
            ParamSpec {
                key: "size",
                name: "Size",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.5,
            },
            ParamSpec {
                key: "damping",
                name: "Damping",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.5,
            },
            ParamSpec {
                key: "mix",
                name: "Mix",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    unit: "",
                    log: false,
                    step: 0.0,
                },
                default: 0.3,
            },
        ],
        inputs: &[PortSpec {
            signal: Signal::Audio,
            key: "in",
            help: Text {
                en: "Audio or control signal.",
                ja: "音声または制御信号。",
            },
        }],
        outputs: &[
            PortSpec {
                signal: Signal::Audio,
                key: "left",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
            PortSpec {
                signal: Signal::Audio,
                key: "right",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
        ],
    },
    ModuleSpec {
        kind: "output",
        title: "OUTPUT",
        group: Group::Output,
        help: Text {
            en: "Sends audio to the host. A connected left input alone feeds both sides.",
            ja: "ホストへ音を出力します。left だけに接続すると左右へ出ます。",
        },
        params: &[ParamSpec {
            key: "level",
            name: "Level",
            kind: ParamKind::Number {
                min: -60.0,
                max: 12.0,
                unit: "dB",
                log: false,
                step: 0.0,
            },
            default: 0.0,
        }],
        inputs: &[
            PortSpec {
                signal: Signal::Audio,
                key: "left",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
            PortSpec {
                signal: Signal::Audio,
                key: "right",
                help: Text {
                    en: "Audio or control signal.",
                    ja: "音声または制御信号。",
                },
            },
        ],
        outputs: &[],
    },
];
pub fn spec(kind: &str) -> Option<&'static ModuleSpec> {
    CATALOGUE.iter().find(|s| s.kind == kind)
}

pub(crate) fn number(v: f32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let places = (3 - v.abs().log10().floor() as i32).max(0) as usize;
    let s = format!("{v:.places$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}
fn rounded(v: f32) -> f32 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let factor = 10f64.powi(3 - (v.abs() as f64).log10().floor() as i32);
    (((v as f64 * factor).round()) / factor) as f32
}
impl ParamSpec {
    pub fn clamp(&self, v: f32) -> f32 {
        let v = if v.is_nan() { self.default } else { v };
        match self.kind {
            ParamKind::Choice(c) => v.round().clamp(0.0, (c.len() - 1) as f32),
            ParamKind::Number { min, max, step, .. } => {
                let v = v.clamp(min, max);
                let v = if step > 0.0 {
                    min + ((v - min) / step).round() * step
                } else {
                    v
                };
                rounded(v).clamp(min, max)
            }
        }
    }
    pub fn to_unit(&self, v: f32) -> f32 {
        let v = self.clamp(v);
        match self.kind {
            ParamKind::Choice(c) => v / (c.len() - 1) as f32,
            ParamKind::Number { min, max, log, .. } => {
                if log {
                    (v / min).ln() / (max / min).ln()
                } else {
                    (v - min) / (max - min)
                }
            }
        }
    }
    pub fn from_unit(&self, t: f32) -> f32 {
        let t = if t.is_nan() {
            self.to_unit(self.default)
        } else {
            t.clamp(0.0, 1.0)
        };
        self.clamp(match self.kind {
            ParamKind::Choice(c) => t * (c.len() - 1) as f32,
            ParamKind::Number { min, max, log, .. } => {
                if log {
                    min * (max / min).powf(t)
                } else {
                    min + t * (max - min)
                }
            }
        })
    }
    pub fn display(&self, v: f32) -> String {
        let v = self.clamp(v);
        match self.kind {
            ParamKind::Choice(c) => c[v as usize].into(),
            ParamKind::Number { unit, .. } => {
                let s = number(v);
                if unit.is_empty() {
                    s
                } else {
                    format!("{s} {unit}")
                }
            }
        }
    }
    pub fn parse(&self, text: &str) -> Option<f32> {
        let text = text.trim();
        if let ParamKind::Choice(c) = self.kind
            && let Some(i) = c.iter().position(|s| s.eq_ignore_ascii_case(text))
        {
            return Some(i as f32);
        }
        let (min, max, unit) = match self.kind {
            ParamKind::Choice(c) => (0.0, (c.len() - 1) as f32, ""),
            ParamKind::Number { min, max, unit, .. } => (min, max, unit),
        };
        let mut raw = text;
        let mut multiplier = 1.0;
        if unit == "s" && raw.ends_with("ms") {
            raw = raw.trim_end_matches("ms").trim();
            multiplier = 0.001;
        } else if !unit.is_empty() {
            raw = raw.strip_suffix(unit).unwrap_or(raw).trim();
        }
        if let Some(v) = raw.strip_suffix('k') {
            raw = v.trim();
            multiplier *= 1000.0;
        }
        let v = raw.parse::<f32>().ok()? * multiplier;
        if !v.is_finite() || v < min || v > max {
            None
        } else {
            Some(self.clamp(v))
        }
    }
}
