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
    use patch_canvas::look::{badge::badge, palette::DAY};
    if size == 0 || !size.is_multiple_of(64) {
        return Err("icon size must be a positive multiple of 64".into());
    }
    let len = (size as usize)
        .checked_mul(size as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or("icon is too large")?;
    let mut data = Vec::new();
    data.try_reserve_exact(len).map_err(|e| e.to_string())?;
    let b = badge();
    let k = size / 64;
    for y in 0..size {
        for x in 0..size {
            let c = DAY[b.dots[((y / k) * 64 + x / k) as usize] as usize];
            let mut inside = 0;
            for sy in 0..8 {
                for sx in 0..8 {
                    let px = (x as f64 + (sx as f64 + 0.5) / 8.) / k as f64;
                    let py = (y as f64 + (sy as f64 + 0.5) / 8.) / k as f64;
                    let dx = (17.7 - px).max(px - 46.3).max(0.);
                    let dy = (17.7 - py).max(py - 46.3).max(0.);
                    if (6. ..58.).contains(&px) && (6. ..58.).contains(&py) && dx.hypot(dy) <= 11.7
                    {
                        inside += 1;
                    }
                }
            }
            data.extend_from_slice(&[
                c[0],
                c[1],
                c[2],
                (inside as f64 * 255. / 64.).round_ties_even() as u8,
            ]);
        }
    }
    Ok(ferritron::gpu_view::fng::RgbaImage {
        width: size,
        height: size,
        data,
    })
}

#[cfg(test)]
mod icon_tests {
    use super::icon;
    #[test]
    fn sizes_dots_and_smooth_alpha() {
        assert!(icon(0).is_err());
        assert!(icon(32).is_err());
        assert!(icon(65).is_err());
        let small = icon(64).unwrap();
        let large = icon(128).unwrap();
        assert_eq!(small.pixel(0, 0)[3], 0);
        assert_eq!(small.pixel(6, 6)[3], 0);
        assert_eq!(small.pixel(32, 6)[3], 255);
        assert!(
            small
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[3] < 255)
        );
        for y in 0..128 {
            for x in 0..128 {
                assert_eq!(large.pixel(x, y)[..3], small.pixel(x / 2, y / 2)[..3]);
                assert_eq!(large.pixel(x, y)[3], large.pixel(127 - x, y)[3]);
                assert_eq!(large.pixel(x, y)[3], large.pixel(x, 127 - y)[3]);
            }
        }
    }
}
