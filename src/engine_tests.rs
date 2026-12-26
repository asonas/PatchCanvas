use crate::{
    catalogue::spec,
    dsp::Synth,
    engine::{Block, Engine, Link, Note, Values},
    patch::Patch,
};
use std::sync::{Arc, atomic::AtomicU32};
fn patch(body: &str) -> Patch {
    Patch::parse(&format!("name='test'\n{body}")).unwrap()
}

fn simple() -> Patch {
    patch(
        "cables=['osc.out -> out.left']\n[modules.osc]\ntype='oscillator'\nwaveform='sine'\n[modules.out]\ntype='output'",
    )
}

#[test]
fn trace_peaks_survive_until_taken_and_rebuilds_keep_identity() {
    let mut p = simple();
    let link = Arc::new(Link::new());
    link.apply(&p);
    let trace = link.trace("osc", "oscillator").unwrap();
    let output = link.trace("out", "output").unwrap();
    assert!(link.trace("osc", "lfo").is_none());
    assert_eq!(trace.take(), None);
    let mut engine = Engine::new(link.clone());
    let (mut left, mut right) = ([0.; 1024], [0.; 1024]);
    engine.process(Block {
        notes: &[],
        macros: [0.; 8],
        left: &mut left,
        right: &mut right,
    });
    let amplitude = p.modules.iter().find(|m| m.id == "osc").unwrap().values[2];
    let activity = trace.take().unwrap();
    assert!((activity.peak[0].abs() - amplitude).abs() < 0.001);
    assert_eq!(activity.show, 0.);
    assert_eq!(trace.take(), None);
    let final_peak = output.take().unwrap();
    assert_eq!(final_peak.peak[0], final_peak.peak[1]);
    assert!(
        (final_peak.peak[0].abs() - left.iter().map(|v| v.abs()).fold(0., f32::max)).abs() < 0.0001
    );
    p.add("noise", [0., 0.]);
    link.apply(&p);
    assert!(Arc::ptr_eq(
        &trace,
        &link.trace("osc", "oscillator").unwrap()
    ));
    engine.process(Block {
        notes: &[],
        macros: [0.; 8],
        left: &mut left,
        right: &mut right,
    });
    assert!(trace.take().is_some());
}

#[test]
fn trace_short_gate_survives_many_chunks() {
    let p = patch(
        "cables=['m.gate -> out.left']\n[modules.m]\ntype='midi_input'\n[modules.out]\ntype='output'",
    );
    let link = Arc::new(Link::new());
    link.apply(&p);
    let trace = link.trace("m", "midi_input").unwrap();
    let mut engine = Engine::new(link);
    let notes = [
        Note {
            key: 60,
            on: true,
            velocity: 1.,
            offset: 0,
        },
        Note {
            key: 60,
            on: false,
            velocity: 0.,
            offset: 1,
        },
    ];
    let (mut left, mut right) = ([0.; 4096], [0.; 4096]);
    engine.process(Block {
        notes: &notes,
        macros: [0.; 8],
        left: &mut left,
        right: &mut right,
    });
    for _ in 0..5 {
        engine.process(Block {
            notes: &[],
            macros: [0.; 8],
            left: &mut left,
            right: &mut right,
        });
    }
    let activity = trace.take().unwrap();
    assert_eq!(activity.peak[1], 1.);
    assert_eq!(activity.show, 0.);
    assert_eq!(trace.take(), None);
}

#[test]
fn trace_keeps_signed_peak_and_skips_nonfinite_samples() {
    let p = patch(
        "cables=['m.out -> out.left']\n[modules.m]\ntype='macro'\n[modules.out]\ntype='output'",
    );
    let link = Arc::new(Link::new());
    link.apply(&p);
    let trace = link.trace("m", "macro").unwrap();
    let mut engine = Engine::new(link);
    let (mut left, mut right) = ([0.; 64], [0.; 64]);
    for value in [-0.75, 0.25, f32::NAN, f32::INFINITY] {
        engine.process(Block {
            notes: &[],
            macros: [value; 8],
            left: &mut left,
            right: &mut right,
        });
    }
    assert_eq!(trace.take().unwrap().peak, [-0.75, 0., 0.]);
    assert_eq!(trace.take(), None);
}

