use patch_canvas::{
    catalogue::{CATALOGUE, ParamKind},
    engine::{Block, Engine, Link, Note},
    patch::Patch,
};
use std::{
    fs,
    io::{BufWriter, Write},
    sync::Arc,
    time::Instant,
};
fn read(path: &str) -> Result<Patch, String> {
    Patch::parse(&fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)
        .map_err(|e| format!("{path}: {e}"))
}

fn number(s: &str) -> Result<f64, String> {
    s.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("invalid number: {s}"))
}

fn db(x: f64) -> f64 {
    20. * x.log10()
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "usage: patch-tool picture FILE OUT.png [--size WxH] [--scale N] [--night] [--presets] [--seconds S] [--select ID] | check FILE | render FILE OUT [--seconds N] [--rate N] [--note KEY@START+DURATION] [--macro N=VALUE] | icon OUT.png [SIZE] | modules";
    match args.first().map(String::as_str) {
        Some("icon") if (2..=3).contains(&args.len()) => {
            let size = args
                .get(2)
                .map_or(Ok(1024), |s| s.parse::<u32>())
                .map_err(|e| e.to_string())?;
            let image = icon(size)?;
            image.save_png(&args[1]).map_err(|e| e.to_string())?;
        }
        Some("picture") if args.len() >= 3 => {
            use patch_canvas::editor::picture::{self, Options};
            let mut options = Options::default();
            let mut j = 3;
            while j < args.len() {
                if args[j] == "--presets" {
                    options.presets = true;
                    j += 1;
                    continue;
                }
                if args[j] == "--night" {
                    options.night = true;
                    j += 1;
                    continue;
                }
                let value = args.get(j + 1).ok_or(usage)?;
                match args[j].as_str() {
                    "--size" => {
                        let (w, h) = value.split_once('x').ok_or("size requires WxH")?;
                        options.size = (
                            w.parse().map_err(|_| "invalid width")?,
                            h.parse().map_err(|_| "invalid height")?,
                        );
                    }
                    "--scale" => options.scale = number(value)?,
                    "--seconds" => options.seconds = number(value)?,
                    "--select" => options.select = Some(value.clone()),
                    _ => return Err(usage.into()),
                }
                j += 2;
            }
            let elapsed = picture::render(
                std::path::Path::new(&args[1]),
                std::path::Path::new(&args[2]),
                &options,
            )?;
            println!("frame {:.3} ms", elapsed.as_secs_f64() * 1000.0);
        }
        Some("modules") if args.len() == 1 => {
            println!(
                "| Type | Parameter | Range / choices | Default | Inputs | Outputs | Description |\n| --- | --- | --- | --- | --- | --- | --- |"
            );
            for m in CATALOGUE {
                for p in m.params {
                    let range = match &p.kind {
                        ParamKind::Number { min, max, unit, .. } => format!("{min}..{max} {unit}"),
                        ParamKind::Choice(c) => c.join(", "),
                    };
                    println!(
                        "| {} | {} | {} | {} | {} | {} | {} |",
                        m.kind,
                        p.key,
                        range,
                        p.display(p.default),
                        m.inputs
                            .iter()
                            .map(|x| x.key)
                            .collect::<Vec<_>>()
                            .join(", "),
                        m.outputs
                            .iter()
                            .map(|x| x.key)
                            .collect::<Vec<_>>()
                            .join(", "),
                        m.help.en
                    );
                }
            }
        }
        Some("check") if args.len() == 2 => {
            let p = read(&args[1])?;
            println!("{} modules, {} cables", p.modules.len(), p.cables.len());
            for m in &p.modules {
                if !p
                    .cables
                    .iter()
                    .any(|c| c.from.module == m.id || c.to.module == m.id)
                {
                    println!("unconnected: {}", m.id);
                }
            }
            let mut reachable: Vec<_> = p
                .modules
                .iter()
                .filter(|m| m.spec.kind == "output")
                .map(|m| m.id.as_str())
                .collect();
            loop {
                let n = reachable.len();
                for c in &p.cables {
                    if reachable.contains(&c.to.module.as_str())
                        && !reachable.contains(&c.from.module.as_str())
                    {
                        reachable.push(&c.from.module);
                    }
                }
                if n == reachable.len() {
                    break;
                }
            }
            if !p
                .cables
                .iter()
                .any(|c| reachable.contains(&c.from.module.as_str()))
            {
                println!("warning: no signal path reaches an output");
            }
        }
        Some("render") if args.len() >= 3 => {
            let p = read(&args[1])?;
            let mut seconds = 4.;
            let mut rate = 48000.;
            let mut notes = vec![];
            let mut macros = [0.; 8];
            let mut j = 3;
            while j < args.len() {
                let value = args.get(j + 1).ok_or(usage)?;
                match args[j].as_str() {
                    "--seconds" => seconds = number(value)?,
                    "--rate" => rate = number(value)?,
                    "--macro" => {
                        let (a, b) = value.split_once('=').ok_or("macro requires N=VALUE")?;
                        let n = number(a)?;
                        let v = number(b)?;
                        if n.fract() != 0. || !(1. ..=8.).contains(&n) || !(0. ..=1.).contains(&v) {
                            return Err("macro requires 1..8 and 0..1".into());
                        }
                        macros[n as usize - 1] = v as f32;
                    }
                    "--note" => {
                        let (key, t) = value
                            .split_once('@')
                            .ok_or("note requires KEY@START+DURATION")?;
                        let (start, duration) = t
                            .split_once('+')
                            .ok_or("note requires KEY@START+DURATION")?;
                        let key = number(key)?;
                        let start = number(start)?;
                        let duration = number(duration)?;
                        if !(0. ..=127.).contains(&key)
                            || key.fract() != 0.
                            || start < 0.
                            || duration <= 0.
                        {
                            return Err("invalid note range".into());
                        }
                        notes.push((start, key as u8, true));
                        notes.push((start + duration, key as u8, false));
                    }
                    _ => return Err(usage.into()),
                }
                j += 2;
            }
            if !(1000. ..=384000.).contains(&rate)
                || rate.fract() != 0.
                || seconds <= 0.
                || seconds * rate > (u32::MAX as f64 - 36.) / 8.
            {
                return Err("invalid duration or rate".into());
            }
            notes.sort_by(|a, b| a.0.total_cmp(&b.0));
            let events: Vec<_> = notes
                .iter()
                .map(|&(t, key, on)| Note {
                    offset: (t * rate).round() as u32,
                    key,
                    on,
                    velocity: 0.8,
                })
                .collect();
            let frames = (seconds * rate).round() as usize;
            let link = Arc::new(Link::new());
            link.configure(rate);
            link.apply(&p);
            let mut engine = Engine::new(link);
            let mut left = vec![0.; frames];
            let mut right = vec![0.; frames];
            let begin = Instant::now();
            engine.process(Block {
                notes: &events,
                macros,
                left: &mut left,
                right: &mut right,
            });
            let elapsed = begin.elapsed().as_secs_f64();
            let mut peak = 0f64;
            let mut sum = 0.;
            let mut nonfinite = engine.had_nonfinite();
            for &x in left.iter().chain(&right) {
                nonfinite |= !x.is_finite();
                peak = peak.max(x.abs() as f64);
                sum += (x as f64).powi(2);
            }
            let mut wav = BufWriter::new(fs::File::create(&args[2]).map_err(|e| e.to_string())?);
            let bytes = (frames * 8) as u32;
            let mut header = Vec::new();
            header.extend(b"RIFF");
            header.extend((bytes + 36).to_le_bytes());
            header.extend(b"WAVEfmt ");
            header.extend(16u32.to_le_bytes());
            header.extend(3u16.to_le_bytes());
            header.extend(2u16.to_le_bytes());
            header.extend((rate as u32).to_le_bytes());
            header.extend((rate as u32 * 8).to_le_bytes());
            header.extend(8u16.to_le_bytes());
            header.extend(32u16.to_le_bytes());
            header.extend(b"data");
            header.extend(bytes.to_le_bytes());
            wav.write_all(&header).map_err(|e| e.to_string())?;
            for (&l, &r) in left.iter().zip(&right) {
                wav.write_all(&l.to_le_bytes())
                    .and_then(|_| wav.write_all(&r.to_le_bytes()))
                    .map_err(|e| e.to_string())?;
            }
            wav.flush().map_err(|e| e.to_string())?;
            println!(
                "peak {:.2} dBFS, RMS {:.2} dBFS, nonfinite: {}, processing {:.3}% realtime",
                db(peak),
                db((sum / (frames * 2) as f64).sqrt()),
                nonfinite,
                elapsed / seconds * 100.
            );
            let window = (rate * 0.25).round() as usize;
            for (j, (l, r)) in left.chunks(window).zip(right.chunks(window)).enumerate() {
                let sum = l.iter().chain(r).map(|&v| (v as f64).powi(2)).sum::<f64>();
                println!(
                    "{:.2}s RMS {:.2} dBFS",
                    j as f64 * 0.25,
                    db((sum / (l.len() * 2) as f64).sqrt())
                );
            }
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}

fn icon(size: u32) -> Result<ferritron::gpu_view::fng::RgbaImage, String> {
    use ferritron::gpu_view::fng::{
        Color, CpuRenderer, FillRule, MAX_SIDE, Path, Point, Scene, Stroke,
    };

    if size == 0 || !(matches!(size, 16 | 32) || size.is_multiple_of(64)) {
        return Err("icon size must be 16, 32 or a positive multiple of 64".into());
    }
    if size > MAX_SIDE {
        return Err("icon is too large".into());
    }

    // Draw directly at the requested resolution, in a 64-unit design space.
    let ink = Color::hex(0x1e293b);
    let paper = Color::hex(0xf1f5f9);
    let mut scene = Scene::new();
    let p = Point::new;
    let mut tile = Path::new();
    tile.move_to(p(25., 6.))
        .line_to(p(39., 6.))
        .cubic_to(p(53.2, 6.), p(58., 10.8), p(58., 25.))
        .line_to(p(58., 39.))
        .cubic_to(p(58., 53.2), p(53.2, 58.), p(39., 58.))
        .line_to(p(25., 58.))
        .cubic_to(p(10.8, 58.), p(6., 53.2), p(6., 39.))
        .line_to(p(6., 25.))
        .cubic_to(p(6., 10.8), p(10.8, 6.), p(25., 6.))
        .close();
    scene.fill_path(&tile, FillRule::NonZero, ink);
    scene.push_clip_path(&tile, FillRule::NonZero);

    // The low-pass response and its cutoff handle share the same curve.
    let response = |x: f32| 19. + 27. / (1. + (-(x - 34.) / 4.1).exp());
    let mut line = Path::new();
    line.move_to(p(0., response(0.)));
    for i in 1..=128 {
        let x = i as f32 / 2.;
        line.line_to(p(x, response(x)));
    }

    // Open up the halftone at Finder sizes and leave a clear gutter under the line.
    let spacing = match size {
        16 | 32 => 6.,
        64 => 4.,
        _ => 3.,
    };
    for col in 0..=(64.0_f32 / spacing) as u32 {
        let x = col as f32 * spacing;
        let edge = response(x);
        for row in 0..=(64.0_f32 / spacing) as u32 {
            let y = 2. + row as f32 * spacing;
            let depth = y - edge;
            if depth > 2.9 {
                let radius = spacing * (0.18 + 0.29 * (depth / 23.).min(1.));
                scene.fill_circle(p(x, y), radius, paper);
            }
        }
    }
    let width = if size <= 32 { 3.5 } else { 2.38 };
    scene.stroke_path(&line, &Stroke::width(width), paper);
    let cutoff = p(30., response(30.));
    scene.fill_circle(cutoff, 6.5, ink);
    scene.fill_circle(cutoff, 5.6, paper);
    scene.fill_circle(cutoff, 2.75, ink);
    scene.pop_clip();
    Ok(CpuRenderer::new().render(&scene, (size, size), size as f32 / 64.))
}

#[cfg(test)]
mod icon_tests {
    use super::icon;

    #[test]
    fn rejects_unsupported_sizes_before_rendering() {
        for size in [0, 15, 48, 65, u32::MAX - 63] {
            assert!(icon(size).is_err());
        }
    }

    #[test]
    fn mac_icon_sizes_keep_the_filter_handle_and_halftone() {
        for size in [16, 32, 64, 128, 256, 512, 1024] {
            let image = icon(size).unwrap();
            assert_eq!((image.width, image.height), (size, size));
            assert_eq!(image.pixel(0, 0)[3], 0);
            assert_eq!(image.pixel(size - 1, size - 1)[3], 0);
            assert!(
                image
                    .data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| (1..255).contains(&p[3]))
            );
            let sample = |x, y| image.pixel(x * size / 64, y * size / 64);
            assert_eq!(sample(32, 12), [30, 41, 59, 255]);
            assert!(sample(30, 26)[0] < 100, "{size}px cutoff center");
            assert!(sample(30, 22)[0] > 150, "{size}px cutoff ring");
            // The passband is stippled, the area above the curve stays solid.
            let bright = |left: u32, top: u32| {
                (top..top + size / 4)
                    .any(|y| (left..left + size / 4).any(|x| image.pixel(x, y)[0] > 100))
            };
            assert!(bright(size / 4, size * 9 / 16), "{size}px halftone");
            assert!(!bright(size * 5 / 8, size / 4), "{size}px background");
        }
    }
}
