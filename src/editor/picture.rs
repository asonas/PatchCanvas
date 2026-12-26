//! Headless rendering uses the same editor, document and audio instance as a window.
use super::*;
use ferritron::{gpu_view::fng::RgbaImage, testing::Harness};
use std::path::Path;

pub struct Options {
    pub size: (u32, u32),
    pub scale: f64,
    pub night: bool,
    pub presets: bool,
    pub seconds: f64,
    pub select: Option<String>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            size: (1280, 780),
            scale: 2.0,
            night: false,
            presets: false,
            seconds: 2.0,
            select: None,
        }
    }
}

pub fn render(file: &Path, out: &Path, options: &Options) -> Result<Duration, String> {
    if options.size.0 < 900
        || options.size.1 < 560
        || options.size.0 > 2600
        || options.size.1 > 1700
        || !options.scale.is_finite()
        || !(0.25..=4.0).contains(&options.scale)
        || !options.seconds.is_finite()
        || !(0.0..=300.0).contains(&options.seconds)
    {
        return Err("invalid picture size, scale or duration".into());
    }
    let mut h = Harness::<crate::PatchCanvas>::new(48000.0, 1600);
    let shared = h.instance().shared::<Shared>().unwrap();
    shared.document.open(file).map_err(|e| e.to_string())?;
    let grid = Grid::new(
        (options.size.0 as f64 * options.scale).round() as u32,
        (options.size.1 as f64 * options.scale).round() as u32,
        options.scale,
    );
    // The headless Ui has scale one; give it the drawable's actual dot extent.
    let mut ui = Ui::for_tests::<crate::PatchCanvas>(grid.w as f64 * 2.0, grid.h as f64 * 2.0);
    ui.attach_instance_for_tests(h.instance().clone());
    let mut e = Editor::with_theme(&ui, options.night);
    if options.presets {
        e.toggle_drawer(&ui);
    }
    if let Some(id) = &options.select {
        if shared.document.snapshot().patch.module(id).is_none() {
            return Err(format!("unknown module: {id}"));
        }
        e.selected = vec![id.clone()];
        e.last_selected = Some(id.clone());
    }
    let mut screen = Screen::new(grid.w, grid.h);
    let mut left = [0.0; 1600];
    let mut right = [0.0; 1600];
    for i in 0..(options.seconds * 30.0).ceil() as usize {
        h.process(&mut [&mut left, &mut right]);
        e.frame_time = Some(Duration::from_secs_f64((i + 1) as f64 / 30.0));
        e.draw(&mut screen, &ui);
    }
    e.changed = true;
    let start = Instant::now();
    e.draw(&mut screen, &ui);
    let elapsed = start.elapsed();
    image(
        &screen,
        e.palette(),
        grid,
        (options.size.0 as f64 * options.scale).round() as u32,
        (options.size.1 as f64 * options.scale).round() as u32,
    )
    .save_png(out)
    .map_err(|e| e.to_string())?;
    Ok(elapsed)
}

pub(super) fn image(
    screen: &Screen,
    palette: &Palette,
    grid: Grid,
    width: u32,
    height: u32,
) -> RgbaImage {
    let mut data = vec![0; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let index =
                screen.dots[(y / grid.px) as usize * screen.w as usize + (x / grid.px) as usize];
            let [r, g, b] = palette[index as usize];
            let at = (y as usize * width as usize + x as usize) * 4;
            data[at..at + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    RgbaImage {
        width,
        height,
        data,
    }
}