#[test]
fn dsp_show_reports_actual_state() {
    fn module(kind: &str, params: &[f32]) -> (Box<dyn crate::dsp::Dsp>, Values) {
        (
            Synth::create(spec(kind).unwrap(), 48000., false, params),
            Values(params.iter().map(|v| AtomicU32::new(v.to_bits())).collect()),
        )
    }
    fn tick(d: &mut dyn crate::dsp::Dsp, v: &Values, inputs: &[f32]) {
        let channels: Vec<_> = inputs.iter().map(std::slice::from_ref).collect();
        let (mut a, mut b, mut c) = ([0.], [0.], [0.]);
        d.process(v, &channels, &mut [&mut a, &mut b, &mut c]);
    }
    for (kind, params) in [("clock", vec![2., 0.5]), ("lfo", vec![2., 0., 1., 0.])] {
        let (mut d, v) = module(kind, &params);
        for _ in 0..12000 {
            tick(&mut *d, &v, &[]);
        }
        assert!((d.show() - 0.5).abs() < 0.00001, "{kind}: {}", d.show());
        d.reset();
        assert_eq!(d.show(), 0.);
    }
    let (mut d, v) = module("filter", &[0., 1000., 0.5]);
    tick(&mut *d, &v, &[0., 1.]);
    assert!((d.show() - 2000.).abs() < 0.5);
    let (mut d, v) = module("vca", &[0.5]);
    tick(&mut *d, &v, &[0., 0.75]);
    assert_eq!(d.show(), 1.25);
    tick(&mut *d, &v, &[0., -1.]);
    assert_eq!(d.show(), 0.);
    let (mut d, v) = module("sequencer", &[8., 0., 0., 0., 0., 0., 0., 0., 0.]);
    assert_eq!(d.show(), -1.);
    tick(&mut *d, &v, &[0.]);
    assert_eq!(d.show(), -1.);
    for _ in 0..3 {
        tick(&mut *d, &v, &[1.]);
        tick(&mut *d, &v, &[0.]);
    }
    assert_eq!(d.show(), 2.);
    d.reset();
    assert_eq!(d.show(), -1.);
    let (mut d, v) = module("midi_input", &[0.]);
    for key in [60, 64, 72] {
        d.note(&Note {
            key,
            on: true,
            velocity: 1.,
            ..Note::default()
        });
    }
    tick(&mut *d, &v, &[]);
    assert_eq!(d.show(), 17.);
    d.note(&Note {
        key: 60,
        on: false,
        ..Note::default()
    });
    tick(&mut *d, &v, &[]);
    assert_eq!(d.show(), 17.);
    d.note(&Note {
        key: 72,
        on: false,
        ..Note::default()
    });
    tick(&mut *d, &v, &[]);
    assert_eq!(d.show(), 16.);
    d.note(&Note {
        key: 64,
        on: false,
        ..Note::default()
    });
    tick(&mut *d, &v, &[]);
    assert_eq!(d.show(), 0.);
}

fn render(p: &Patch, size: usize, len: usize) -> Vec<f32> {
    render_stereo(p, size, len).0
}

fn render_stereo(p: &Patch, size: usize, len: usize) -> (Vec<f32>, Vec<f32>) {
    let link = Arc::new(Link::new());
    link.apply(p);
    let mut e = Engine::new(link);
    let mut l = vec![0.; len];
    let mut r = vec![0.; len];
    for (index, (l, r)) in l.chunks_mut(size).zip(r.chunks_mut(size)).enumerate() {
        let note = [Note {
            offset: 0,
            key: 57,
            velocity: 0.8,
            on: true,
        }];
        e.process(Block {
            notes: if index == 0 { &note } else { &[] },
            macros: [0.; 8],
            left: l,
            right: r,
        });
    }
    assert!(r.iter().all(|x| x.is_finite()));
    (l, r)
}

fn dsp(kind: &str, values: &[f32], input: &[Vec<f32>], n: usize) -> Vec<Vec<f32>> {
    let s = spec(kind).unwrap();
    let mut d = Synth::create(s, 48000., false, values);
    let v = Values(values.iter().map(|x| AtomicU32::new(x.to_bits())).collect());
    let refs: Vec<_> = input.iter().map(Vec::as_slice).collect();
    let mut out = vec![vec![0.; n]; s.outputs.len().max(2)];
    let mut outs: Vec<_> = out
        .iter_mut()
        .take(if kind == "output" { 2 } else { s.outputs.len() })
        .map(Vec::as_mut_slice)
        .collect();
    d.process(&v, &refs, &mut outs);
    out
}

