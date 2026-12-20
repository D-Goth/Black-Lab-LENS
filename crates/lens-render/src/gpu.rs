use std::collections::HashMap;
use std::sync::mpsc;

use lens_core::{
    BlendMode, Filter, FilterKind, Scene, SceneCollection, SceneItem, Source, Transform,
};

use crate::RenderError;
use crate::params::{Canvas, ITEM_BYTES, item_uniform, to_bytes};
use crate::readout::{Planar, Readout};

pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

// [RND-04]
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

struct SourceTexture {
    view: wgpu::TextureView,
    texture: wgpu::Texture,
    width: u32,
    height: u32,
    render: bool,
}

// [RND-05]
pub struct Compositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: String,
    canvas: Canvas,
    layout: wgpu::BindGroupLayout,
    pipelines: HashMap<BlendMode, wgpu::RenderPipeline>,
    linear: wgpu::Sampler,
    target: Target,
    small: Option<Target>,
    textures: HashMap<u32, SourceTexture>,
    yuv_layout: wgpu::BindGroupLayout,
    yuv_pipeline: wgpu::RenderPipeline,
    planes: HashMap<u32, YuvPlane>,
    uniforms: Vec<wgpu::Buffer>,
    next_uniform: usize,
    readout: Readout,
    overlay: bool,
    pipelined: bool,
}

struct YuvPlane {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

// [RND-42]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProgramView {
    Scene(u32),
    Transition {
        from: u32,
        to: u32,
        kind: Transition,
        progress: f32,
    },
}

const BLENDS: [BlendMode; 7] = [
    BlendMode::Normal,
    BlendMode::Additive,
    BlendMode::Subtract,
    BlendMode::Screen,
    BlendMode::Multiply,
    BlendMode::Lighten,
    BlendMode::Darken,
];

// [RND-06]
fn blend_state(mode: BlendMode) -> wgpu::BlendState {
    use wgpu::{BlendComponent as C, BlendFactor as F, BlendOperation as O};
    let comp = |src, dst, op| C {
        src_factor: src,
        dst_factor: dst,
        operation: op,
    };
    let alpha = comp(F::One, F::OneMinusSrcAlpha, O::Add);
    let color = match mode {
        BlendMode::Normal => comp(F::One, F::OneMinusSrcAlpha, O::Add),
        BlendMode::Additive => comp(F::One, F::One, O::Add),
        BlendMode::Subtract => comp(F::One, F::One, O::ReverseSubtract),
        BlendMode::Screen => comp(F::One, F::OneMinusSrc, O::Add),
        BlendMode::Multiply => comp(F::Dst, F::OneMinusSrcAlpha, O::Add),
        BlendMode::Lighten => comp(F::One, F::One, O::Max),
        BlendMode::Darken => comp(F::One, F::One, O::Min),
    };
    wgpu::BlendState { color, alpha }
}

