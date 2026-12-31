//! Draws a scene into any texture.

use std::ops::Range;

use kroma_core::geometry::Area;
use kroma_core::paint::{Drawing, Primitive};
use kroma_core::text::TextEngine;

use crate::Scene;
use crate::atlas::{Atlas, Full};
use crate::backdrop::Backdrop;
use crate::batch::{Batch, Batches, INSTANCE_BYTES, Screen, Stuck, Tools};
use crate::gpu::Gpu;
use crate::pictures::Pictures;
use crate::pipeline::{Pipeline, UNIFORM_BYTES};
use crate::shades::Shades;
use crate::stops::Stops;
use crate::users::WindowNumber;

/// Everything on the GPU that lasts from frame to frame. Several windows can share it.
pub(crate) struct Renderer {
    pub gpu: Gpu,
    pipeline: Pipeline,
    window: wgpu::Buffer,
    instances: wgpu::Buffer,
    atlas: Atlas,
    stops: Stops,
    pictures: Pictures,
    shades: Shades,
    batches: Batches,
}

/// What one window or picture needs for itself.
pub(crate) struct Canvas {
    number: WindowNumber,
    backdrop: Backdrop,
}

impl Canvas {
    pub fn new() -> Self {
        Self {
            number: WindowNumber::next(),
            backdrop: Backdrop::default(),
        }
    }
}

/// Room for this many things before the buffer has to grow.
const FIRST_INSTANCES: u64 = 256;