#[test]
fn pitch_and_block_sizes() {
    let p = simple();
    let a = render(&p, 64, 24000);
    let crossings = a.windows(2).filter(|w| w[0] <= 0. && w[1] > 0.).count();
    assert_eq!(crossings, 110);
    for block in [480, 512, 37] {
        let b = render(&p, block, 24000);
        assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4));
    }
    let n = 24000;
    let o = dsp("oscillator", &[0., 220., 0.25], &[vec![1.; n]], n);
    assert_eq!(
        o[0].windows(2).filter(|w| w[0] <= 0. && w[1] > 0.).count(),
        220
    );
}

#[test]
fn adsr_times_and_retrigger() {
    let n = 9600;
    let mut gate = vec![1.; n];
    gate[4800..].fill(0.);
    let out = dsp("adsr_envelope", &[0.01, 0.02, 0.25, 0.02], &[gate], n);
    assert!((out[0][479] - 1.).abs() < 0.001);
    assert!((out[0][1439] - 0.2575).abs() < 0.002);
    assert!((out[0][5759] - 0.0025).abs() < 0.0001);
}

#[test]
fn delay_impulse_and_sequencer() {
    let n = 2000;
    let mut impulse = vec![0.; n];
    impulse[0] = 1.;
    let out = dsp("delay", &[0.01, 0.5, 1.], &[impulse], n);
    assert!((out[0][480] - 1.).abs() < 0.001);
    assert!((out[0][960] - 0.5).abs() < 0.001);
    let out = dsp(
        "sequencer",
        &[3., 0., 7., 12., 0., 0., 0., 0., 0.],
        &[vec![0., 1., 1., 0., 1., 0., 1., 0., 1.]],
        9,
    );
    assert_eq!(
        &out[0][..9],
        &[0., 0., 0., 0., 7. / 12., 7. / 12., 1., 1., 0.]
    );
}

#[test]
fn sequencer_preserves_legacy_offsets_and_exact_rest_bits() {
    let original = Patch::parse(include_str!("../patches/bass.patch")).unwrap();
    let mut p = original.clone();
    let v = &p.module("bass_line").unwrap().values;
    assert_eq!(v.len(), 22);
    assert_eq!(&v[17..], &[0., 33., 0., 0., 0.]);
    for (i, value) in [
        (9, -36.),
        (16, 38.),
        (17, 65280.),
        (18, 59.),
        (19, 6.),
        (20, 1.),
        (21, 1.),
    ] {
        p.set_value("bass_line", i, value);
    }
    // Notes outside the active range and editor settings do not transpose old patches.
    assert_eq!(render(&original, 64, 48000), render(&p, 64, 48000));
    p.set_value("bass_line", 0, 16.);
    for mask in [0., 1., 32769., 65534., 65535.] {
        p.set_value("bass_line", 17, mask);
        let saved = Patch::parse(&p.to_text()).unwrap();
        assert_eq!(saved.module("bass_line").unwrap().values[17], mask);
        assert_eq!(saved, p);
    }
    let v = &p.module("bass_line").unwrap().values;
    assert_eq!((v[0], v[9], v[16]), (16., -36., 38.));
}

#[test]
fn sequencer_visits_all_sixteen_steps_and_wraps() {
    let mut values = [0.; 22];
    values[0] = 16.;
    values[16] = 38.;
    let gate = [1., 0.].repeat(17);
    let cv = dsp("sequencer", &values, &[gate], 34);
    assert_eq!(&cv[0][..30], &[0.; 30]);
    assert_eq!(&cv[0][30..], &[38. / 12., 38. / 12., 0., 0.]);
}

