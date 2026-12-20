use std::collections::VecDeque;
use std::sync::mpsc;

use crate::RenderError;
use crate::gpu::Frame;

// [RND-38]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planar {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

struct Plane {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
    row: u32,
    padded: u32,
    offset: u64,
}

impl Plane {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
        texel: u32,
        offset: u64,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("readout"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let row = width * texel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        Self {
            texture,
            view,
            width,
            height,
            row,
            padded: row.div_ceil(align) * align,
            offset,
        }
    }

    fn bytes(&self) -> u64 {
        u64::from(self.padded) * u64::from(self.height)
    }

    fn copy(&self, encoder: &mut wgpu::CommandEncoder, buffer: &wgpu::Buffer) {
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: self.offset,
                    bytes_per_row: Some(self.padded),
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

    fn unpack(&self, mapped: &[u8], out: &mut Vec<u8>) {
        let start = self.offset as usize;
        let end = start + self.bytes() as usize;
        for chunk in mapped[start..end].chunks(self.padded as usize) {
            out.extend_from_slice(&chunk[..self.row as usize]);
        }
    }
}

type MapResult = Result<(), wgpu::BufferAsyncError>;

struct Pending {
    slot: usize,
    index: wgpu::SubmissionIndex,
    rx: mpsc::Receiver<MapResult>,
}

// [RND-49]
struct Output {
    planes: Vec<Plane>,
    buffers: [wgpu::Buffer; 2],
    group: wgpu::BindGroup,
    pending: VecDeque<Pending>,
    encoded: Option<usize>,
}

impl Output {
    fn wait(device: &wgpu::Device, p: &Pending) -> Result<(), RenderError> {
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(p.index.clone()),
                timeout: None,
            })
            .map_err(|e| RenderError::Device(e.to_string()))?;
        p.rx.recv()
            .map_err(|e| RenderError::Device(e.to_string()))?
            .map_err(|e| RenderError::Device(e.to_string()))
    }

    fn free_slot(&mut self, device: &wgpu::Device) -> usize {
        loop {
            if let Some(slot) = (0..2).find(|s| self.pending.iter().all(|p| p.slot != *s)) {
                return slot;
            }
            if let Some(old) = self.pending.pop_front() {
                let _ = Self::wait(device, &old);
                self.buffers[old.slot].unmap();
            }
        }
    }

    // [RND-50]
    fn take(&mut self, device: &wgpu::Device, block: bool) -> Result<Option<Vec<u8>>, RenderError> {
        let Some(front) = self.pending.front() else {
            return Ok(None);
        };
        if block || self.pending.len() > 1 {
            Self::wait(device, front)?;
        } else {
            match front.rx.try_recv() {
                Ok(r) => r.map_err(|e| RenderError::Device(e.to_string()))?,
                Err(mpsc::TryRecvError::Empty) => return Ok(None),
                Err(e) => return Err(RenderError::Device(e.to_string())),
            }
        }
        let Some(done) = self.pending.pop_front() else {
            return Ok(None);
        };
        let buffer = &self.buffers[done.slot];
        let mut out = Vec::with_capacity(
            self.planes
                .iter()
                .map(|p| (p.row * p.height) as usize)
                .sum(),
        );
        {
            let mapped = buffer
                .slice(..)
                .get_mapped_range()
                .map_err(|e| RenderError::Device(e.to_string()))?;
            for p in &self.planes {
                p.unpack(&mapped, &mut out);
            }
        }
        buffer.unmap();
        Ok(Some(out))
    }
}

