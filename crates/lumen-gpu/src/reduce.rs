//! GPU box-reduction of a viewport `Rgba16Float` texture before readback.
//!
//! Cuts PCIe readback by `factor^2` (e.g. 488 MB -> 30-45 MB at 61 MP) and
//! avoids stalling the shared Slint/worker GPU queue with 64 MB banded
//! full-resolution reads when saving an edited frame's preview pictures.

use bytemuck::{Pod, Zeroable};
use lumen_core::image::WorkingImage;

use crate::{Context, Error, Result, build_once};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
    factor: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}

pub(crate) struct Pipelines {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl Pipelines {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("reduce"),
            source: wgpu::ShaderSource::Wgsl(include_str!("reduce.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("reduce"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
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
            label: Some("reduce"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("reduce"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { layout, pipeline }
    }
}

impl Context {
    /// Box-average a viewport `Rgba16Float` texture by `factor` each way on
    /// the GPU and read back only the reduced RGB `f32` `WorkingImage`.
    pub fn reduce_viewport_texture(
        &self,
        texture: &wgpu::Texture,
        factor: u32,
    ) -> Result<WorkingImage> {
        let factor = factor.max(1);
        let src_w = texture.width();
        let src_h = texture.height();
        let out_w = src_w / factor;
        let out_h = src_h / factor;
        if out_w == 0 || out_h == 0 {
            return Err(Error::Unsupported(format!(
                "a {src_w}x{src_h} picture reduced by {factor}"
            )));
        }
        let p = build_once(&self.reduce, &self.device, "reduce", || {
            Pipelines::new(&self.device)
        })?;
        self.scoped("reduce viewport", || {
            let out_bytes = (out_w as u64) * (out_h as u64) * 3 * 4;
            let out_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("reduce out"),
                size: out_bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("reduce staging"),
                size: out_bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let params = Params {
                src_w,
                src_h,
                out_w,
                out_h,
                factor,
                pad0: 0,
                pad1: 0,
                pad2: 0,
            };
            let params_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("reduce params"),
                size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue
                .write_buffer(&params_buf, 0, bytemuck::bytes_of(&params));
            let view = texture.create_view(&Default::default());
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("reduce"),
                layout: &p.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: out_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: params_buf.as_entire_binding(),
                    },
                ],
            });
            let mut encoder = self.encoder("reduce viewport");
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&p.pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(out_w.div_ceil(16), out_h.div_ceil(16), 1);
            }
            encoder.copy_buffer_to_buffer(&out_buf, 0, &staging, 0, out_bytes);
            let index = self.queue.submit(Some(encoder.finish()));
            let slice = staging.slice(..out_bytes);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            self.wait_for(index)?;
            rx.recv()
                .map_err(|_| Error::ReadBack("the map callback never came".into()))?
                .map_err(|e| Error::ReadBack(e.to_string()))?;
            let mapped = slice
                .get_mapped_range()
                .map_err(|e| Error::ReadBack(e.to_string()))?;
            let floats: &[f32] = bytemuck::cast_slice(&mapped);
            let data = floats.to_vec();
            drop(mapped);
            staging.unmap();
            Ok(WorkingImage {
                width: out_w as usize,
                height: out_h as usize,
                data,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_parses_and_validates() {
        let module = naga::front::wgsl::parse_str(include_str!("reduce.wgsl")).unwrap();
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module).unwrap();
    }
}