#[test]
fn sequencer_seek_and_rests_take_effect_without_rebuilding() {
    fn block(e: &mut Engine, gate: f32) -> ([f32; 64], [f32; 64]) {
        let (mut l, mut r) = ([0.; 64], [0.; 64]);
        let data = Block {
            notes: &[],
            macros: [gate; 8],
            left: &mut l,
            right: &mut r,
        };
        #[cfg(feature = "alloc-check")]
        assert_eq!(ferritron::alloc_check::audio_scope(|| e.process(data)).1, 0);
        #[cfg(not(feature = "alloc-check"))]
        e.process(data);
        assert!(!e.had_nonfinite());
        (l, r)
    }
    let mut p = patch(
        r#"cables=['m.out -> s.clock','s.pitch_cv -> osc.pitch_cv','base.pitch_cv -> osc.pitch_cv',
        'osc.out -> out.left','s.pitch_cv -> out.right']
        [modules.m]
        type='macro'
        [modules.s]
        type='sequencer'
        steps=16
        step_16=12
        rest_mask=32768
        [modules.base]
        type='sequencer'
        [modules.osc]
        type='oscillator'
        waveform='sine'
        [modules.out]
        type='output'"#,
    );
    let link = Arc::new(Link::new());
    link.open(&p);
    let builds = link.build_count();
    let trace = link.trace("s", "sequencer").unwrap();
    let mut e = Engine::new(link.clone());
    assert!(!link.seek("osc", 1));
    assert!(!link.seek("gone", 0));
    assert!(!link.seek("s", 16));
    assert!(link.seek("s", 1));
    assert!(link.seek("s", 15));
    // Last seek wins even if it coincides with a rising clock edge.
    assert_eq!(block(&mut e, 1.), ([0.; 64], [0.; 64]));
    assert_eq!(trace.take().unwrap().show, 15.);
    assert_eq!(
        link.trace("base", "sequencer")
            .unwrap()
            .take()
            .unwrap()
            .show,
        -1.
    );
    p.set_value("s", 17, 0.);
    link.apply(&p);
    let (sound, cv) = block(&mut e, 0.);
    assert!(sound.iter().any(|x| x.abs() > 0.01));
    assert!(cv.iter().all(|x| (*x - 1.).abs() < 1e-5));
    // A zero semitone offset is still a sounding note.
    let (sound, cv) = block(&mut e, 1.);
    assert!(sound.iter().any(|x| x.abs() > 0.01));
    assert_eq!(cv, [0.; 64]);
    assert_eq!(trace.take().unwrap().show, 0.);
    p.set_value("base", 17, 1.);
    p.set_value("s", 0, 8.);
    link.apply(&p);
    assert!(link.seek("s", 15));
    assert_eq!(block(&mut e, 0.).0, [0.; 64]);
    assert_eq!(trace.take().unwrap().show, 7.);
    assert_eq!(link.build_count(), builds);
}

#[test]
fn rest_flag_follows_pitch_across_a_feedback_delay() {
    let p = patch(
        "cables=['osc.out -> s.clock','s.pitch_cv -> osc.pitch_cv','osc.out -> out.left']\n[modules.osc]\ntype='oscillator'\n[modules.s]\ntype='sequencer'\nsteps=1\nrest_mask=1\n[modules.out]\ntype='output'",
    );
    assert!(p.feedback_cables()[1]);
    let sound = render(&p, 37, 192);
    assert!(sound[..64].iter().any(|x| x.abs() > 0.01));
    assert!(sound[64..].iter().all(|x| *x == 0.));
}

#[test]
fn filter_band_rejection() {
    fn energy(mode: f32, f: f32) -> f32 {
        let n = 4096;
        let signal = (0..n)
            .map(|k| (std::f32::consts::TAU * f * k as f32 / 48000.).sin())
            .collect();
        let out = dsp("filter", &[mode, 1000., 0.2], &[signal, vec![0.; n]], n);
        out[0][1024..].iter().map(|x| x * x).sum::<f32>() / 3072.
    }
    assert!(energy(0., 100.) > energy(0., 10000.) * 100.);
    assert!(energy(1., 10000.) > energy(1., 100.) * 100.);
    assert!(energy(2., 1000.) > energy(2., 100.) * 10.);
    assert!(energy(2., 1000.) > energy(2., 10000.) * 10.);
}

#[test]
fn stereo_and_multiple_outputs() {
    let p = patch(
        "cables=['a.out -> out.left','b.out -> out.right','a.out -> second.left']\n[modules.a]\ntype='scale'\noffset=0.2\n[modules.b]\ntype='scale'\noffset=0.4\n[modules.out]\ntype='output'\n[modules.second]\ntype='output'",
    );
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut e = Engine::new(link.clone());
    let (mut l, mut r) = ([0.; 64], [0.; 64]);
    e.process(Block {
        notes: &[],
        macros: [0.; 8],
        left: &mut l,
        right: &mut r,
    });
    assert!((l[0] - 0.4).abs() < 1e-6);
    assert!((r[0] - 0.6).abs() < 1e-6);
    let output = link.trace("out", "output").unwrap().take().unwrap();
    assert!((output.peak[0] - 0.2).abs() < 1e-6);
    assert!((output.peak[1] - 0.4).abs() < 1e-6);
    let mut q = p.clone();
    q.cables.remove(1);
    link.apply(&q);
    e.process(Block {
        notes: &[],
        macros: [0.; 8],
        left: &mut l,
        right: &mut r,
    });
    for _ in 0..4 {
        e.process(Block {
            notes: &[],
            macros: [0.; 8],
            left: &mut l,
            right: &mut r,
        });
    }
    assert_eq!(l, r);
}

