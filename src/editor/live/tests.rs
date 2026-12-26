use super::*;

#[test]
fn opening_replaces_traces_and_discards_the_previous_wave_history() {
    let p = crate::presets::PRESETS[5].patch();
    let link = Arc::new(Link::new());
    link.open(&p);
    let mut engine = Engine::new(link.clone());
    let mut live = Live::new();
    tick(&mut engine, &mut live, &link, &p, 1);
    let old = live.entries["osc"].trace.clone();
    assert!(live.entries["osc"].latest.is_some());
    link.open(&p);
    live.update(&link, &p, Duration::from_secs(1));
    let entry = &live.entries["osc"];
    assert!(!Arc::ptr_eq(&old, &entry.trace));
    assert!(entry.latest.is_none());
    assert!(entry.outputs.iter().all(|h| h.samples.is_empty()));
    tick(&mut engine, &mut live, &link, &p, 31);
    assert!(live.entries["osc"].latest.is_some());
}

#[test]
fn cached_lookup_matches_linear_history() {
    let p = Patch::parse(include_str!("../../../patches/acid_steps.patch")).unwrap();
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut engine = Engine::new(link.clone());
    let mut live = Live::new();
    for frame in 1..=750 {
        tick(&mut engine, &mut live, &link, &p, frame);
    }
    for (id, e) in &live.entries {
        for (index, h) in e.outputs.iter().enumerate() {
            let range = h
                .samples
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
                    (lo.min(s.1), hi.max(s.1))
                });
            assert_eq!(h.range, range);
            for ago in (0..=650).map(|i| i as f64 / 30.) {
                let expected = h
                    .samples
                    .iter()
                    .rev()
                    .find(|s| s.0 <= live.time() - ago)
                    .map_or(0., |s| match h.signal {
                        Signal::Audio => audio(s.1),
                        Signal::Gate => f64::from(s.1.abs() > 0.5),
                        Signal::Control => {
                            if range.1 - range.0 < 0.02 {
                                0.5
                            } else {
                                ((s.1 - range.0) / (range.1 - range.0)).clamp(0., 1.)
                            }
                        }
                    });
                assert_eq!(
                    live.wave(
                        &Port {
                            module: id.clone(),
                            port: index
                        },
                        ago
                    ),
                    expected
                );
            }
        }
    }
}
use crate::{
    catalogue::CATALOGUE,
    engine::{Block, Engine, Note},
};

fn tick(engine: &mut Engine, live: &mut Live, link: &Link, patch: &Patch, frame: usize) {
    let (mut left, mut right) = ([0.; 1600], [0.; 1600]);
    engine.process(Block {
        notes: &[],
        macros: [0.7; 8],
        left: &mut left,
        right: &mut right,
    });
    assert!(live.update(link, patch, Duration::from_secs_f64(frame as f64 / 30.)));
}
fn port(id: &str) -> Port {
    Port {
        module: id.into(),
        port: 0,
    }
}
fn module<'a>(p: &'a Patch, id: &str) -> &'a Module {
    p.modules.iter().find(|m| m.id == id).unwrap()
}

#[test]
fn echo_pluck_runs_freezes_resumes_and_bounds_history() {
    let p = Patch::parse(include_str!("../../../patches/echo_pluck.patch")).unwrap();
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut engine = Engine::new(link.clone());
    let mut live = Live::new();
    let mut vca = Vec::new();
    let mut delay = Vec::new();
    for frame in 1..=900 {
        tick(&mut engine, &mut live, &link, &p, frame);
        let within = (frame - 1) % 15;
        // The trace includes any high sample within this frame.
        if within <= 2 {
            assert_eq!(live.wave(&port("clock"), 0.), 1.);
        }
        if (5..=13).contains(&within) {
            assert_eq!(live.wave(&port("clock"), 0.), 0.);
        }
        vca.push(live.wave(&port("vca"), 0.));
        delay.push(live.wave(&port("delay"), 0.));
    }
    for values in [&vca, &delay] {
        let lo = values.iter().copied().fold(1., f64::min);
        let hi = values.iter().copied().fold(0., f64::max);
        assert!(hi - lo > 0.1, "{lo}..{hi}");
        assert!(values.windows(2).any(|w| w[1] < w[0] - 0.02));
    }
    for e in live.entries.values() {
        for h in &e.outputs {
            assert!(h.samples.len() <= LIMIT);
            assert!(h.samples.front().unwrap().0 >= live.time() - 20.);
            assert_eq!(h.samples.capacity(), LIMIT);
        }
    }
    let t = live.time();
    let image = live.state(module(&p, "delay"), &p, &[0.; 8]);
    let wave = live.wave(&port("vca"), 0.);
    for frame in 901..=930 {
        assert!(!live.update(&link, &p, Duration::from_secs_f64(frame as f64 / 30.)));
    }
    assert_eq!(live.time(), t);
    assert_eq!(live.wave(&port("vca"), 0.), wave);
    assert_eq!(
        live.state(module(&p, "delay"), &p, &[0.; 8]).echo,
        image.echo
    );
    tick(&mut engine, &mut live, &link, &p, 931);
    assert!((live.time() - t - 1. / 30.).abs() < 1e-8);
    assert_eq!(live.wave(&port("clock"), 100.), 0.);
    assert_eq!(live.wave(&port("clock"), f64::NAN), 0.);
}