fn yuv_pipeline(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("i420"),
        source: wgpu::ShaderSource::Wgsl(include_str!("yuv.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("i420"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("i420"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("i420"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    (layout, pipeline)
}

fn padded_row(width: u32) -> u32 {
    let row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    row.div_ceil(align) * align
}

impl Compositor {
    // [RND-07]
    pub fn new(canvas: Canvas) -> Result<Self, RenderError> {
        if canvas.width == 0 || canvas.height == 0 || canvas.width > 8192 || canvas.height > 8192 {
            return Err(RenderError::Size);
        }
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|e| RenderError::NoAdapter(e.to_string()))?;
        let name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("lens-render"),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| RenderError::Device(e.to_string()))?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("compose"),
            source: wgpu::ShaderSource::Wgsl(include_str!("compose.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("item"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("compose"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = BLENDS
            .iter()
            .map(|&mode| {
                let p = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("compose"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some("fs"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FORMAT,
                            blend: Some(blend_state(mode)),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                });
                (mode, p)
            })
            .collect();
        let (yuv_layout, yuv_pipeline) = yuv_pipeline(&device);
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let target = Target::new(&device, canvas.width, canvas.height);
        let readout = Readout::new(&device);
        Ok(Self {
            device,
            queue,
            adapter: name,
            canvas,
            layout,
            pipelines,
            linear,
            target,
            small: None,
            textures: HashMap::new(),
            yuv_layout,
            yuv_pipeline,
            planes: HashMap::new(),
            uniforms: Vec::new(),
            next_uniform: 0,
            readout,
            overlay: false,
            pipelined: false,
        })
    }

    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    pub fn canvas(&self) -> Canvas {
        self.canvas
    }

    // [RND-08]
    pub fn upload(
        &mut self,
        source: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), RenderError> {
        if width == 0 || height == 0 || width > 8192 || height > 8192 {
            return Err(RenderError::Size);
        }
        if rgba.len() != (width as usize) * (height as usize) * 4 {
            return Err(RenderError::Size);
        }
        let reuse = self
            .textures
            .get(&source)
            .is_some_and(|t| t.width == width && t.height == height);
        if !reuse {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("source"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.textures.insert(
                source,
                SourceTexture {
                    view,
                    texture,
                    width,
                    height,
                    render: false,
                },
            );
        }
        let Some(slot) = self.textures.get(&source) else {
            return Err(RenderError::Size);
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &slot.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }

    pub fn has_source(&self, source: u32) -> bool {
        self.textures.contains_key(&source)
    }

    pub fn retain(&mut self, keep: &[u32]) {
        self.textures
            .retain(|id, _| keep.contains(id) || *id >= LAYER_FIRST);
        self.planes.retain(|id, _| keep.contains(id));
    }

    // [RND-27]
    pub fn upload_i420(
        &mut self,
        source: u32,
        width: u32,
        height: u32,
        data: &[u8],
    ) -> Result<(), RenderError> {
        if width == 0
            || height == 0
            || width > 8192
            || height > 8192
            || !width.is_multiple_of(2)
            || !height.is_multiple_of(2)
        {
            return Err(RenderError::Size);
        }
        let rows = height * 3 / 2;
        if data.len() != (width as usize) * (rows as usize) {
            return Err(RenderError::Size);
        }
        let plane_ok = self
            .planes
            .get(&source)
            .is_some_and(|p| p.texture.width() == width && p.texture.height() == rows);
        if !plane_ok {
            let plane = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("i420"),
                size: wgpu::Extent3d {
                    width,
                    height: rows,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let mut size = [0u8; 16];
            size[..4].copy_from_slice(&width.to_le_bytes());
            size[4..8].copy_from_slice(&height.to_le_bytes());
            let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("i420"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue.write_buffer(&uniform, 0, &size);
            let plane_view = plane.create_view(&wgpu::TextureViewDescriptor::default());
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("i420"),
                layout: &self.yuv_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&plane_view),
                    },
                ],
            });
            self.planes.insert(
                source,
                YuvPlane {
                    texture: plane,
                    group,
                },
            );
        }
        let target_ok = self
            .textures
            .get(&source)
            .is_some_and(|t| t.render && t.width == width && t.height == height);
        if !target_ok {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("video"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.textures.insert(
                source,
                SourceTexture {
                    view,
                    texture,
                    width,
                    height,
                    render: true,
                },
            );
        }
        let (Some(plane), Some(target)) = (self.planes.get(&source), self.textures.get(&source))
        else {
            return Err(RenderError::Size);
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &plane.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: Some(rows),
            },
            wgpu::Extent3d {
                width,
                height: rows,
                depth_or_array_layers: 1,
            },
        );
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("i420"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("i420"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.yuv_pipeline);
            pass.set_bind_group(0, &plane.group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        Ok(())
    }

    // [RND-26]
    fn ensure_scene_target(&mut self, source: u32) {
        let (width, height) = (self.canvas.width, self.canvas.height);
        if self
            .textures
            .get(&source)
            .is_some_and(|t| t.render && t.width == width && t.height == height)
        {
            return;
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.textures.insert(
            source,
            SourceTexture {
                view,
                texture,
                width,
                height,
                render: true,
            },
        );
    }

    // [RND-43]
    fn uniform(&mut self, bytes: &[u8]) -> wgpu::Buffer {
        if self.next_uniform == self.uniforms.len() {
            self.uniforms
                .push(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("item"),
                    size: ITEM_BYTES as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
        }
        let buffer = self.uniforms[self.next_uniform].clone();
        self.next_uniform += 1;
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }

    fn submit(&mut self, encoder: wgpu::CommandEncoder) -> wgpu::SubmissionIndex {
        let index = self.queue.submit([encoder.finish()]);
        self.next_uniform = 0;
        if self.uniforms.len() > UNIFORM_POOL_MAX {
            self.uniforms.truncate(UNIFORM_POOL_MAX);
        }
        index
    }

    fn draws(
        &mut self,
        scene: &Scene,
        sources: &[Source],
        scenes: Option<&SceneCollection>,
        time: f32,
    ) -> Vec<(BlendMode, wgpu::BindGroup)> {
        let logical = Canvas {
            width: lens_core::CANVAS_W as u32,
            height: lens_core::CANVAS_H as u32,
        };
        let mut draws = Vec::new();
        for item in scene.items.iter().rev().filter(|i| scene.shown(i)) {
            let Some(src) = sources.iter().find(|s| s.id == item.source) else {
                continue;
            };
            let Some(tex) = self.textures.get(&item.source) else {
                continue;
            };
            let nested = match (&src.kind, scenes) {
                (lens_core::SourceKind::Scene { scene }, Some(all)) => all
                    .scene(*scene)
                    .map(|s| s.filters.as_slice())
                    .unwrap_or_default(),
                _ => &[],
            };
            let combined: Vec<Filter>;
            let filters = if nested.is_empty() {
                &src.filters
            } else {
                combined = nested.iter().chain(&src.filters).cloned().collect();
                &combined
            };
            let uniform = item_uniform(item, filters, logical, (tex.width, tex.height), time);
            let view = tex.view.clone();
            let buffer = self.uniform(&to_bytes(&uniform));
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("item"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.linear),
                    },
                ],
            });
            draws.push((item.blend, group));
        }
        draws
    }

    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        draws: &[(BlendMode, wgpu::BindGroup)],
        clear: Option<wgpu::Color>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("compose"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (blend, group) in draws {
            let Some(pipeline) = self.pipelines.get(blend) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..6, 0..1);
        }
    }

    fn nested(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scenes: &SceneCollection,
        root: u32,
        time: f32,
    ) {
        for (source, child) in scenes.nested_order(root) {
            let Some(child_scene) = scenes.scene(child) else {
                continue;
            };
            self.ensure_scene_target(source);
            let draws = self.draws(child_scene, &scenes.sources, Some(scenes), time);
            let Some(view) = self.textures.get(&source).map(|t| t.view.clone()) else {
                continue;
            };
            self.pass(encoder, &view, &draws, Some(wgpu::Color::TRANSPARENT));
        }
    }

    fn encoder(&self) -> wgpu::CommandEncoder {
        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            })
    }

    fn finish(
        &mut self,
        mut encoder: wgpu::CommandEncoder,
        small: bool,
    ) -> Result<Frame, RenderError> {
        match (small, &self.small) {
            (true, Some(t)) => t.copy(&mut encoder),
            _ => self.target.copy(&mut encoder),
        }
        self.submit(encoder);
        match (small, &self.small) {
            (true, Some(t)) => t.read(&self.device),
            _ => self.target.read(&self.device),
        }
    }

    // [RND-37]
    fn root_draws(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scenes: &SceneCollection,
        root: u32,
        layer: u32,
        time: f32,
    ) -> Vec<(BlendMode, wgpu::BindGroup)> {
        let Some(scene) = scenes.scene(root) else {
            return Vec::new();
        };
        let draws = self.draws(scene, &scenes.sources, Some(scenes), time);
        if !scene.filters.iter().any(|f| f.enabled) {
            return draws;
        }
        self.ensure_scene_target(layer);
        if let Some(view) = self.textures.get(&layer).map(|t| t.view.clone()) {
            self.pass(encoder, &view, &draws, Some(wgpu::Color::TRANSPARENT));
        }
        let whole = Scene {
            id: 0,
            name: String::new(),
            items: vec![SceneItem {
                id: 0,
                source: layer,
                visible: true,
                locked: false,
                transform: Transform::default(),
                blend: BlendMode::Normal,
                scale_filter: lens_core::ScaleFilter::Auto,
                group: None,
            }],
            filters: Vec::new(),
            groups: Vec::new(),
        };
        let source = Source {
            id: layer,
            name: String::new(),
            kind: lens_core::SourceKind::Scene { scene: 0 },
            filters: scene.filters.clone(),
        };
        self.draws(&whole, &[source], None, time)
    }

    // [RND-09]
    pub fn render(
        &mut self,
        scenes: &SceneCollection,
        root: u32,
        time: f32,
    ) -> Result<Frame, RenderError> {
        let mut encoder = self.encoder();
        self.compose(&mut encoder, scenes, ProgramView::Scene(root), time);
        self.finish(encoder, false)
    }

    // [RND-44]
    pub fn program(
        &mut self,
        scenes: &SceneCollection,
        view: ProgramView,
        time: f32,
        nv12: bool,
        preview: Option<(u32, u32)>,
    ) -> Result<(Option<Planar>, Option<Frame>), RenderError> {
        let (w, h) = (self.canvas.width, self.canvas.height);
        let nv12 = nv12 && w.is_multiple_of(2) && h.is_multiple_of(2);
        let preview = preview.filter(|(pw, ph)| (1..=4096).contains(pw) && (1..=4096).contains(ph));
        let mut encoder = self.encoder();
        self.compose(&mut encoder, scenes, view, time);
        self.readout.encode(
            (&self.device, &self.queue),
            &mut encoder,
            &self.target.view,
            (w, h),
            nv12,
            preview,
        );
        let index = self.submit(encoder);
        self.readout.read(
            &self.device,
            &index,
            (nv12, preview.is_some()),
            self.pipelined,
        )
    }

    // [RND-51]
    pub fn set_pipelined(&mut self, on: bool) {
        self.pipelined = on;
    }

    // [RND-47]
    pub fn set_overlay(&mut self, image: Option<&crate::Canvas2D>) -> Result<(), RenderError> {
        match image {
            Some(c) => {
                self.upload(LAYER_DRAWING, c.width, c.height, &c.rgba)?;
                self.overlay = true;
            }
            None => {
                self.overlay = false;
                self.textures.remove(&LAYER_DRAWING);
            }
        }
        Ok(())
    }

    // [RND-48]
    fn overlay_pass(&mut self, encoder: &mut wgpu::CommandEncoder, time: f32) {
        if !self.overlay || !self.textures.contains_key(&LAYER_DRAWING) {
            return;
        }
        let whole = Scene {
            id: 0,
            name: String::new(),
            items: vec![SceneItem {
                id: 0,
                source: LAYER_DRAWING,
                visible: true,
                locked: false,
                transform: Transform::default(),
                blend: BlendMode::Normal,
                scale_filter: lens_core::ScaleFilter::Auto,
                group: None,
            }],
            filters: Vec::new(),
            groups: Vec::new(),
        };
        let source = Source {
            id: LAYER_DRAWING,
            name: String::new(),
            kind: lens_core::SourceKind::Scene { scene: 0 },
            filters: Vec::new(),
        };
        let draws = self.draws(&whole, &[source], None, time);
        self.pass(encoder, &self.target.view, &draws, None);
    }

    fn compose(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scenes: &SceneCollection,
        view: ProgramView,
        time: f32,
    ) {
        match view {
            ProgramView::Scene(root) => {
                self.nested(encoder, scenes, root, time);
                let draws = self.root_draws(encoder, scenes, root, LAYER_ROOT, time);
                self.pass(encoder, &self.target.view, &draws, Some(wgpu::Color::BLACK));
            }
            ProgramView::Transition {
                from,
                to,
                kind,
                progress,
            } => self.compose_transition(encoder, scenes, (from, to), kind, progress, time),
        }
        self.overlay_pass(encoder, time);
    }

    // [RND-34]
    pub fn render_preview(
        &mut self,
        scenes: &SceneCollection,
        root: u32,
        time: f32,
    ) -> Result<Frame, RenderError> {
        if self.small.is_none() {
            self.small = Some(Target::new(&self.device, PREVIEW_W, PREVIEW_H));
        }
        let mut encoder = self.encoder();
        self.nested(&mut encoder, scenes, root, time);
        let draws = self.root_draws(&mut encoder, scenes, root, LAYER_PREVIEW, time);
        if let Some(small) = &self.small {
            self.pass(&mut encoder, &small.view, &draws, Some(wgpu::Color::BLACK));
        }
        self.finish(encoder, true)
    }

    // [RND-35]
    pub fn render_transition(
        &mut self,
        scenes: &SceneCollection,
        from: u32,
        to: u32,
        kind: Transition,
        progress: f32,
        time: f32,
    ) -> Result<Frame, RenderError> {
        let mut encoder = self.encoder();
        self.compose_transition(&mut encoder, scenes, (from, to), kind, progress, time);
        self.finish(encoder, false)
    }

    fn compose_transition(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scenes: &SceneCollection,
        (from, to): (u32, u32),
        kind: Transition,
        progress: f32,
        time: f32,
    ) {
        for (layer, root) in [(LAYER_FROM, from), (LAYER_TO, to)] {
            self.nested(encoder, scenes, root, time);
            self.ensure_scene_target(layer);
            let draws = scenes
                .scene(root)
                .map(|scene| self.draws(scene, &scenes.sources, Some(scenes), time))
                .unwrap_or_default();
            if let Some(view) = self.textures.get(&layer).map(|t| t.view.clone()) {
                self.pass(encoder, &view, &draws, Some(wgpu::Color::TRANSPARENT));
            }
        }
        let layers = transition_layers(kind, progress);
        let mut items = Vec::new();
        let mut sources = Vec::new();
        for (i, (layer, x, opacity)) in layers.iter().enumerate() {
            let root = if *layer == LAYER_FROM { from } else { to };
            let mut filters: Vec<Filter> = scenes
                .scene(root)
                .map(|s| s.filters.clone())
                .unwrap_or_default();
            items.push(SceneItem {
                id: i as u32,
                source: *layer,
                visible: *opacity > 0.0,
                locked: false,
                transform: Transform {
                    x: *x,
                    ..Transform::default()
                },
                blend: BlendMode::Normal,
                scale_filter: lens_core::ScaleFilter::Auto,
                group: None,
            });
            sources.push(Source {
                id: *layer,
                name: String::new(),
                kind: lens_core::SourceKind::Scene { scene: 0 },
                filters: {
                    filters.push(Filter {
                        id: 0,
                        kind: FilterKind::Opacity,
                        name: String::new(),
                        enabled: true,
                        values: vec![("opacity".to_owned(), opacity * 100.0)],
                    });
                    filters
                },
            });
        }
        items.reverse();
        let mix = Scene {
            id: 0,
            name: String::new(),
            items,
            filters: Vec::new(),
            groups: Vec::new(),
        };
        let draws = self.draws(&mix, &sources, None, time);
        self.pass(encoder, &self.target.view, &draws, Some(wgpu::Color::BLACK));
    }
}