#[test]
fn values_do_not_rebuild_and_swaps_preserve_phase() {
    let mut p = simple();
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut e = Engine::new(link.clone());
    let (mut l, mut r) = ([0.; 64], [0.; 64]);
    e.process(Block {
        notes: &[],
        macros: [0.; 8],
        left: &mut l,
        right: &mut r,
    });
    let previous = l[63];
    p.add("noise", [0., 0.]);
    link.apply(&p);
    let count = link.build_count();
    e.process(Block {
        notes: &[],
        macros: [0.; 8],
        left: &mut l,
        right: &mut r,
    });
    assert_eq!(l[0], previous);
    assert!(l.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
    p.set_value("osc", 1, 440.);
    link.apply(&p);
    assert_eq!(count, link.build_count());
}

#[test]
fn notes_are_sample_accurate_and_last_priority() {
    let p = patch(
        "cables=['m.gate -> out.left','m.pitch_cv -> out.right']\n[modules.m]\ntype='midi_input'\n[modules.out]\ntype='output'",
    );
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut e = Engine::new(link);
    let (mut l, mut r) = ([0.; 64], [0.; 64]);
    let notes = [
        Note {
            offset: 7,
            key: 57,
            velocity: 0.8,
            on: true,
        },
        Note {
            offset: 21,
            key: 69,
            velocity: 0.5,
            on: true,
        },
        Note {
            offset: 39,
            key: 69,
            velocity: 0.,
            on: false,
        },
        Note {
            offset: 50,
            key: 57,
            velocity: 0.,
            on: false,
        },
    ];
    e.process(Block {
        notes: &notes,
        macros: [0.; 8],
        left: &mut l,
        right: &mut r,
    });
    assert!(l[..7].iter().all(|x| *x == 0.));
    assert_eq!(l[7], 1.);
    assert_eq!(l[21], 0.);
    assert_eq!(l[22], 1.);
    assert_eq!(r[21], 1.);
    assert_eq!(r[39], 0.);
    assert_eq!(l[50], 0.);
}

#[test]
fn examples_and_feedback_are_finite() {
    for preset in &crate::presets::PRESETS {
        let p = preset.patch();
        assert_eq!(p.name, preset.id);
        assert!(Arc::ptr_eq(&p, &preset.patch()));
        assert_eq!(*p, Patch::parse(&p.to_text()).unwrap());
        let (a, right) = render_stereo(&p, 64, 48000 * 8);
        assert!(
            a.iter()
                .chain(&right)
                .all(|v| v.is_finite() && v.abs() <= 1.),
            "{}",
            p.name
        );
        assert!(a.iter().any(|v| v.abs() > 0.01));
        for block in [37, 480, 512] {
            let b = render(&p, block, 48000);
            assert!(
                a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4),
                "{} block {block}",
                p.name
            );
        }
    }
}

#[test]
fn song_contains_the_four_parts_with_identical_settings() {
    let song = crate::presets::PRESETS[4].patch();
    for preset in &crate::presets::PRESETS[..4] {
        for m in &preset.patch().modules {
            if ["bass_", "synth_", "chord_", "pad_", "voice_"]
                .iter()
                .any(|p| m.id.starts_with(p))
                || matches!(m.id.as_str(), "clock" | "eighth" | "bar")
            {
                let combined = song.module(&m.id).unwrap();
                assert_eq!(m.spec, combined.spec, "{}", m.id);
                assert_eq!(m.values, combined.values, "{}", m.id);
            }
        }
    }
}