#[test]
fn states_cover_every_kind_and_match_engine_activity() {
    let mut p = Patch::parse("name='all'").unwrap();
    for spec in CATALOGUE {
        p.add(spec.kind, [0., 0.]);
    }
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut engine = Engine::new(link.clone());
    let mut live = Live::new();
    for m in &p.modules {
        let s = live.state(m, &p, &[0.7; 8]);
        assert_eq!(s.level, None);
        assert_eq!(s.value, (m.spec.kind == "macro").then_some(0.7));
    }
    let (mut left, mut right) = ([0.; 1600], [0.; 1600]);
    engine.process(Block {
        notes: &[Note {
            key: 60,
            velocity: 0.8,
            on: true,
            offset: 0,
        }],
        macros: [0.7; 8],
        left: &mut left,
        right: &mut right,
    });
    assert!(live.update(&link, &p, Duration::from_secs_f64(1. / 30.)));
    for m in &p.modules {
        let a = live.entries[&m.id].latest.unwrap();
        let s = live.state(m, &p, &[0.7; 8]);
        assert_eq!(s.time, live.time());
        match m.spec.kind {
            "clock" | "lfo" => assert_eq!(s.phase, Some(a.show as f64)),
            "sequencer" => assert_eq!(s.step, (a.show >= 0.).then_some(a.show as usize)),
            "midi_input" => {
                assert_eq!(s.keys, a.show as u16);
                assert_ne!(s.keys, 0);
            }
            "macro" => {
                assert_eq!(s.value, Some(0.7));
                assert_eq!(live.wave(&port(&m.id), 0.), 0.5);
            }
            "adsr_envelope" => assert_eq!(s.level, Some((a.peak[0] as f64).clamp(0., 1.))),
            "filter" => assert!(
                (s.shift - (a.show as f64 / param(m, "cutoff")).log2() / 1000_f64.log2()).abs()
                    < 1e-10
            ),
            "vca" => assert_eq!(s.level, Some(a.show as f64 - param(m, "gain"))),
            "noise" | "reverb" | "output" => assert_eq!(
                s.level,
                Some(a.peak.iter().map(|&v| audio(v as f64)).fold(0., f64::max))
            ),
            "delay" => assert_eq!(s.echo, [0.; 5]),
            _ => {
                assert_eq!(s.level, None);
                assert_eq!(s.phase, None);
            }
        }
    }
}

#[test]
fn edits_reset_identity_and_fast_updates_stay_bounded() {
    let mut p = Patch::parse("name='test'\n[modules.m]\ntype='macro'").unwrap();
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut engine = Engine::new(link.clone());
    let mut live = Live::new();
    let (mut left, mut right) = ([0.; 64], [0.; 64]);
    for frame in 1..=750 {
        engine.process(Block {
            notes: &[],
            macros: [frame as f32 / 750.; 8],
            left: &mut left,
            right: &mut right,
        });
        live.update(&link, &p, Duration::from_millis(frame));
    }
    let e = &live.entries["m"];
    assert_eq!(e.outputs[0].samples.len(), LIMIT);
    assert_eq!(live.wave(&port("m"), 0.), 1.);
    let trace = e.trace.clone();
    p.modules[0].at = [1., 2.];
    link.apply(&p);
    live.update(&link, &p, Duration::from_secs(1));
    assert!(Arc::ptr_eq(&trace, &live.entries["m"].trace));
    p.modules[0].id = "renamed".into();
    link.apply(&p);
    live.update(&link, &p, Duration::from_secs(2));
    assert!(!live.entries.contains_key("m"));
    p.modules[0].spec = crate::catalogue::spec("clock").unwrap();
    p.modules[0].values = vec![2., 0.25];
    link.apply(&p);
    live.update(&link, &p, Duration::from_secs(3));
    assert_eq!(live.entries["renamed"].kind, "clock");
    assert_eq!(live.state(&p.modules[0], &p, &[0.; 8]).phase, None);
    p.modules.clear();
    link.apply(&p);
    live.update(&link, &p, Duration::from_secs(4));
    assert!(live.entries.is_empty());
}

#[test]
fn echo_attenuation_and_nonfinite_values() {
    let p = Patch::parse(include_str!("../../../patches/echo_pluck.patch")).unwrap();
    let link = Arc::new(Link::new());
    link.apply(&p);
    let mut engine = Engine::new(link.clone());
    let mut live = Live::new();
    for frame in 1..=40 {
        tick(&mut engine, &mut live, &link, &p, frame);
    }
    let m = module(&p, "delay");
    let s = live.state(m, &p, &[0.; 8]);
    for (i, echo) in s.echo.iter().enumerate() {
        let loss = i.saturating_sub(1) as f64 * -20. * param(m, "feedback").log10() / 48.;
        assert!(
            (echo - (live.wave(&port("vca"), i as f64 * param(m, "time")) - loss).max(0.)).abs()
                < 1e-10
        );
    }
    let mut m = m.clone();
    m.values[1] = 0.;
    assert_eq!(&live.state(&m, &p, &[0.; 8]).echo[2..], &[0.; 3]);
    let e = live.entries.get_mut("filter").unwrap();
    e.latest = Some(Activity {
        show: f32::NAN,
        peak: [f32::INFINITY; 3],
    });
    assert_eq!(live.state(module(&p, "filter"), &p, &[0.; 8]).shift, 0.);
    assert_eq!(audio(f64::NAN), 0.);
    assert_eq!(audio(f64::INFINITY), 0.);
    assert_eq!(audio(0.), 0.);
    assert_eq!(audio(1.), 1.);
    assert!((audio(0.1) - (1. - 20. / 48.)).abs() < 1e-10);
}