const UNIFORM_POOL_MAX: usize = 1024;
const PREVIEW_W: u32 = 640;
const PREVIEW_H: u32 = 360;
const LAYER_FROM: u32 = u32::MAX - 1;
const LAYER_TO: u32 = u32::MAX - 2;
const LAYER_ROOT: u32 = u32::MAX - 3;
const LAYER_PREVIEW: u32 = u32::MAX - 4;
const LAYER_DRAWING: u32 = u32::MAX - 5;
const LAYER_FIRST: u32 = u32::MAX - 15;

// [RND-36]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    Cut,
    Fade,
    Black,
    Slide,
}

impl Transition {
    pub fn parse(s: &str) -> Self {
        match s {
            "cut" => Self::Cut,
            "black" => Self::Black,
            "slide" => Self::Slide,
            _ => Self::Fade,
        }
    }
}

pub fn transition_layers(kind: Transition, progress: f32) -> [(u32, f32, f32); 2] {
    let p = progress.clamp(0.0, 1.0);
    let w = lens_core::CANVAS_W;
    match kind {
        Transition::Cut => [(LAYER_FROM, 0.0, 0.0), (LAYER_TO, 0.0, 1.0)],
        Transition::Fade => [(LAYER_FROM, 0.0, 1.0), (LAYER_TO, 0.0, p)],
        Transition::Black => [
            (LAYER_FROM, 0.0, (1.0 - p * 2.0).max(0.0)),
            (LAYER_TO, 0.0, (p * 2.0 - 1.0).max(0.0)),
        ],
        Transition::Slide => [(LAYER_FROM, -p * w, 1.0), (LAYER_TO, (1.0 - p) * w, 1.0)],
    }
}

struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    padded_row: u32,
    width: u32,
    height: u32,
}

impl Target {
    fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("program"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let padded = padded_row(width);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            texture,
            view,
            readback,
            padded_row: padded,
            width,
            height,
        }
    }

    fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn read(&self, device: &wgpu::Device) -> Result<Frame, RenderError> {
        let slice = self.readback.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| RenderError::Device(e.to_string()))?;
        rx.recv()
            .map_err(|e| RenderError::Device(e.to_string()))?
            .map_err(|e| RenderError::Device(e.to_string()))?;
        let row = (self.width * 4) as usize;
        let mut rgba = Vec::with_capacity(row * self.height as usize);
        {
            let data = slice
                .get_mapped_range()
                .map_err(|e| RenderError::Device(e.to_string()))?;
            for chunk in data.chunks(self.padded_row as usize) {
                rgba.extend_from_slice(&chunk[..row]);
            }
        }
        self.readback.unmap();
        Ok(Frame {
            width: self.width,
            height: self.height,
            rgba,
        })
    }
}