#[test]
fn opening_and_reopening_restart_even_when_an_edit_overtakes_publication() {
    use crate::document::Document;
    let link = Arc::new(Link::new());
    let document = Document::new(link.clone());
    let mut e = Engine::new(link.clone());
    let (mut l, mut r) = ([0.; 4096], [0.; 4096]);
    let process = |e: &mut Engine, l: &mut [f32], r: &mut [f32]| {
        e.process(Block {
            notes: &[],
            macros: [0.; 8],
            left: l,
            right: r,
        })
    };
    document.preset(0);
    for _ in 0..8 {
        process(&mut e, &mut l, &mut r);
    }
    for edit_after_open in [false, true] {
        for _ in 0..2 {
            document.preset(4);
            if edit_after_open {
                document.edit(|p| {
                    p.add("noise", [0., 0.]);
                });
            }
            process(&mut e, &mut l, &mut r);
            let p = document.snapshot().patch;
            let reference = render(&p, 64, l.len());
            assert_eq!(&l[480..], &reference[480..]);
            assert!(l.iter().any(|x| x.abs() > 0.001));
            link.collect();
            process(&mut e, &mut l, &mut r);
        }
    }
    // File opening and state restoration have the same restart semantics.
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("patches/song.patch");
    document.open(&file).unwrap();
    process(&mut e, &mut l, &mut r);
    let reference = render(&document.snapshot().patch, 64, l.len());
    assert_eq!(&l[480..], &reference[480..]);
    let state = document.to_state();
    document.from_state(&state).unwrap();
    process(&mut e, &mut l, &mut r);
    assert_eq!(&l[480..], &reference[480..]);
}

#[test]
fn stopped_playback_restarts_and_keeps_held_keys_without_allocating() {
    use ferritron::testing::Harness;
    for (index, held_before_play) in [(4, false), (8, false), (8, true), (9, false)] {
        let mut h = Harness::<crate::PatchCanvas>::new(48000., 512);
        let s = h.instance().shared::<crate::Shared>().unwrap();
        s.document.preset(index);
        let (mut l, mut r) = ([0.; 512], [0.; 512]);
        if index == 8 {
            h.note_on(0, 69, 0.8);
        }
        if held_before_play {
            h.set_param("run", 0.);
            h.process(&mut [&mut l, &mut r]);
            assert_eq!(l, [0.; 512]);
            h.set_param("run", 1.);
        }
        h.process(&mut [&mut l, &mut r]);
        let first = (l, r);
        for _ in 0..12 {
            h.process(&mut [&mut l, &mut r]);
        }
        h.set_param("run", 0.);
        for _ in 0..4 {
            h.process(&mut [&mut l, &mut r]);
        }
        assert_eq!(l, [0.; 512]);
        h.set_param("run", 1.);
        h.process(&mut [&mut l, &mut r]);
        assert_eq!((l, r), first, "{}", crate::presets::PRESETS[index].id);
        assert!(l.iter().any(|x| x.abs() > 0.0001));
        h.assert_no_alloc();
    }
}

#[test]
fn resuming_before_silence_preserves_phase_without_allocating() {
    use ferritron::testing::Harness;
    let mut a = Harness::<crate::PatchCanvas>::new(48000., 128);
    let mut b = Harness::<crate::PatchCanvas>::new(48000., 128);
    for h in [&mut a, &mut b] {
        h.instance()
            .shared::<crate::Shared>()
            .unwrap()
            .document
            .edit(|p| *p = simple());
    }
    let (mut l, mut r, mut x, mut y) = ([0.; 128], [0.; 128], [0.; 128], [0.; 128]);
    for _ in 0..8 {
        a.process(&mut [&mut l, &mut r]);
        b.process(&mut [&mut x, &mut y]);
    }
    a.set_param("run", 0.);
    a.process(&mut [&mut l, &mut r]);
    b.process(&mut [&mut x, &mut y]);
    a.set_param("run", 1.);
    for _ in 0..4 {
        a.process(&mut [&mut l, &mut r]);
        b.process(&mut [&mut x, &mut y]);
    }
    assert_eq!((l, r), (x, y));
    a.assert_no_alloc();
    b.assert_no_alloc();
}

#[test]
fn concurrent_edits() {
    let link = Arc::new(Link::new());
    link.apply(&simple());
    let edit = link.clone();
    let t = std::thread::spawn(move || {
        let mut p = simple();
        for _ in 0..100 {
            let id = p.add("noise", [0., 0.]);
            edit.apply(&p);
            p.remove(&[id]);
            edit.apply(&p);
        }
    });
    let mut e = Engine::new(link.clone());
    let (mut l, mut r) = ([0.; 37], [0.; 37]);
    for _ in 0..500 {
        e.process(Block {
            notes: &[],
            macros: [0.; 8],
            left: &mut l,
            right: &mut r,
        });
        assert!(l.iter().all(|x| x.is_finite()));
    }
    t.join().unwrap();
    link.collect();
}

