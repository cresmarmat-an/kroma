//! The GPU program that draws everything, in a small and a full version.

use crate::batch::INSTANCE_BYTES;

/// The program, and the shape of what it reads.
pub(crate) struct Pipeline {
    layout: wgpu::PipelineLayout,
    pub format: wgpu::TextureFormat,
    plain: wgpu::RenderPipeline,
    /// The version that can draw everything. It is only made once something asks for it.
    rich: Option<wgpu::RenderPipeline>,
    pub bindings: wgpu::BindGroupLayout,
    pub sampler: wgpu::Sampler,
}

const PLAIN: &str = concat!(
    include_str!("shader/shared.wgsl"),
    include_str!("shader/plain.wgsl")
);
const RICH: &str = concat!(
    include_str!("shader/shared.wgsl"),
    include_str!("shader/rich.wgsl")
);

/// Bytes of the window size, padded to what every GPU accepts.
pub(crate) const UNIFORM_BYTES: u64 = 16;

const ATTRIBUTES: [wgpu::VertexAttribute; 11] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
    8 => Float32x4, 9 => Float32x4, 10 => Float32x4
];

impl Pipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kroma"),
            entries: &[
                binding(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                binding(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                binding(2, texture(true)),
                binding(3, texture(true)),
                binding(4, texture(true)),
                binding(5, texture(false)),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kroma"),
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let plain = own(device, PLAIN, &layout, format);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kroma"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            layout,
            format,
            plain,
            rich: None,
            bindings,
            sampler,
        }
    }

    /// Gets the version that draws everything ready.
    pub fn prepare_rich(&mut self, device: &wgpu::Device) {
        if self.rich.is_none() {
            let rich = own(device, RICH, &self.layout, self.format);
            self.rich = Some(rich);
        }
    }

    /// The version for a batch. A rich one has to be prepared first.
    pub fn version(&self, rich: bool) -> &wgpu::RenderPipeline {
        self.rich.as_ref().filter(|_| rich).unwrap_or(&self.plain)
    }
}

/// One of Kroma's own versions.
fn own(
    device: &wgpu::Device,
    source: &'static str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("kroma"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let stage = Stage {
        module: &module,
        place: "place",
        paint: "paint",
    };
    create(device, &stage, layout, format)
}

/// Code for the GPU, and which of its functions do the work.
pub(crate) struct Stage<'a> {
    pub module: &'a wgpu::ShaderModule,
    /// Finds the corners of an instance.
    pub place: &'static str,
    /// Finds the color of a pixel.
    pub paint: &'static str,
}

/// Makes a program that draws instances.
pub(crate) fn create(
    device: &wgpu::Device,
    stage: &Stage,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("kroma"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: stage.module,
            entry_point: Some(stage.place),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: INSTANCE_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: stage.module,
            entry_point: Some(stage.paint),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A picture is read with smoothing between its pixels. A list of numbers is not.
pub(crate) const fn texture(filterable: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

pub(crate) fn binding(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    }
}
