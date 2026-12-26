use super::{
    art, badge,
    paint::{chrome::design_values, *},
    palette::*,
    screen::Screen,
    solids::{State, solid},
};
use crate::catalogue::{self, CATALOGUE, Signal};
use std::f64::consts::TAU;
use std::io::Write;

const NAMES: [&str; 26] = [
    "run",
    "busy",
    "near",
    "far",
    "choice",
    "typing",
    "rename",
    "mistake",
    "disk",
    "discard",
    "reloaded",
    "help",
    "keys",
    "japanese",
    "small",
    "all",
    "wire",
    "place",
    "lasso",
    "empty",
    "sheet",
    "badge",
    "drawer",
    "drawer_small",
    "drawer_bin",
    "toys",
];
type Wire = (&'static str, usize, &'static str, usize);
struct Patch {
    kinds: Vec<(&'static str, &'static str)>,
    grid: Vec<Vec<&'static str>>,
    cables: Vec<Wire>,
}
fn patch(name: &str) -> Patch {
    if name == "empty" {
        return Patch {
            kinds: vec![],
            grid: vec![],
            cables: vec![],
        };
    }
    if name == "all" {
        return Patch {
            kinds: CATALOGUE.iter().map(|s| (s.kind, s.kind)).collect(),
            grid: (0..5)
                .map(|i| {
                    CATALOGUE
                        .iter()
                        .skip(i)
                        .step_by(5)
                        .map(|s| s.kind)
                        .collect()
                })
                .collect(),
            cables: vec![],
        };
    }
    if matches!(name, "busy" | "far") {
        return Patch {
            kinds: vec![
                ("keys", "midi_input"),
                ("clock", "clock"),
                ("bend", "macro"),
                ("wind", "noise"),
                ("seq", "sequencer"),
                ("saw", "oscillator"),
                ("sub", "oscillator"),
                ("mix", "mixer"),
                ("swell", "lfo"),
                ("cut", "scale"),
                ("filter", "filter"),
                ("env", "adsr_envelope"),
                ("vca", "vca"),
                ("heat", "drive"),
                ("echo", "delay"),
                ("hall", "reverb"),
                ("out", "output"),
            ],
            grid: vec![
                vec!["keys", "clock", "bend"],
                vec!["seq", "swell", "cut"],
                vec!["saw", "sub", "wind"],
                vec!["mix", "env"],
                vec!["filter", "vca"],
                vec!["heat", "echo"],
                vec!["hall"],
                vec!["out"],
            ],
            cables: vec![
                ("clock", 0, "seq", 0),
                ("seq", 0, "saw", 0),
                ("keys", 0, "sub", 0),
                ("saw", 0, "mix", 0),
                ("sub", 0, "mix", 1),
                ("wind", 0, "mix", 2),
                ("mix", 0, "filter", 0),
                ("bend", 0, "cut", 0),
                ("cut", 0, "filter", 1),
                ("clock", 0, "env", 0),
                ("env", 0, "vca", 1),
                ("filter", 0, "vca", 0),
                ("vca", 0, "heat", 0),
                ("heat", 0, "echo", 0),
                ("echo", 0, "hall", 0),
                ("hall", 0, "out", 0),
                ("hall", 1, "out", 1),
                ("echo", 0, "mix", 3),
            ],
        };
    }
    Patch {
        kinds: vec![
            ("osc", "oscillator"),
            ("clock", "clock"),
            ("lfo", "lfo"),
            ("filter", "filter"),
            ("env", "adsr_envelope"),
            ("vca", "vca"),
            ("delay", "delay"),
            ("out", "output"),
        ],
        grid: vec![
            vec!["osc", "clock", "lfo"],
            vec!["filter", "env"],
            vec!["vca"],
            vec!["delay"],
            vec!["out"],
        ],
        cables: vec![
            ("osc", 0, "filter", 0),
            ("clock", 0, "env", 0),
            ("lfo", 0, "filter", 1),
            ("filter", 0, "vca", 0),
            ("env", 0, "vca", 1),
            ("vca", 0, "delay", 0),
            ("delay", 0, "out", 0),
        ],
    }
}
fn env(u: f64) -> f64 {
    let q = (u * 2.0).rem_euclid(1.0) / 2.0;
    if q < 0.125 {
        0.25 + 0.75 * (-4.6 * q / 0.12).exp()
    } else {
        0.26 * (-4.6 * (q - 0.125) / 0.15).exp()
    }
}
fn lfo(u: f64) -> f64 {
    0.5 + 0.5 * (TAU * u * 0.5).sin()
}
fn echo(u: f64) -> f64 {
    (env(u) + 0.5 * env(u - 0.22) + 0.25 * env(u - 0.44)).min(1.0)
}
fn wave(kind: &str, u: f64) -> f64 {
    match kind {
        "oscillator" => 0.62,
        "noise" => 0.4,
        "clock" => {
            if (u * 2.0).rem_euclid(1.0) < 0.25 {
                1.0
            } else {
                0.0
            }
        }
        "lfo" => lfo(u),
        "filter" => 0.35 + 0.35 * lfo(u),
        "adsr_envelope" | "vca" | "drive" => env(u),
        "delay" => echo(u),
        "sequencer" => {
            [0.0, 0.25, 0.6, 0.8, 1.0, 0.8, 0.6, 0.25][((u * 2.0) as i32).rem_euclid(8) as usize]
        }
        "midi_input" => 0.5,
        "macro" => 0.4,
        "scale" => 0.55,
        "mixer" => 0.7,
        "reverb" => 0.3 + 0.5 * echo(u),
        _ => 0.0,
    }
}
fn state(kind: &str, t: f64) -> State {
    let mut s = State::default();
    match kind {
        "clock" => s.phase = Some(t),
        "lfo" => s.phase = Some(t * 0.5),
        "filter" => s.shift = (lfo(t) - 0.5) * 0.2,
        "adsr_envelope" | "vca" => s.level = Some(env(t)),
        "delay" => s.echo = std::array::from_fn(|i| env(t - 0.22 * i as f64)),
        "output" | "reverb" => s.level = Some(echo(t)),
        "sequencer" => s.step = Some((t * 2.0) as usize % 8),
        "midi_input" => s.keys = 1 << 4,
        "noise" => {
            s.level = Some(0.4);
            s.time = t;
        }
        "drive" => s.time = t,
        "macro" => s.value = Some(0.7),
        _ => {}
    }
    s
}
fn scene(name: &str, t: f64, cache: &mut Floor) -> Screen {
    if name == "badge" {
        return badge::badge();
    }
    if name == "sheet" {
        return contact_sheet();
    }
    if name == "toys" {
        let mut s = Screen::new(640, 260);
        s.dots.fill(PANEL);
        for i in 0..11 {
            let x = 30 + i as i32 * 57;
            for (y, unit) in [(74, 24.), (130, 15.), (176, 12.), (210, 10.)] {
                super::toys::toy(i).draw(&mut s, x as f64, y as f64, unit, -0.5, 0.46);
            }
            super::toys::toy(i).draw(&mut s, x as f64, 250., 15., 0., 0.46);
        }
        return s;
    }
    let drawer = name.starts_with("drawer");
    let top = TOP + if drawer { DRAWER } else { 0 };
    let (w, h) = match name {
        "small" | "keys" | "drawer_small" => (450, 280),
        "all" => (640, 460),
        _ => (640, 390),
    };
    let mut screen = Screen::new(w, h);
    let data = patch(name);
    let z = match name {
        "busy" => 0.68,
        "far" => 0.42,
        "near" => 2.0,
        "small" => 0.75,
        "keys" | "drawer_small" => 0.65,
        _ => 1.0,
    };
    let mut p = Painter {
        screen: &mut screen,
        time: t,
        zoom: z,
    };
    let tall = data.grid.iter().map(|c| c.len() as i32).max().unwrap_or(1) * (TALL + 24) - 24;
    let wide = (data.grid.len() as i32 - 1).max(0) * 104 + TILE;
    let mut ox = LEFT as f64 + (w as f64 - LEFT as f64 - wide as f64 * z) / 2.0;
    let mut oy = top as f64 + (h as f64 - top as f64 - BOTTOM as f64 - tall as f64 * z) / 2.0;
    if name == "near" {
        ox = LEFT as f64 - 40.0 - 104.0 * z * 0.72;
        oy = TOP as f64 - 18.0;
    }
    p.floor((ox, oy), cache);
    let mut boxes = Vec::new();
    for (i, col) in data.grid.iter().enumerate() {
        let h = col.len() as i32 * (TALL + 24) - 24;
        for (j, &m) in col.iter().enumerate() {
            let kind = data.kinds.iter().find(|v| v.0 == m).unwrap().1;
            boxes.push((
                m,
                kind,
                Place::new(
                    ox + i as f64 * 104.0 * z,
                    oy + ((tall - h) as f64 / 2.0 + j as f64 * (TALL + 24) as f64) * z,
                    z,
                ),
            ));
        }
    }
    let get = |m: &str| {
        let b = boxes.iter().find(|b| b.0 == m).unwrap();
        (catalogue::spec(b.1).unwrap(), b.2)
    };
    let picked = if name == "busy" {
        Some(("echo", 0, "mix", 3))
    } else {
        None
    };
    let order: Vec<_> = data
        .cables
        .iter()
        .copied()
        .filter(|c| Some(*c) != picked)
        .chain(picked)
        .collect();
    for c in order {
        let (a, i, b, j) = c;
        let (sa, ba) = get(a);
        let (sb, bb) = get(b);
        let r = route(ba.port(sa, true, i), bb.port(sb, false, j), z);
        p.cable(
            &r,
            &Cord {
                signal: sa.outputs[i].signal,
                wave: &|ago| wave(sa.kind, t - ago),
                closes_loop: c == ("echo", 0, "mix", 3),
                selected: Some(c) == picked,
            },
        );
    }
    let mut sorted = boxes.clone();
    sorted.sort_by_key(|b| b.2.y);
    for (m, kind, b) in sorted {
        let spec = catalogue::spec(kind).unwrap();
        let used_in = data
            .cables
            .iter()
            .filter(|c| c.2 == m)
            .fold(0, |bits, c| bits | 1 << c.3);
        let used_out = data
            .cables
            .iter()
            .filter(|c| c.0 == m)
            .fold(0, |bits, c| bits | 1 << c.1);
        let hot = if m == "filter" && matches!(name, "run" | "typing") {
            Some(1)
        } else if m == "osc" && name == "choice" {
            Some(0)
        } else {
            None
        };
        p.tile(&Tile {
            place: b,
            spec,
            values: &design_values(spec),
            state: &state(kind, t),
            used_in,
            used_out,
            hot,
        });
    }
    if matches!(name, "run" | "typing") {
        let (s, b) = get("filter");
        p.chosen(b, Some(b.actions()));
        let a = b.cell(s, 1);
        p.bubble(
            if name == "run" { "800 Hz" } else { "1200" },
            a.x + a.w.div_euclid(2),
            b.b + 3,
            name == "typing",
            true,
            false,
        );
    }
    if name == "choice" {
        let (s, b) = get("osc");
        let a = b.cell(s, 0);
        p.choices(
            &super::signs::WAVES,
            2,
            a.x + a.w.div_euclid(2),
            b.b + 3,
            Ramp::Source.shade(2),
        );
    }
    if let Some((a, i, b, j)) = picked {
        let (sa, ba) = get(a);
        let (sb, bb) = get(b);
        let r = route(ba.port(sa, true, i), bb.port(sb, false, j), z);
        let (x, y) = r.dots[r.dots.len() / 2];
        p.button("plug", area(x - 9, y - 22, 19, 18), Press::Rest, ICON);
    }
    if name == "wire" {
        for &(_, kind, b) in &boxes {
            let s = catalogue::spec(kind).unwrap();
            for (i, port) in s.inputs.iter().enumerate() {
                let (x, y) = b.port(s, false, i);
                p.socket(x, y, port.signal, false, true);
            }
        }
        let (s, b) = get("env");
        p.cable(
            &route(b.port(s, true, 0), (430, 300), z),
            &Cord {
                signal: Signal::Control,
                wave: &|_| 1.0,
                closes_loop: false,
                selected: false,
            },
        );
        p.socket(430, 300, Signal::Control, true, false);
    }
    if name == "place" {
        p.ghost(catalogue::spec("reverb").unwrap(), 430.0, 270.0);
    }
    if name == "lasso" {
        p.ants(area(300, 40, 190, 200));
        for m in ["filter", "vca"] {
            let (_, b) = get(m);
            p.ants(area(b.x - 7, b.y - 1, b.w + 14, b.b - b.y + 5));
        }
    }
    if matches!(name, "help" | "keys") {
        p.sheet(name == "help");
    }
    if name == "empty" {
        p.empty();
    }
    if name == "mistake" {
        p.slip(
            "torn",
            &[
                "line 12: filter: Cutoff: 90000 Hz is out of range (20..20000 Hz)",
                "line 19: no module is called \"dealy\"",
            ],
            Ramp::Gate.shade(2),
        );
    }
    if name == "japanese" {
        p.slip(
            "torn",
            &[
                "12 行目: filter: Cutoff: 90000 Hz は範囲外です（20〜20000 Hz）",
                "19 行目: モジュール「残響」がありません",
                "The next line is English.",
            ],
            Ramp::Gate.shade(2),
        );
    }
    let title = if name == "japanese" {
        "夜の音 2"
    } else if matches!(name, "busy" | "far") {
        "acid_night"
    } else if name == "small" {
        "a_rather_long_name_for_a_patch"
    } else {
        "echo_pluck"
    };
    p.shelf(if name == "run" { Some("reverb") } else { None });
    if drawer {
        p.drawer(
            (name == "drawer").then_some(4),
            Some(5),
            echo(t),
            (name == "drawer_bin").then_some(0),
        );
    }
    p.header(&Header {
        name: title,
        level: [echo(t).powf(0.4) * 0.9, echo(t - 0.01).powf(0.4) * 0.86],
        dirty: matches!(name, "run" | "disk" | "discard" | "drawer_bin"),
        drawer,
        disk: name == "disk",
        fresh: name == "reloaded",
        run: name != "help",
        discard: (name == "discard").then_some(HeaderKey::New),
        hot: if name == "empty" {
            Some(HeaderKey::Open)
        } else {
            None
        },
        ..Default::default()
    });
    let (icon, label, value) = match name {
        "run" => (Some("cutoff"), "filter.cutoff", ""),
        "typing" => (Some("cutoff"), "filter.cutoff", "20..20000 Hz"),
        "choice" => (Some("waveform_saw"), "osc.waveform", "saw"),
        "busy" => (Some("cable"), "echo.out > mix.in4", ""),
        "rename" => (Some("pencil"), "low_pass", ""),
        "japanese" => (Some("pencil"), "低い音", ""),
        "empty" => (Some("open"), "open", ""),
        "drawer" => (Some("drawer"), "song", ""),
        "drawer_bin" => (Some("bin"), "bass", ""),
        _ => (None, "", ""),
    };
    p.footer(&Footer {
        macros: [0.0, 0.3, 0.6, 0.0, 0.85, 0.0, 0.5, 0.0],
        icon,
        name: label,
        value,
        typed: if name == "japanese" {
            Some(true)
        } else if name == "rename" {
            Some(false)
        } else {
            None
        },
    });
    screen
}
fn contact_sheet() -> Screen {
    let mut s = Screen::new(640, 470);
    s.dots.fill(FLOOR);
    let state = State {
        level: Some(0.45),
        time: 0.3,
        phase: Some(0.12),
        step: Some(2),
        keys: (1 << 4) | (1 << 7),
        value: Some(0.7),
        echo: [0.2, 0.7, 0.0, 0.0, 0.0],
        ..Default::default()
    };
    for (i, spec) in CATALOGUE.iter().enumerate() {
        let x = (i as i32 % 8) * 80;
        let y = (i as i32 / 8) * 150;
        let m = solid(spec, &design_values(spec), &state);
        for (cx, cy, u) in [
            (x + 40, y + 66, 27.0),
            (x + 24, y + 110, 15.0),
            (x + 60, y + 106, 8.5),
        ] {
            m.draw(&mut s, cx as f64, cy as f64, u, -0.5, 0.46);
        }
        s.text(
            &spec.kind[..spec.kind.len().min(12)],
            x + 4,
            y + 128,
            QUIET,
            None,
        );
    }
    let (mut x, mut y) = (6, 312);
    for name in art::icon_names() {
        let r = art::icon(name);
        if x + r.w > 632 {
            x = 6;
            y += 18;
        }
        s.icon(name, x, y, INK, QUIET);
        x += r.w + 7;
    }
    y += 24;
    x = 6;
    for &ch in art::font_chars() {
        x = s.text(&ch.to_string(), x, y, INK, None) + 2;
        if x > 620 {
            x = 6;
            y += 12;
        }
    }
    s.text(
        "acid_steps.patch  220 Hz  -6.0 dB  0.005 s  +12 st  osc.out -> filter.in",
        6,
        y + 16,
        INK,
        None,
    );
    s
}
#[test]
fn golden_pictures() {
    let mut failures = Vec::new();
    for name in NAMES {
        let s = scene(name, 3.06, &mut Floor::default());
        let file = std::fs::File::open(format!(
            "{}/src/look/golden/{name}.png",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        data.truncate(info.buffer_size());
        assert_eq!((s.w, s.h), (info.width as i32, info.height as i32));
        assert_eq!(info.color_type, png::ColorType::Grayscale);
        assert_eq!(data.len(), s.dots.len());
        let mut count = 0;
        let (mut xa, mut ya, mut xb, mut yb) = (s.w, s.h, 0, 0);
        for (i, (&a, &b)) in s.dots.iter().zip(&data).enumerate() {
            if a != b {
                count += 1;
                let x = i as i32 % s.w;
                let y = i as i32 / s.w;
                xa = xa.min(x);
                ya = ya.min(y);
                xb = xb.max(x);
                yb = yb.max(y);
            }
        }
        // Direct stderr also reports counts when the test harness captures output.
        writeln!(
            std::io::stderr().lock(),
            "{name}: {count} differing dots{}",
            if count > 0 {
                format!(", bounds ({xa},{ya})..({xb},{yb})")
            } else {
                String::new()
            }
        )
        .unwrap();
        if count > 0 {
            failures.push((name, count));
        }
    }
    assert!(failures.is_empty(), "Golden mismatches: {failures:?}");
}
#[test]
fn pictograms_and_letters() {
    for spec in CATALOGUE {
        let mut s = Screen::new(80, 80);
        solid(spec, &design_values(spec), &State::default())
            .draw(&mut s, 40.0, 65.0, 20.5, -0.5, 0.46);
        assert!(s.dots.iter().any(|&c| c != 0), "{}", spec.kind);
        for c in super::signs::cells(spec, &design_values(spec)) {
            assert!(art::has_icon(c.icon), "{}: {}", spec.kind, c.icon);
            for choice in c.choices {
                assert!(art::has_icon(choice));
            }
        }
    }
    for ch in 0x20_u8..=0x7e {
        assert!(art::font_chars().contains(&(ch as char)), "{ch}");
    }
    let mut screen = Screen::new(640, 390);
    let mut p = Painter {
        screen: &mut screen,
        time: 0.0,
        zoom: 1.0,
    };
    let full = p.sheet(true);
    let embedded = p.sheet(false);
    assert!(embedded.h < full.h);
}
#[test]
fn japanese_text() {
    assert_eq!(art::width("が"), art::width("か\u{3099}"));
    let mut s = Screen::new(200, 30);
    s.text("日本語のが", 2, 6, INK, None);
    assert!(s.dots.contains(&INK));
    let mut composed = Screen::new(24, 24);
    let mut decomposed = composed.clone();
    composed.text("が", 2, 6, INK, None);
    decomposed.text("か\u{3099}", 2, 6, INK, None);
    assert_eq!(composed, decomposed);
    assert_eq!(art::line_height("file.patch"), 11);
    assert_eq!(art::line_height("名前"), 13);
    let rows = art::wrapped("hello world 日本語の名前", 40);
    assert!(rows.len() > 1);
    assert!(rows.iter().all(|s| !s.is_empty()));
}
#[test]
fn floor_cache_tracks_view() {
    let mut screen = Screen::new(140, 110);
    let mut cache = Floor::default();
    let mut p = Painter {
        screen: &mut screen,
        time: 0.0,
        zoom: 1.0,
    };
    p.floor((12.0, -9.0), &mut cache);
    let original = p.screen.clone();
    p.screen.dots.fill(0);
    p.floor((12.0, -9.0), &mut cache);
    assert_eq!(*p.screen, original);
    p.floor((20.0, -9.0), &mut cache);
    assert_ne!(*p.screen, original);
    let moved = p.screen.clone();
    p.zoom = 0.7;
    p.floor((20.0, -9.0), &mut cache);
    assert_ne!(*p.screen, moved);
}
#[test]
fn zoom_and_clipping() {
    for z in [0.25, 0.7, 3.0] {
        for (x, y) in [(-300.0, -250.0), (40.0, 30.0), (500.0, 500.0)] {
            let mut s = Screen::new(120, 100);
            let mut p = Painter {
                screen: &mut s,
                time: 3.06,
                zoom: z,
            };
            p.floor((x, y), &mut Floor::default());
            for spec in CATALOGUE {
                let b = Place::new(x, y, z);
                p.tile(&Tile {
                    place: b,
                    spec,
                    values: &design_values(spec),
                    state: &State::default(),
                    used_in: u32::MAX,
                    used_out: u32::MAX,
                    hot: Some(0),
                });
                p.ghost(spec, x, y);
            }
            p.cable(
                &route((-200, -300), (250, 400), z),
                &Cord {
                    signal: Signal::Gate,
                    wave: &|_| 0.4,
                    closes_loop: true,
                    selected: true,
                },
            );
            assert_eq!(s.dots.len(), 12000);
        }
    }
}
#[test]
#[ignore]
fn busy_timing() {
    let mut cache = Floor::default();
    let _ = scene("busy", 3.06, &mut cache);
    let start = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(scene("busy", 3.06, &mut cache));
    }
    eprintln!(
        "busy: {:.3} ms/frame (100 frames)",
        start.elapsed().as_secs_f64() * 10.0
    );
}