#[test]
fn restore_first_offline_block_and_no_alloc() {
    use ferritron::testing::Harness;
    let mut source = Harness::<crate::PatchCanvas>::offline(48000., 128);
    let shared = source.instance().shared::<crate::Shared>().unwrap();
    shared.document.edit(|p| *p = simple());
    source.set_param("level", 0.);
    let state = source.save_state();
    let mut h = Harness::<crate::PatchCanvas>::offline(48000., 128);
    assert!(h.load_state(&state));
    let (mut l, mut r) = ([0.; 128], [0.; 128]);
    assert!(h.process(&mut [&mut l, &mut r]));
    assert!(l.iter().any(|v| v.abs() > 0.01));
    let shared = h.instance().shared::<crate::Shared>().unwrap();
    shared.document.edit(|p| {
        p.add("noise", [0., 0.]);
    });
    assert!(h.process(&mut [&mut l, &mut r])); // Offline restoration is intentionally allowed to allocate.
    let mut realtime = Harness::<crate::PatchCanvas>::new(48000., 128);
    for _ in 0..4 {
        assert!(realtime.process(&mut [&mut l, &mut r]));
        let s = realtime.instance().shared::<crate::Shared>().unwrap();
        s.document.edit(|p| {
            let id = p.add("scale", [0., 0.]);
            p.remove(&[id]);
            p.add("noise", [0., 0.]);
        });
    }
    realtime.assert_no_alloc();
}

#[test]
fn echo_plucks_and_echo_tail() {
    let p = Patch::parse(include_str!("../patches/echo_pluck.patch")).unwrap();
    let a = render(&p, 64, 48000);
    let energy = |from: usize, to: usize| {
        a[from..to].iter().map(|v| v * v).sum::<f32>() / (to - from) as f32
    };
    assert!(energy(0, 4800) > energy(19200, 23000) * 5.);
    assert!(energy(24000, 28800) > energy(19200, 23000) * 5.);
    assert!(energy(11000, 13000) > 1e-6);
    assert!(a.iter().all(|v| v.abs() < 1.));
}

#[test]
fn silent_blocks_do_not_change_the_restarted_sound() {
    use ferritron::testing::Harness;
    fn setup() -> Harness<crate::PatchCanvas> {
        let h = Harness::<crate::PatchCanvas>::new(48000., 512);
        h.instance()
            .shared::<crate::Shared>()
            .unwrap()
            .document
            .edit(|p| *p = simple());
        h
    }
    let mut a = setup();
    let mut b = setup();
    let (mut l, mut r, mut x, mut y) = ([0.; 512], [0.; 512], [0.; 512], [0.; 512]);
    for h in [&mut a, &mut b] {
        h.process(&mut [&mut l, &mut r]);
        h.set_param("run", 0.);
        h.process(&mut [&mut l, &mut r]);
        assert_eq!(l[511], 0.);
    }
    for _ in 0..3 {
        a.process(&mut [&mut l, &mut r]);
        assert!(l.iter().all(|v| *v == 0.));
    }
    a.set_param("run", 1.);
    b.set_param("run", 1.);
    a.process(&mut [&mut l, &mut r]);
    b.process(&mut [&mut x, &mut y]);
    assert_eq!(l, x);
    assert!(l[0].abs() < 0.001);
    a.assert_no_alloc();
    b.assert_no_alloc();
}

#[test]
fn nonfinite_output_is_silenced_and_recovers() {
    let p = patch(
        "cables=['m.out -> out.left']\n[modules.m]\ntype='macro'\n[modules.out]\ntype='output'",
    );
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut e = Engine::new(link);
    let (mut l, mut r) = ([0.; 64], [0.; 64]);
    e.process(Block {
        notes: &[],
        macros: [f32::NAN; 8],
        left: &mut l,
        right: &mut r,
    });
    assert!(e.had_nonfinite());
    assert!(l.iter().all(|v| *v == 0.));
    e.process(Block {
        notes: &[],
        macros: [0.25; 8],
        left: &mut l,
        right: &mut r,
    });
    assert!(!e.had_nonfinite());
    assert_eq!(l[0], 0.25);
}

