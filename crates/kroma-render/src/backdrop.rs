//! Keeps what was drawn so far, for glass and for programs that look at what is behind them.

use kroma_core::geometry::Area;

use crate::pipeline::{binding, texture};

const CODE: &str = include_str!("shader/backdrop.wgsl");

/// The last level is so soft that nobody can tell it from a softer one.
const MOST_LEVELS: u32 = 9;
/// Pixels of a level around what is looked at that its neighbors are mixed from.
const LEVEL_MARGIN: f32 = 3.0;

/// The GPU programs for this. They stay once something has needed them.
struct Programs {
    bindings: wgpu::BindGroupLayout,
    halve: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
}

/// A texture that can be drawn into and then looked at, and copies of it that get softer.
struct Textures {
    scene: wgpu::Texture,
    scene_view: wgpu::TextureView,
    /// What reads the scene.
    scene_group: wgpu::BindGroup,
    copy: wgpu::Texture,
    copy_view: wgpu::TextureView,
    /// Each level of the copy, and what reads it.
    levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
}

/// Exists while a window shows something that looks behind itself.
#[derive(Default)]
pub(crate) struct Backdrop {
    programs: Option<Programs>,
    textures: Option<Textures>,
}

impl Backdrop {
    /// Gets everything ready for a frame of this size, and gives the texture to draw it into.
    pub fn begin(
        &mut self,
        device: &wgpu::Device,
        sampler: &wgpu::Sampler,
        format: wgpu::TextureFormat,
        size: wgpu::Extent3d,
    ) -> wgpu::TextureView {
        let programs = self
            .programs
            .get_or_insert_with(|| Programs::new(device, format));
        self.textures
            .take_if(|textures| textures.scene.size() != size);
        let textures = self
            .textures
            .get_or_insert_with(|| Textures::new(device, programs, sampler, format, size));
        textures.scene_view.clone()
    }

    /// Gives the memory back, once a frame looks at nothing.
    pub fn rest(&mut self) {
        self.textures = None;
    }

    /// What was drawn before the last capture, at every softness.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        Some(&self.textures.as_ref()?.copy_view)
    }

    /// Keeps a part of what was drawn so far.
    pub fn capture(&self, encoder: &mut wgpu::CommandEncoder, part: Area) {
        let (Some(programs), Some(textures)) = (&self.programs, &self.textures) else {
            return;
        };
        let size = textures.scene.size();
        let [x, y, width, height] = pixels(part, size, size);
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d { x, y, z: 0 },
                ..textures.scene.as_image_copy()
            },
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d { x, y, z: 0 },
                ..textures.copy.as_image_copy()
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        for (level, pair) in (1..).zip(textures.levels.windows(2)) {
            let [(_, larger), (smaller, _)] = pair else {
                continue;
            };
            let small_size = size.mip_level_size(level, wgpu::TextureDimension::D2);
            let [x, y, width, height] = pixels(part, size, small_size);
            let mut pass = begin(encoder, smaller);
            pass.set_scissor_rect(x, y, width, height);
            pass.set_pipeline(&programs.halve);
            pass.set_bind_group(0, larger, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Copies the finished frame to where it belongs.
    pub fn show(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let (Some(programs), Some(textures)) = (&self.programs, &self.textures) else {
            return;
        };
        let mut pass = begin(encoder, target);
        pass.set_pipeline(&programs.show);
        pass.set_bind_group(0, &textures.scene_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The whole pixels of a level that a part of the window covers: left, top, width and height.
fn pixels(part: Area, window: wgpu::Extent3d, level: wgpu::Extent3d) -> [u32; 4] {
    let span = |from: f32, to: f32, whole: u32, small: u32| {
        let factor = small as f32 / whole as f32;
        // Numbers below zero become zero.
        let start = ((from * factor - LEVEL_MARGIN).floor() as u32).min(small - 1);
        let end = ((to * factor + LEVEL_MARGIN).ceil() as u32).clamp(start + 1, small);
        (start, end - start)
    };
    let (x, width) = span(part.x, part.right(), window.width, level.width);
    let (y, height) = span(part.y, part.bottom(), window.height, level.height);
    [x, y, width, height]
}

fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("kroma backdrop"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..wgpu::RenderPassDescriptor::default()
    })
}

impl Programs {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kroma backdrop"),
            entries: &[
                binding(0, texture(true)),
                binding(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kroma backdrop"),
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kroma backdrop"),
            source: wgpu::ShaderSource::Wgsl(CODE.into()),
        });
        let program = |paint| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("kroma backdrop"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("cover"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(paint),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (halve, show) = (program("halve"), program("show"));
        Self {
            bindings,
            halve,
            show,
        }
    }

    /// What reads one level of a texture.
    fn group(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kroma backdrop"),
            layout: &self.bindings,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }
}

impl Textures {
    fn new(
        device: &wgpu::Device,
        programs: &Programs,
        sampler: &wgpu::Sampler,
        format: wgpu::TextureFormat,
        size: wgpu::Extent3d,
    ) -> Self {
        let texture = |mip_level_count, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kroma backdrop"),
                size,
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let whole = wgpu::TextureViewDescriptor::default();
        let scene = texture(1, wgpu::TextureUsages::COPY_SRC);
        let scene_view = scene.create_view(&whole);
        let count = size.max_mips(wgpu::TextureDimension::D2).min(MOST_LEVELS);
        let copy = texture(count, wgpu::TextureUsages::COPY_DST);
        let levels = (0..count).map(|level| {
            let view = copy.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..wgpu::TextureViewDescriptor::default()
            });
            let group = programs.group(device, &view, sampler);
            (view, group)
        });
        Self {
            levels: levels.collect(),
            copy_view: copy.create_view(&whole),
            scene_group: programs.group(device, &scene_view, sampler),
            scene,
            scene_view,
            copy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn size(width: u32, height: u32) -> wgpu::Extent3d {
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        }
    }

    #[test]
    fn a_part_of_the_window_never_leaves_a_level() {
        let window = size(1001, 333);
        let whole = Area::new(0.0, 0.0, 1001.0, 333.0);
        assert_eq!(pixels(whole, window, window), [0, 0, 1001, 333]);
        for level in 0..9 {
            let small = window.mip_level_size(level, wgpu::TextureDimension::D2);
            for (x, y, width, height) in [
                (0.0, 0.0, 1.0, 1.0),
                (990.0, 320.0, 11.0, 13.0),
                (400.5, 100.5, 40.0, 20.0),
            ] {
                let [x, y, width, height] = pixels(Area::new(x, y, width, height), window, small);
                assert!(width > 0 && x + width <= small.width);
                assert!(height > 0 && y + height <= small.height);
            }
        }
    }
}
