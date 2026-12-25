use super::*;
use crate::look::view::DotView;
use ferritron::gpu_view::{Frame, Gpu, GpuEditor};

#[test]
fn gpu_matches_cpu_editor_retina() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("skipped editor GPU comparison: {e}");
            return;
        }
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let gpu = Gpu {
        device: device.clone(),
        queue: queue.clone(),
        format: wgpu::TextureFormat::Bgra8Unorm,
    };
    let mut r = Rig::new();
    let mut view = DotView::<Editor>::new(&gpu, &r.ui);
    let mut cpu = Vec::new();
    for busy in [false, true] {
        if busy {
            let mut patch = simple();
            patch.connect(port("filter", 0), port("scale", 0)).unwrap();
            patch.connect(port("scale", 0), port("filter", 0)).unwrap();
            r.set(patch);
            let a = r.pos("filter") * 2.0;
            view.input(
                &Input::Press {
                    x: a.x as f64,
                    y: a.y as f64,
                    button: Button::Left,
                    modifiers: Modifiers::default(),
                },
                &r.ui,
            );
            view.input(
                &Input::Release {
                    x: a.x as f64,
                    y: a.y as f64,
                    button: Button::Left,
                    modifiers: Modifiers::default(),
                },
                &r.ui,
            );
        }
        let (w, h) = (2560, 1560);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("editor comparison"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        view.render(
            &gpu,
            &Frame::new(texture.create_view(&Default::default()), w, h, 2.0),
            &r.ui,
        );
        view.render_cpu(&r.ui, (w, h), 2.0, &mut cpu);
        let mut actual =
            ferritron::gpu_view::fng::gpu::read_texture_rgba8(&device, &queue, &texture, (w, h));
        for pixel in actual.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        assert_eq!(actual, cpu, "busy: {busy}");
    }
}
