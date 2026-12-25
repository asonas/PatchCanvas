use super::{
    palette::{COLOURS, Palette},
    screen::Screen,
};
use ferritron::gpu_view::{Frame, Gpu, GpuEditor, Input, Key, Modifiers, Ui, wgpu};
use std::time::Duration;

/// How dots and points belong together in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub px: u32,
    pub scale: f64,
    pub w: i32,
    pub h: i32,
}
impl Grid {
    /// Rounded physical dot size; edge dots may be clipped.
    pub fn new(width: u32, height: u32, scale: f64) -> Self {
        let px = (2. * scale).round().max(1.) as u32;
        Self {
            px,
            scale,
            w: width.div_ceil(px) as i32,
            h: height.div_ceil(px) as i32,
        }
    }
    pub fn of(ui: &Ui) -> Self {
        let scale = ui.scale_factor();
        Self::new(
            (ui.width() * scale).round() as u32,
            (ui.height() * scale).round() as u32,
            scale,
        )
    }
    pub fn dots(&self, points: f64) -> f64 {
        points * self.scale / self.px as f64
    }
    pub fn points(&self, dots: f64) -> f64 {
        dots * self.px as f64 / self.scale
    }

    fn input(&self, event: &Input) -> Input {
        let mut event = *event;
        match &mut event {
            Input::Press { x, y, .. }
            | Input::DoubleClick { x, y, .. }
            | Input::Move { x, y, .. }
            | Input::Release { x, y, .. }
            | Input::Wheel { x, y, .. }
            | Input::FilesDropped { x, y } => {
                *x = self.dots(*x);
                *y = self.dots(*y);
            }
            _ => {}
        }
        event
    }
}

/// An editor whose window is one picture of dots.
pub trait DotEditor: Sized + 'static {
    fn new(ui: &Ui) -> Self;
    /// Draws the whole picture, already sized in dots.
    fn draw(&mut self, screen: &mut Screen, ui: &Ui);
    fn palette(&self) -> &'static Palette;
    /// Positions are in dots, fractions included.
    fn input(&mut self, event: &Input, ui: &Ui) -> bool;
    fn wants_key(&self, key: Key, modifiers: Modifiers) -> bool;
    fn next_frame(&self) -> Option<Duration>;
}

const SHADER: &str = r#"
struct Look { colours: array<vec4<f32>, 74>, px: vec4<u32> };
@group(0) @binding(0) var dots: texture_2d<u32>;
@group(0) @binding(1) var<uniform> look: Look;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(vec2<u32>(pos.xy) / look.px.x);
    let index = min(textureLoad(dots, at, 0).r, 73u);
    return look.colours[index];
}
"#;

