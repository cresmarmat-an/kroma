//! Runs the programs that apps bring themselves. Nothing here exists until the first one is drawn.

mod blocks;
mod grids;
mod source;

use std::collections::HashMap;

use kroma_core::image::Image;
use kroma_core::paint::{Drawing, Primitive};
use kroma_core::shader::Texture;
use kroma_core::style::Blend;

use crate::gpu::{Gpu, wait};
use crate::pipeline::{Pipeline, Stage, binding, create, texture};
use crate::users::WindowNumber;
use blocks::FRAME_BYTES;
pub(crate) use blocks::{Block, Blocks};
use grids::Grids;
pub(crate) use source::program_of;

/// How many pictures and grids one program can use. The shader has the same number.
const MOST_TEXTURES: usize = 8;

/// Which picture or grid a program uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextureId {
    Image(u64),
    Grid(u64),
}

impl TextureId {
    pub fn of(texture: &Texture) -> Self {
        match texture {
            Texture::Image(image, _) => Self::Image(image.id()),
            Texture::Grid(grid) => Self::Grid(grid.id()),
        }
    }
}

/// The programs that were used so far, and what they read.
#[derive(Default)]
pub(crate) struct Shades {
    parts: Option<Parts>,
    /// Each program, or what is wrong with it.
    programs: HashMap<(u64, Blend), Result<wgpu::RenderPipeline, String>>,
    grids: Grids,
    complaints: Vec<String>,
}

/// What all programs share.
struct Parts {
    bindings: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    blocks: wgpu::Buffer,
    /// Bound where a program has no picture.
    nothing: wgpu::TextureView,
}

const FIRST_BYTES: u64 = 4096;

impl Shades {
    /// Gets everything ready that a frame uses, and hands the pictures to `load`.
    pub fn prepare(
        &mut self,
        window: WindowNumber,
        gpu: &Gpu,
        pipeline: &Pipeline,
        primitives: &[Primitive],
        mut load: impl FnMut(&Image),
    ) {
        self.grids.begin_frame(window);
        self.complaints.clear();
        for primitive in primitives {
            let Drawing::Shade { shader, inputs, .. } = &primitive.drawing else {
                continue;
            };
            let blend = primitive.blend;
            let parts = self.parts.get_or_insert_with(|| Parts::new(gpu, pipeline));
            for (name, texture) in inputs.textures() {
                match texture {
                    Texture::Image(image, _) => load(image),
                    Texture::Grid(grid) => {
                        if let Err(complaint) = self.grids.load(window, gpu, grid) {
                            self.complaints.push(format!("\"{name}\" {complaint}"));
                        }
                    }
                }
            }
            let made = self
                .programs
                .entry((program_of(shader, inputs), blend))
                .or_insert_with(|| {
                    source::write(shader, inputs)
                        .and_then(|code| compile(gpu, pipeline, parts, shader.code(), &code, blend))
                });
            if let Err(complaint) = made {
                self.complaints
                    .push(format!("a shader can't be used: {complaint}"));
            }
        }
    }

    /// Lets go of what only this window used.
    pub fn forget(&mut self, window: WindowNumber) {
        self.grids.forget(window);
    }

    /// Whether a program of this frame has a mistake in it.
    pub fn is_broken(&self, program: u64, blend: Blend) -> bool {
        !matches!(self.programs.get(&(program, blend)), Some(Ok(_)))
    }

    pub fn program(&self, program: u64, blend: Blend) -> Option<&wgpu::RenderPipeline> {
        self.programs.get(&(program, blend))?.as_ref().ok()
    }

    /// What is wrong with the programs of this frame.
    pub fn complaints(&self) -> &[String] {
        &self.complaints
    }

    /// Hands the numbers of a frame to the GPU.
    pub fn send(&mut self, gpu: &Gpu, blocks: &Blocks) {
        let Some(parts) = self.parts.as_mut().filter(|_| !blocks.bytes.is_empty()) else {
            return;
        };
        let needed = blocks.bytes.len() as u64;
        if needed > parts.blocks.size() {
            parts.blocks = block_buffer(&gpu.device, needed.next_power_of_two());
        }
        gpu.queue.write_buffer(&parts.blocks, 0, &blocks.bytes);
    }

    /**
        Everything one program reads, besides what Kroma's own reads. `backdrop` is what was drawn
        behind it, if anything looks at that.
    */
    pub fn bind<'a>(
        &'a self,
        gpu: &Gpu,
        block: &Block,
        picture: impl Fn(u64) -> Option<&'a wgpu::TextureView>,
        backdrop: Option<&'a wgpu::TextureView>,
    ) -> Option<wgpu::BindGroup> {
        let parts = self.parts.as_ref()?;
        let part = |(offset, size): (u64, u64)| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &parts.blocks,
                offset,
                size: wgpu::BufferSize::new(size),
            })
        };
        let views = (0..MOST_TEXTURES).map(|index| {
            let view = match block.textures.get(index) {
                Some(TextureId::Image(id)) => picture(*id),
                Some(TextureId::Grid(id)) => self.grids.view(*id),
                None => None,
            };
            wgpu::BindingResource::TextureView(view.unwrap_or(&parts.nothing))
        });
        let resources = [part(block.frame), part(block.values)]
            .into_iter()
            .chain(views)
            .chain([wgpu::BindingResource::TextureView(
                backdrop.unwrap_or(&parts.nothing),
            )]);
        let entries: Vec<wgpu::BindGroupEntry> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kroma shader"),
            layout: &parts.bindings,
            entries: &entries,
        });
        Some(group)
    }
}

impl Parts {
    fn new(gpu: &Gpu, pipeline: &Pipeline) -> Self {
        let device = &gpu.device;
        let numbers = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let types = [numbers; 2]
            .into_iter()
            .chain([texture(true); MOST_TEXTURES + 1]);
        let entries: Vec<wgpu::BindGroupLayoutEntry> = (0..)
            .zip(types)
            .map(|(index, ty)| wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::FRAGMENT,
                ..binding(index, ty)
            })
            .collect();
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kroma shader"),
            entries: &entries,
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kroma shader"),
            bind_group_layouts: &[Some(&pipeline.bindings), Some(&bindings)],
            immediate_size: 0,
        });
        Self {
            bindings,
            layout,
            blocks: block_buffer(device, FIRST_BYTES.max(FRAME_BYTES)),
            nothing: grids::empty(gpu),
        }
    }
}

fn block_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kroma shader inputs"),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Makes a program, or says what is wrong with it.
fn compile(
    gpu: &Gpu,
    pipeline: &Pipeline,
    parts: &Parts,
    own: &str,
    whole: &str,
    blend: Blend,
) -> Result<wgpu::RenderPipeline, String> {
    let device = &gpu.device;
    let mistakes = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shader"),
        source: wgpu::ShaderSource::Wgsl(whole.into()),
    });
    if let Some(error) = wait(mistakes.pop()) {
        let info = wait(module.get_compilation_info());
        return Err(source::explain(own, &info.messages, &error.to_string()));
    }
    // A driver has a compiler of its own, which can refuse what the language allows.
    let mistakes = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let refusals = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let stage = Stage {
        module: &module,
        place: "kroma_place",
        paint: "kroma_paint",
    };
    let program = create(device, &stage, &parts.layout, pipeline.format, blend);
    let refused = wait(refusals.pop());
    match wait(mistakes.pop()).or(refused) {
        Some(error) => Err(error.to_string()),
        None => Ok(program),
    }
}
