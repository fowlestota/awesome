use glam::Vec2;

use super::camera::Camera;
use super::canvas::{Canvas, Color, TextureId, Vertex};

/// A canvas and the camera to view it through.
pub struct Layer<'a> {
    pub camera: Camera,
    pub canvas: &'a Canvas,
}

/// How a texture is sampled when scaled.
#[derive(Clone, Copy, Debug)]
pub enum Filter {
    /// Hard pixel edges, for pixel art.
    Nearest,
    /// Smooth interpolation.
    Linear,
}

/// Draws layers into any texture view. [`Renderer`](super::Renderer) wraps
/// this for drawing to a window.
pub struct Painter {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    textures: Vec<wgpu::BindGroup>,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
}

impl Painter {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("2d pipeline layout"),
            bind_group_layouts: &[Some(&texture_layout)],
            immediate_size: 0,
        });

        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2,
            1 => Float32x2,
            2 => Float32x4,
            3 => Uint32,
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("2d pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let vertex_buffer = create_buffer(&device, wgpu::BufferUsages::VERTEX, 64 * 1024);
        let index_buffer = create_buffer(&device, wgpu::BufferUsages::INDEX, 16 * 1024);

        let mut painter = Self {
            device,
            queue,
            pipeline,
            texture_layout,
            textures: Vec::new(),
            vertex_buffer,
            index_buffer,
        };
        let white = painter.create_texture(1, 1, &[255; 4], Filter::Nearest);
        debug_assert_eq!(white, TextureId::WHITE);
        painter
    }

    /// Uploads an image of tightly packed, row-major RGBA8 pixels.
    ///
    /// # Panics
    ///
    /// If `rgba` is not exactly `width * height * 4` bytes.
    pub fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
        filter: Filter,
    ) -> TextureId {
        assert_eq!(rgba.len(), width as usize * height as usize * 4);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sprite"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Not sRGB: colors are blended as authored.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            size,
        );

        let filter = match filter {
            Filter::Nearest => wgpu::FilterMode::Nearest,
            Filter::Linear => wgpu::FilterMode::Linear,
        };
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: filter,
            min_filter: filter,
            ..Default::default()
        });
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprite"),
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        self.textures.push(bind_group);
        TextureId(self.textures.len() - 1)
    }

    /// Clears `target` and draws `layers` over it, back to front.
    ///
    /// `size` is the size of the target in logical pixels.
    pub fn paint(
        &mut self,
        target: &wgpu::TextureView,
        size: Vec2,
        clear: Color,
        layers: &[Layer],
    ) {
        // Flatten every layer into one vertex and one index buffer, applying
        // the cameras on the way.
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut draws = Vec::new();
        for layer in layers {
            let first_vertex = vertices.len() as i32;
            let first_index = indices.len() as u32;
            vertices.extend(layer.canvas.vertices.iter().map(|v| Vertex {
                position: layer.camera.world_to_clip(v.position.into(), size).into(),
                ..*v
            }));
            indices.extend_from_slice(&layer.canvas.indices);
            draws.extend(layer.canvas.batches.iter().map(|batch| {
                let range = batch.indices.start + first_index..batch.indices.end + first_index;
                (batch.texture, range, first_vertex)
            }));
        }
        self.upload(
            bytemuck::cast_slice(&vertices),
            bytemuck::cast_slice(&indices),
        );

        let [r, g, b, a] = clear.0.map(f64::from);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("2d pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            for (texture, range, base_vertex) in draws {
                pass.set_bind_group(0, &self.textures[texture.0], &[]);
                pass.draw_indexed(range, base_vertex, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Copies this frame's geometry to the GPU, growing the buffers if needed.
    fn upload(&mut self, vertices: &[u8], indices: &[u8]) {
        for (buffer, data) in [
            (&mut self.vertex_buffer, vertices),
            (&mut self.index_buffer, indices),
        ] {
            if data.len() as u64 > buffer.size() {
                let size = (data.len() as u64).next_power_of_two();
                *buffer = create_buffer(&self.device, buffer.usage(), size);
            }
            self.queue.write_buffer(buffer, 0, data);
        }
    }
}

fn create_buffer(device: &wgpu::Device, usage: wgpu::BufferUsages, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
