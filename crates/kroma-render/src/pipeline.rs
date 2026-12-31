//! The GPU program that draws everything, in versions that can do more or less.

use std::collections::HashMap;

use kroma_core::style::Blend;

use crate::batch::INSTANCE_BYTES;

/// The program, and the shape of what it reads.
pub(crate) struct Pipeline {
    layout: wgpu::PipelineLayout,
    pub format: wgpu::TextureFormat,
    plain: wgpu::RenderPipeline,
    /// The other versions, which are only made once something asks for them.
    others: HashMap<Version, wgpu::RenderPipeline>,
    pub bindings: wgpu::BindGroupLayout,
    pub sampler: wgpu::Sampler,
}

/// How much a version of the program can do. What can do less is faster, and is ready sooner.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub(crate) enum Detail {
    /// One color for every pixel, and no edges.
    Flat,
    /// Upright boxes, shadows, letters and pictures.
    #[default]
    Plain,
    /// Everything.
    Rich,
}

/// What a version can draw, and how it mixes that with what is there.
pub(crate) type Version = (Detail, Blend);

const FLAT: &str = concat!(
    include_str!("shader/shared.wgsl"),
    include_str!("shader/flat.wgsl")
);
const PLAIN: &str = concat!(
    include_str!("shader/shared.wgsl"),
    include_str!("shader/looks.wgsl"),
    include_str!("shader/plain.wgsl")
);
const RICH: &str = concat!(
    include_str!("shader/shared.wgsl"),
    include_str!("shader/looks.wgsl"),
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
        let plain = own(device, PLAIN, &layout, format, Blend::Normal);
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
            others: HashMap::new(),
            bindings,
            sampler,
        }
    }

    /// Gets a version ready.
    pub fn prepare(&mut self, device: &wgpu::Device, version: Version) {
        let (detail, blend) = version;
        if version == Version::default() || self.others.contains_key(&version) {
            return;
        }
        let source = match detail {
            Detail::Flat => FLAT,
            Detail::Plain => PLAIN,
            Detail::Rich => RICH,
        };
        let made = own(device, source, &self.layout, self.format, blend);
        self.others.insert(version, made);
    }

    /// The version for a batch. All but the first have to be prepared.
    pub fn version(&self, version: Version) -> &wgpu::RenderPipeline {
        self.others.get(&version).unwrap_or(&self.plain)
    }
}

/// One of Kroma's own versions.
fn own(
    device: &wgpu::Device,
    source: &'static str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    blend: Blend,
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
    create(device, &stage, layout, format, blend)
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
    blend: Blend,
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
                blend: Some(mixing(blend)),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// How the GPU mixes a color with the one that is there. Both are multiplied by their opacity.
fn mixing(blend: Blend) -> wgpu::BlendState {
    use wgpu::BlendFactor::{Dst, One, OneMinusSrc, OneMinusSrcAlpha};
    let add = |src_factor, dst_factor| wgpu::BlendComponent {
        src_factor,
        dst_factor,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState {
        color: match blend {
            Blend::Multiply => add(Dst, OneMinusSrcAlpha),
            Blend::Screen => add(One, OneMinusSrc),
            Blend::Add => add(One, One),
            _ => add(One, OneMinusSrcAlpha),
        },
        alpha: add(One, OneMinusSrcAlpha),
    }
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
