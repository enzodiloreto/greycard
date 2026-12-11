//! Optical highlight halation on the GPU: lazy-allocated two-pass separable
//! Gaussian highlight scatter over `target`, mirroring `lumen-render/src/halation.rs`.

use super::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct HalationParams {
    size: [u32; 2],
    half_size: [u32; 2],
    radius: u32,
    _pad: u32,
    amount: f32,
    threshold: f32,
    inv2s2: f32,
    norm: f32,
    _pad2: [f32; 2],
}

pub(super) struct HalationPass {
    horiz_layout: gpu::BindGroupLayout,
    blend_layout: gpu::BindGroupLayout,
    horiz_pipe: gpu::ComputePipeline,
    blend_pipe: gpu::RenderPipeline,
    uniform: gpu::Buffer,
    scratch: Option<Scratch>,
}

struct Scratch {
    size: (u32, u32),
    half_size: (u32, u32),
    copy: gpu::Texture,
    horiz_bg: gpu::BindGroup,
    blend_bg: gpu::BindGroup,
}

impl HalationPass {
    pub(super) fn new(device: &gpu::Device) -> Self {
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("halation"),
            source: gpu::ShaderSource::Wgsl(include_str!("../halation.wgsl").into()),
        });
        let horiz_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("halation horiz"),
            entries: &[
                gpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: gpu::ShaderStages::COMPUTE,
                    ty: gpu::BindingType::Buffer {
                        ty: gpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: gpu::ShaderStages::COMPUTE,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Float { filterable: false },
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: gpu::ShaderStages::COMPUTE,
                    ty: gpu::BindingType::StorageTexture {
                        access: gpu::StorageTextureAccess::WriteOnly,
                        format: gpu::TextureFormat::R32Float,
                        view_dimension: gpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });
        let blend_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("halation blend"),
            entries: &[
                gpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Buffer {
                        ty: gpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Float { filterable: false },
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Float { filterable: false },
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let horiz_pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("halation horiz"),
            bind_group_layouts: &[Some(&horiz_layout)],
            immediate_size: 0,
        });
        let horiz_pipe = device.create_compute_pipeline(&gpu::ComputePipelineDescriptor {
            label: Some("halation horiz"),
            layout: Some(&horiz_pl),
            module: &shader,
            entry_point: Some("horiz"),
            compilation_options: Default::default(),
            cache: None,
        });
        let blend_pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("halation blend"),
            bind_group_layouts: &[Some(&blend_layout)],
            immediate_size: 0,
        });
        let blend_pipe = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("halation blend"),
            layout: Some(&blend_pl),
            vertex: gpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(gpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_blend"),
                targets: &[Some(gpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    blend: None,
                    write_mask: gpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("halation params"),
            size: std::mem::size_of::<HalationParams>() as u64,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            horiz_layout,
            blend_layout,
            horiz_pipe,
            blend_pipe,
            uniform,
            scratch: None,
        }
    }

    pub(super) fn encode(
        &mut self,
        device: &gpu::Device,
        queue: &gpu::Queue,
        encoder: &mut gpu::CommandEncoder,
        target: &gpu::Texture,
        halation: lumen_edit::Halation,
    ) {
        if halation.is_off() {
            return;
        }
        let (w, h) = (target.width(), target.height());
        if w == 0 || h == 0 {
            return;
        }
        if self.scratch.as_ref().is_none_or(|s| s.size != (w, h)) {
            let hw = (w / 2).max(1);
            let hh = (h / 2).max(1);
            let copy = device.create_texture(&gpu::TextureDescriptor {
                label: Some("halation copy"),
                size: gpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: target.format(),
                usage: gpu::TextureUsages::COPY_DST | gpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let horiz = device.create_texture(&gpu::TextureDescriptor {
                label: Some("halation horiz"),
                size: gpu::Extent3d {
                    width: hw,
                    height: hh,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: gpu::TextureFormat::R32Float,
                usage: gpu::TextureUsages::STORAGE_BINDING | gpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let copy_view = copy.create_view(&Default::default());
            let horiz_view = horiz.create_view(&Default::default());
            let horiz_bg = device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("halation horiz"),
                layout: &self.horiz_layout,
                entries: &[
                    gpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    gpu::BindGroupEntry {
                        binding: 1,
                        resource: gpu::BindingResource::TextureView(&copy_view),
                    },
                    gpu::BindGroupEntry {
                        binding: 2,
                        resource: gpu::BindingResource::TextureView(&horiz_view),
                    },
                ],
            });
            let blend_bg = device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("halation blend"),
                layout: &self.blend_layout,
                entries: &[
                    gpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    gpu::BindGroupEntry {
                        binding: 1,
                        resource: gpu::BindingResource::TextureView(&copy_view),
                    },
                    gpu::BindGroupEntry {
                        binding: 2,
                        resource: gpu::BindingResource::TextureView(&horiz_view),
                    },
                ],
            });
            self.scratch = Some(Scratch {
                size: (w, h),
                half_size: (hw, hh),
                copy,
                horiz_bg,
                blend_bg,
            });
        }
        let scratch = self.scratch.as_ref().unwrap();
        let (hw, hh) = scratch.half_size;
        encoder.copy_texture_to_texture(
            target.as_image_copy(),
            scratch.copy.as_image_copy(),
            gpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );

        let sigma = (halation.sigma_px(w.min(h) as f32) * 0.5).max(0.5);
        let radius = (sigma * 2.5).ceil().clamp(1.0, 32.0) as u32;
        let inv2s2 = -0.5 / (sigma * sigma);
        let mut sum = 1.0f32;
        for d in 1..=radius {
            sum += 2.0 * (inv2s2 * (d * d) as f32).exp();
        }
        let params = HalationParams {
            size: [w, h],
            half_size: [hw, hh],
            radius,
            _pad: 0,
            amount: halation.effective_amount() * lumen_render::halation::GAIN,
            threshold: halation.threshold.clamp(0.0, 0.99),
            inv2s2,
            norm: 1.0 / sum,
            _pad2: [0.0; 2],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));

        let target_view = target.create_view(&Default::default());
        {
            let mut cp = encoder.begin_compute_pass(&gpu::ComputePassDescriptor {
                label: Some("halation horiz"),
                timestamp_writes: None,
            });
            cp.set_pipeline(&self.horiz_pipe);
            cp.set_bind_group(0, &scratch.horiz_bg, &[]);
            cp.dispatch_workgroups(hw.div_ceil(16), hh.div_ceil(16), 1);
        }
        {
            let mut rp = encoder.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("halation blend"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &target_view,
                    resolve_target: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Load,
                        store: gpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            rp.set_pipeline(&self.blend_pipe);
            rp.set_bind_group(0, &scratch.blend_bg, &[]);
            rp.draw(0..3, 0..1);
        }
    }
}