impl Renderer {
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let window = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kroma window"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline: Pipeline::new(device, format),
            window,
            instances: instance_buffer(device, FIRST_INSTANCES * INSTANCE_BYTES),
            atlas: Atlas::new(device),
            stops: Stops::new(device),
            pictures: Pictures::default(),
            shades: Shades::default(),
            batches: Batches::default(),
            gpu,
        }
    }

    /**
        Draws a scene over the whole texture and hands it to the GPU. Nearly always in one round.
        When a page of the atlas is as large as it may be and still too small, what fits is drawn
        first, and the rest over it in further rounds.
    */
    pub fn draw(
        &mut self,
        scene: Scene,
        engine: &mut dyn TextEngine,
        target: &wgpu::Texture,
        canvas: &mut Canvas,
    ) {
        let (width, height) = (target.width(), target.height());
        self.load_pictures(scene.primitives, canvas.number);
        let screen = Screen {
            scale: scene.scale,
            window: Area::new(0.0, 0.0, width as f32, height as f32),
        };
        let window = target.create_view(&wgpu::TextureViewDescriptor::default());
        let looks_behind = scene
            .primitives
            .iter()
            .any(|primitive| matches!(primitive.drawing, Drawing::Capture { .. }));
        // A window can't be looked at while it is drawn, so such a frame is made beside it.
        let view = if looks_behind {
            let (device, pipeline) = (&self.gpu.device, &self.pipeline);
            canvas
                .backdrop
                .begin(device, &pipeline.sampler, pipeline.format, target.size())
        } else {
            canvas.backdrop.rest();
            window.clone()
        };
        let mut rest = scene.primitives;
        let mut load = wgpu::LoadOp::Clear(clear_color(scene));
        loop {
            let done = self.collect(rest, screen, engine);
            self.send(width, height);
            self.round(&view, load, &canvas.backdrop);
            rest = &rest[done..];
            load = wgpu::LoadOp::Load;
            if rest.is_empty() {
                break;
            }
        }
        if looks_behind {
            let mut encoder = self.encoder();
            canvas.backdrop.show(&mut encoder, &window);
            self.gpu.queue.submit([encoder.finish()]);
        }
    }

    /// Gives back what only this window needed.
    pub fn forget(&mut self, canvas: &Canvas) {
        self.pictures.forget(canvas.number);
        self.shades.forget(canvas.number);
    }

    fn encoder(&self) -> wgpu::CommandEncoder {
        self.gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("kroma"),
            })
    }

    /// What is wrong with the app's own programs in the last frame.
    pub fn complaints(&self) -> &[String] {
        self.shades.complaints()
    }

    /// Draws the lists as they are, and keeps the picture so far wherever they say so.
    fn round(
        &mut self,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        backdrop: &Backdrop,
    ) {
        for batch in &self.batches.batches {
            self.pipeline
                .prepare(&self.gpu.device, (batch.detail, batch.blend));
        }
        let mut encoder = self.encoder();
        let (mut start, mut load) = (0, load);
        let part = self.batches.looked_at.unwrap_or_default();
        for &end in &self.batches.captures {
            self.pass(&mut encoder, view, load, start..end, backdrop);
            backdrop.capture(&mut encoder, part);
            (start, load) = (end, wgpu::LoadOp::Load);
        }
        self.pass(
            &mut encoder,
            view,
            load,
            start..self.batches.batches.len(),
            backdrop,
        );
        self.gpu.queue.submit([encoder.finish()]);
    }

    /// Draws some of the batches.
    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        batches: Range<usize>,
        backdrop: &Backdrop,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kroma"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_vertex_buffer(0, self.instances.slice(..));
        for batch in &self.batches.batches[batches] {
            self.draw_batch(&mut pass, batch, backdrop);
        }
    }

    fn draw_batch(&self, pass: &mut wgpu::RenderPass, batch: &Batch, backdrop: &Backdrop) {
        pass.set_pipeline(self.pipeline.version((batch.detail, batch.blend)));
        pass.set_bind_group(0, &self.bind(batch.picture), &[]);
        if let Some(index) = batch.shade {
            let block = &self.batches.blocks.list[index];
            let picture = |id| self.pictures.view(id);
            let group = self.shades.bind(&self.gpu, block, picture, backdrop.view());
            let program = self.shades.program(block.program, batch.blend);
            let Some((program, group)) = program.zip(group) else {
                return;
            };
            pass.set_pipeline(program);
            pass.set_bind_group(1, &group, &[]);
        }
        pass.draw(0..4, batch.instances.clone());
    }

    fn load_pictures(&mut self, primitives: &[Primitive], window: WindowNumber) {
        let Gpu { device, queue, .. } = &self.gpu;
        self.pictures.begin_frame(window);
        for primitive in primitives {
            if let Drawing::Image { image, .. } | Drawing::Cutout { image, .. } = &primitive.drawing
            {
                self.pictures.load(window, device, queue, image);
            }
        }
        self.shades
            .prepare(window, &self.gpu, &self.pipeline, primitives, |image| {
                self.pictures.load(window, device, queue, image);
            });
    }

    /// Turns things into batches, making room in the atlas, and returns how many it took.
    fn collect(
        &mut self,
        primitives: &[Primitive],
        screen: Screen,
        engine: &mut dyn TextEngine,
    ) -> usize {
        let Gpu { device, queue, .. } = &self.gpu;
        let (mut emptied_letters, mut emptied_masks) = (false, false);
        loop {
            let mut tools = Tools {
                atlas: &mut self.atlas,
                queue,
                engine: &mut *engine,
                shades: &self.shades,
            };
            let Err(Stuck { done, full }) = self.batches.fill(primitives, screen, &mut tools)
            else {
                return primitives.len();
            };
            let can_grow = self.atlas.can_grow(device, full);
            let was_emptied = match full {
                Full::Letters => std::mem::replace(&mut emptied_letters, true),
                Full::Masks => std::mem::replace(&mut emptied_masks, true),
            };
            if was_emptied && !can_grow {
                // Something too large for an empty page is left out, or this would never end.
                return done.max(1);
            }
            /*
                A moving path leaves a mask behind in every frame, so those are forgotten before
                the page grows. A page that can't grow is still emptied once.
            */
            self.atlas
                .make_room(device, full, was_emptied || full == Full::Letters);
        }
    }

    fn send(&mut self, width: u32, height: u32) {
        let Gpu { device, queue, .. } = &self.gpu;
        let window = [width as f32, height as f32, 0.0, 0.0].map(f32::to_ne_bytes);
        queue.write_buffer(&self.window, 0, window.as_flattened());
        self.stops
            .send(device, queue, &self.batches.gradients.pixels);
        let needed = self.batches.bytes.len() as u64;
        if needed > self.instances.size() {
            self.instances = instance_buffer(device, needed.next_power_of_two());
        }
        if needed > 0 {
            queue.write_buffer(&self.instances, 0, &self.batches.bytes);
        }
        self.shades.send(&self.gpu, &self.batches.blocks);
    }

    fn bind(&self, picture: Option<u64>) -> wgpu::BindGroup {
        let [plain, colored, masks] = self.atlas.views();
        let colored = picture
            .and_then(|id| self.pictures.view(id))
            .unwrap_or(&colored);
        let stops = self.stops.view();
        let resources = [
            self.window.as_entire_binding(),
            wgpu::BindingResource::Sampler(&self.pipeline.sampler),
            wgpu::BindingResource::TextureView(&plain),
            wgpu::BindingResource::TextureView(colored),
            wgpu::BindingResource::TextureView(&masks),
            wgpu::BindingResource::TextureView(&stops),
        ];
        let mut binding = 0..;
        let entries = resources.map(|resource| wgpu::BindGroupEntry {
            binding: binding.next().unwrap_or_default(),
            resource,
        });
        self.gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("kroma"),
                layout: &self.pipeline.bindings,
                entries: &entries,
            })
    }
}

fn instance_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kroma instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn clear_color(scene: Scene) -> wgpu::Color {
    let color = scene.background;
    let weigh = |part: f32| f64::from(part * color.opacity);
    wgpu::Color {
        r: weigh(color.red),
        g: weigh(color.green),
        b: weigh(color.blue),
        a: f64::from(color.opacity),
    }
}