// [RND-39]
pub(crate) struct Readout {
    layout: wgpu::BindGroupLayout,
    luma: wgpu::RenderPipeline,
    chroma: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    nv12: Option<Output>,
    small: Option<Output>,
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("readout"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn draw(
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    pipe: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("readout"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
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
    pass.set_pipeline(pipe);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

impl Readout {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("readout"),
            source: wgpu::ShaderSource::Wgsl(include_str!("readout.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("readout"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("readout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("readout"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            luma: pipeline(
                device,
                &pipeline_layout,
                &shader,
                "fs_y",
                wgpu::TextureFormat::R8Unorm,
            ),
            chroma: pipeline(
                device,
                &pipeline_layout,
                &shader,
                "fs_uv",
                wgpu::TextureFormat::Rg8Unorm,
            ),
            down: pipeline(
                device,
                &pipeline_layout,
                &shader,
                "fs_down",
                crate::gpu::FORMAT,
            ),
            layout,
            sampler,
            nv12: None,
            small: None,
        }
    }

    fn output(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        source: &wgpu::TextureView,
        planes: Vec<Plane>,
        dest: (u32, u32),
    ) -> Output {
        let size = planes.iter().map(Plane::bytes).sum();
        let buffer = || {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("readout"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        };
        let buffers = [buffer(), buffer()];
        let mut bytes = [0u8; 16];
        bytes[..4].copy_from_slice(&(dest.0 as f32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(dest.1 as f32).to_le_bytes());
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readout"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform, 0, &bytes);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("readout"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
            ],
        });
        Output {
            planes,
            buffers,
            group,
            pending: VecDeque::new(),
            encoded: None,
        }
    }

    // [RND-40]
    pub(crate) fn encode(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        (width, height): (u32, u32),
        nv12: bool,
        small: Option<(u32, u32)>,
    ) {
        if nv12 {
            let fits = self
                .nv12
                .as_ref()
                .is_some_and(|o| o.planes[0].width == width && o.planes[0].height == height);
            if !fits {
                let y = Plane::new(device, wgpu::TextureFormat::R8Unorm, (width, height), 1, 0);
                let offset = y.bytes();
                let uv = Plane::new(
                    device,
                    wgpu::TextureFormat::Rg8Unorm,
                    (width / 2, height / 2),
                    2,
                    offset,
                );
                self.nv12 =
                    Some(self.output((device, queue), source, vec![y, uv], (width, height)));
            }
            if let Some(o) = &mut self.nv12 {
                let slot = o.free_slot(device);
                draw(encoder, &o.planes[0].view, &self.luma, &o.group);
                draw(encoder, &o.planes[1].view, &self.chroma, &o.group);
                for p in &o.planes {
                    p.copy(encoder, &o.buffers[slot]);
                }
                o.encoded = Some(slot);
            }
        }
        if let Some((w, h)) = small {
            let fits = self
                .small
                .as_ref()
                .is_some_and(|o| o.planes[0].width == w && o.planes[0].height == h);
            if !fits {
                let plane = Plane::new(device, crate::gpu::FORMAT, (w, h), 4, 0);
                self.small = Some(self.output((device, queue), source, vec![plane], (w, h)));
            }
            if let Some(o) = &mut self.small {
                let slot = o.free_slot(device);
                draw(encoder, &o.planes[0].view, &self.down, &o.group);
                o.planes[0].copy(encoder, &o.buffers[slot]);
                o.encoded = Some(slot);
            }
        }
    }

    // [RND-41]
    pub(crate) fn read(
        &mut self,
        device: &wgpu::Device,
        index: &wgpu::SubmissionIndex,
        (nv12, small): (bool, bool),
        pipelined: bool,
    ) -> Result<(Option<Planar>, Option<Frame>), RenderError> {
        for o in [&mut self.nv12, &mut self.small].into_iter().flatten() {
            if let Some(slot) = o.encoded.take() {
                let (tx, rx) = mpsc::channel();
                o.buffers[slot]
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |r| {
                        let _ = tx.send(r);
                    });
                o.pending.push_back(Pending {
                    slot,
                    index: index.clone(),
                    rx,
                });
            }
        }
        if pipelined {
            device
                .poll(wgpu::PollType::Poll)
                .map_err(|e| RenderError::Device(e.to_string()))?;
        } else {
            for o in [&mut self.nv12, &mut self.small].into_iter().flatten() {
                while o.pending.len() > 1 {
                    if let Some(old) = o.pending.pop_front() {
                        let _ = Output::wait(device, &old);
                        o.buffers[old.slot].unmap();
                    }
                }
            }
        }
        let block = !pipelined;
        let planar = match (nv12, &mut self.nv12) {
            (true, Some(o)) => o.take(device, block)?.map(|data| Planar {
                width: o.planes[0].width,
                height: o.planes[0].height,
                data,
            }),
            _ => None,
        };
        let frame = match (small, &mut self.small) {
            (true, Some(o)) => o.take(device, block)?.map(|rgba| Frame {
                width: o.planes[0].width,
                height: o.planes[0].height,
                rgba,
            }),
            _ => None,
        };
        Ok((planar, frame))
    }
}