#[test]
fn same_key_retriggers() {
    let s = spec("midi_input").unwrap();
    let mut d = Synth::create(s, 48000., false, &[0.]);
    let v = Values(vec![AtomicU32::new(0)]);
    let (mut p, mut g, mut velocity) = ([0.; 2], [0.; 2], [0.; 2]);
    let note = Note {
        offset: 0,
        key: 57,
        velocity: 0.8,
        on: true,
    };
    d.note(&note);
    d.process(&v, &[], &mut [&mut p, &mut g, &mut velocity]);
    assert_eq!(g, [1., 1.]);
    d.note(&note);
    d.process(&v, &[], &mut [&mut p, &mut g, &mut velocity]);
    assert_eq!(g, [0., 1.]);
}

#[cfg(feature = "alloc-check")]
#[test]
fn engine_switches_without_alloc_or_free() {
    let mut p = Patch::parse(include_str!("../patches/feedback_drone.patch")).unwrap();
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut e = Engine::new(link.clone());
    let (mut l, mut r) = ([0.; 64], [0.; 64]);
    for _ in 0..8 {
        let (_, allocs) = ferritron::alloc_check::audio_scope(|| {
            e.process(Block {
                notes: &[],
                macros: [0.; 8],
                left: &mut l,
                right: &mut r,
            })
        });
        assert_eq!(allocs, 0);
        let id = p.add("noise", [0., 0.]);
        link.apply(&p);
        p.remove(&[id]);
        link.apply(&p);
    }
}

#[test]
fn noise_keys_are_independent() {
    let p = patch(
        "cables=['a.out -> out.left','b.out -> out.right']\n[modules.a]\ntype='noise'\n[modules.b]\ntype='noise'\n[modules.out]\ntype='output'",
    );
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut e = Engine::new(link);
    let (mut l, mut r) = ([0.; 64], [0.; 64]);
    e.process(Block {
        notes: &[],
        macros: [0.; 8],
        left: &mut l,
        right: &mut r,
    });
    assert_ne!(l, r);
}

#[test]
fn bad_restore_does_not_block_future_edits() {
    use ferritron::testing::Harness;
    let source = Harness::<crate::PatchCanvas>::offline(48000., 64);
    source.instance().store().set("patch", "broken");
    let state = source.save_state();
    let mut h = Harness::<crate::PatchCanvas>::offline(48000., 64);
    let shared = h.instance().shared::<crate::Shared>().unwrap();
    let before = shared.document.snapshot().patch;
    assert!(h.load_state(&state));
    shared.sync_restore(h.instance()).unwrap();
    assert_eq!(before, shared.document.snapshot().patch);
    assert!(shared.document.snapshot().notice.unwrap().icon.is_some());
    shared.document.edit(|p| p.name = "after failure".into());
    assert!(
        h.instance()
            .store()
            .get_str("patch")
            .unwrap()
            .contains("after failure")
    );
}

#[test]
fn triangle_shape_and_pitch() {
    let n = 24000;
    let o = dsp("oscillator", &[1., 220., 1.], &[vec![0.; n]], n);
    let crossings = o[0].windows(2).filter(|w| w[0] <= 0. && w[1] > 0.).count();
    assert_eq!(crossings, 110);
    for (k, sample) in o[0].iter().enumerate().take(n) {
        let t = (k as f64 * 220. / 48000.).fract() as f32;
        let ideal = 1. - 4. * (t - 0.5).abs();
        assert!((sample - ideal).abs() < 0.025);
    }
}

#[test]
fn missing_argument_is_reported_once() {
    use ferritron::testing::Harness;
    let h = Harness::<crate::PatchCanvas>::offline(48000., 64);
    let s = h.instance().shared::<crate::Shared>().unwrap();
    *s.argument.lock().unwrap() = Some(std::path::PathBuf::from(
        "/nonexistent/patch-canvas-missing.patch",
    ));
    s.argument_opened
        .store(false, std::sync::atomic::Ordering::Release);
    s.sync_restore(h.instance()).unwrap();
    let notice = s.document.snapshot().notice.unwrap();
    assert!(notice.icon.is_some());
    s.sync_restore(h.instance()).unwrap();
    assert_eq!(notice, s.document.snapshot().notice.unwrap());
}
