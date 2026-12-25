use super::*;

const PALETTE: Palette = {
    let mut colours = [[0; 3]; COLOURS];
    let mut i = 0;
    while i < COLOURS {
        colours[i] = [
            (i * 37 % 256) as u8,
            (i * 73 % 256) as u8,
            (i * 113 % 256) as u8,
        ];
        i += 1;
    }
    colours
};
struct Picture {
    input: Option<Input>,
}
impl DotEditor for Picture {
    fn new(_: &Ui) -> Self {
        Self { input: None }
    }
    fn draw(&mut self, screen: &mut Screen, _: &Ui) {
        for (i, dot) in screen.dots.iter_mut().enumerate() {
            *dot = (i % COLOURS) as u8;
        }
    }
    fn palette(&self) -> &'static Palette {
        &PALETTE
    }
    fn input(&mut self, input: &Input, _: &Ui) -> bool {
        self.input = Some(*input);
        true
    }
    fn wants_key(&self, _: Key, _: Modifiers) -> bool {
        false
    }
    fn next_frame(&self) -> Option<Duration> {
        None
    }
}

#[test]
fn cpu_grid_and_input() {
    let ui = Ui::for_tests::<crate::PatchCanvas>(640., 390.);
    let mut view = DotView::<Picture>::new_cpu(&ui).unwrap();
    let mut out = vec![];
    for (w, h, scale) in [(1280, 780, 1.), (2560, 1560, 2.), (1001, 777, 1.5)] {
        assert!(view.render_cpu(&ui, (w, h), scale, &mut out));
        let grid = Grid::new(w, h, scale);
        assert_eq!(grid.points(grid.dots(12.25)), 12.25);
        for y in 0..h {
            for x in 0..w {
                let index = ((y / grid.px) * grid.w as u32 + x / grid.px) as usize % COLOURS;
                let [r, g, b] = PALETTE[index];
                let at = (y * w + x) as usize * 4;
                assert_eq!(&out[at..at + 4], &[b, g, r, 255]);
            }
        }
        let pointer = out.as_ptr();
        let dots = view.screen.dots.as_ptr();
        view.render_cpu(&ui, (w, h), scale, &mut out);
        assert_eq!(pointer, out.as_ptr());
        assert_eq!(dots, view.screen.dots.as_ptr());
        let m = Modifiers::default();
        let button = ferritron::gpu_view::Button::Left;
        let events = [
            Input::Press {
                x: 13.25,
                y: -7.5,
                button,
                modifiers: m,
            },
            Input::DoubleClick {
                x: 13.25,
                y: -7.5,
                button,
                modifiers: m,
            },
            Input::Move {
                x: 13.25,
                y: -7.5,
                modifiers: m,
            },
            Input::Release {
                x: 13.25,
                y: -7.5,
                button,
                modifiers: m,
            },
            Input::Wheel {
                x: 13.25,
                y: -7.5,
                delta: 2.,
                delta_x: 3.,
                modifiers: m,
            },
            Input::FilesDropped { x: 13.25, y: -7.5 },
            Input::Char('a'),
            Input::PointerDelta {
                dx: 1.,
                dy: 2.,
                modifiers: m,
            },
        ];
        for event in events {
            assert!(view.input(&event, &ui));
            let delivered = view.editor.input.unwrap();
            match delivered {
                Input::Press { x, y, .. }
                | Input::DoubleClick { x, y, .. }
                | Input::Move { x, y, .. }
                | Input::Release { x, y, .. }
                | Input::Wheel { x, y, .. }
                | Input::FilesDropped { x, y } => {
                    assert_eq!(x, grid.dots(13.25));
                    assert_eq!(y, grid.dots(-7.5));
                }
                _ => assert_eq!(delivered, event),
            }
        }
    }
}

#[test]
fn gpu_matches_cpu_all_colours_and_resizes() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
        Ok(a) => a,
        Err(reason) => {
            eprintln!("skipped dot GPU comparison: {reason}");
            return;
        }
    };
    let (device, queue) = match pollster::block_on(adapter.request_device(&Default::default())) {
        Ok(pair) => pair,
        Err(reason) => {
            eprintln!("skipped dot GPU comparison: {reason}");
            return;
        }
    };
    let ui = Ui::for_tests::<crate::PatchCanvas>(1280., 780.);
    for format in [
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Bgra8UnormSrgb,
    ] {
        let gpu = Gpu {
            device: device.clone(),
            queue: queue.clone(),
            format,
        };
        let mut view = DotView::<Picture>::new(&gpu, &ui);
        let mut cpu = vec![];
        for (w, h, scale) in [
            (1280, 780, 1.),
            (2560, 1560, 2.),
            (1001, 777, 1.5),
            (1280, 780, 1.),
        ] {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            view.render(
                &gpu,
                &Frame::new(texture.create_view(&Default::default()), w, h, scale),
                &ui,
            );
            view.render_cpu(&ui, (w, h), scale, &mut cpu);
            let mut actual = ferritron::gpu_view::fng::gpu::read_texture_rgba8(
                &device,
                &queue,
                &texture,
                (w, h),
            );
            for pixel in actual.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            assert_eq!(actual.len(), cpu.len());
            let different = actual.iter().zip(&cpu).filter(|(a, b)| a != b).count();
            assert_eq!(different, 0, "{w}x{h} scale {scale} {format:?}");
        }
    }
}