struct Painter {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    texture: Option<wgpu::Texture>,
    bind: Option<wgpu::BindGroup>,
    size: (i32, i32),
    last: Option<(Palette, u32)>,
    srgb: bool,
}
impl Painter {
    fn new(gpu: &Gpu) -> Self {
        let module = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("indexed dots"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("indexed dots"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(gpu.format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dot palette and size"),
            size: ((COLOURS + 1) * 16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            uniform,
            texture: None,
            bind: None,
            size: (0, 0),
            last: None,
            srgb: gpu.format.is_srgb(),
        }
    }
    fn render(&mut self, gpu: &Gpu, frame: &Frame, screen: &Screen, palette: &Palette, px: u32) {
        if screen.w == 0 || screen.h == 0 {
            return;
        }
        if self.size != (screen.w, screen.h) {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("dot indices"),
                size: wgpu::Extent3d {
                    width: screen.w as u32,
                    height: screen.h as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.bind = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dot picture"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &texture.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.uniform.as_entire_binding(),
                    },
                ],
            }));
            self.texture = Some(texture);
            self.size = (screen.w, screen.h);
        }
        if self.last.as_ref() != Some(&(*palette, px)) {
            let mut bytes = [0u8; (COLOURS + 1) * 16];
            for (i, colour) in palette.iter().enumerate() {
                for (j, value) in colour.iter().enumerate() {
                    let value = *value as f32 / 255.;
                    // Undo the render target's sRGB transfer, preserving palette bytes.
                    let value = if self.srgb {
                        if value <= 0.04045 {
                            value / 12.92
                        } else {
                            ((value + 0.055) / 1.055).powf(2.4)
                        }
                    } else {
                        value
                    };
                    bytes[i * 16 + j * 4..i * 16 + j * 4 + 4].copy_from_slice(&value.to_le_bytes());
                }
                bytes[i * 16 + 12..i * 16 + 16].copy_from_slice(&1f32.to_le_bytes());
            }
            bytes[COLOURS * 16..COLOURS * 16 + 4].copy_from_slice(&px.to_le_bytes());
            gpu.queue.write_buffer(&self.uniform, 0, &bytes);
            self.last = Some((*palette, px));
        }
        gpu.queue.write_texture(
            self.texture.as_ref().unwrap().as_image_copy(),
            &screen.dots,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(screen.w as u32),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: screen.w as u32,
                height: screen.h as u32,
                depth_or_array_layers: 1,
            },
        );
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("dot picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, self.bind.as_ref().unwrap(), &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

pub struct DotView<E> {
    editor: E,
    screen: Screen,
    painter: Option<Painter>,
    grid: Grid,
}
impl<E: DotEditor> DotView<E> {
    fn cpu(ui: &Ui) -> Self {
        Self {
            editor: E::new(ui),
            screen: Screen::default(),
            painter: None,
            grid: Grid::of(ui),
        }
    }
    fn draw(&mut self, ui: &Ui, width: u32, height: u32, scale: f64) {
        self.grid = Grid::new(width, height, scale);
        self.screen.resize(self.grid.w, self.grid.h);
        self.editor.draw(&mut self.screen, ui);
    }
}
impl<E: DotEditor> GpuEditor for DotView<E> {
    fn new(gpu: &Gpu, ui: &Ui) -> Self {
        let mut view = Self::cpu(ui);
        view.painter = Some(Painter::new(gpu));
        view
    }
    fn new_cpu(ui: &Ui) -> Option<Self> {
        Some(Self::cpu(ui))
    }
    fn render(&mut self, gpu: &Gpu, frame: &Frame, ui: &Ui) {
        self.draw(ui, frame.width, frame.height, frame.scale);
        let painter = self.painter.get_or_insert_with(|| Painter::new(gpu));
        painter.render(
            gpu,
            frame,
            &self.screen,
            self.editor.palette(),
            self.grid.px,
        );
    }
    fn render_cpu(&mut self, ui: &Ui, size: (u32, u32), scale: f64, out: &mut Vec<u8>) -> bool {
        self.draw(ui, size.0, size.1, scale);
        let stride = size.0 as usize * 4;
        out.resize(stride * size.1 as usize, 0);
        if stride == 0 {
            return true;
        }
        let px = self.grid.px as usize;
        let palette = self.editor.palette();
        for y in 0..size.1 as usize {
            if y % px != 0 {
                out.copy_within((y - 1) * stride..y * stride, y * stride);
                continue;
            }
            for (x, pixel) in out[y * stride..(y + 1) * stride]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .enumerate()
            {
                let index = self.screen.dots[y / px * self.screen.w as usize + x / px] as usize;
                let [r, g, b] = palette[index.min(COLOURS - 1)];
                pixel.copy_from_slice(&[b, g, r, 255]);
            }
        }
        true
    }
    fn input(&mut self, event: &Input, ui: &Ui) -> bool {
        // Input uses the last drawable's scale, including fractional DPI in CPU mode.
        self.editor.input(&self.grid.input(event), ui)
    }
    fn wants_key(&self, key: Key, modifiers: Modifiers) -> bool {
        self.editor.wants_key(key, modifiers)
    }
    fn next_frame(&self) -> Option<Duration> {
        self.editor.next_frame()
    }
}

#[cfg(test)]
mod view_tests;
