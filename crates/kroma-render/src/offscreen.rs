//! Draws without a window, for tests and pictures.

use kroma_core::text::TextEngine;

use crate::Scene;
use crate::gpu::{Gpu, RenderError};
use crate::renderer::Renderer;

/// Draws scenes into memory.
pub struct Offscreen {
    renderer: Renderer,
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Offscreen {
    /// Connects to a GPU without opening a window.
    pub fn new() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let gpu = Gpu::connect(&instance, None)?;
        Ok(Self {
            renderer: Renderer::new(gpu, FORMAT),
        })
    }

    /// Draws a scene and returns rows of red, green, blue and opacity bytes.
    pub fn draw(
        &mut self,
        scene: Scene,
        engine: &mut dyn TextEngine,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        let size = wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        };
        let texture = self
            .renderer
            .gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("kroma offscreen"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
        self.renderer.draw(scene, engine, &texture);
        self.read(&texture, size)
    }

    fn read(&self, texture: &wgpu::Texture, size: wgpu::Extent3d) -> Result<Vec<u8>, RenderError> {
        let Gpu { device, queue, .. } = &self.renderer.gpu;
        let row = size.width * 4;
        let padded_row = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kroma readback"),
            size: u64::from(padded_row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: None,
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);

        let failed = |error: String| RenderError::NoReadback(error);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // The receiver only goes away if waiting failed, and then nobody needs the answer.
                let _ = sender.send(result);
            });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| failed(error.to_string()))?;
        receiver
            .recv()
            .map_err(|error| failed(error.to_string()))?
            .map_err(|error| failed(error.to_string()))?;
        let mapped = buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|error| failed(error.to_string()))?;
        let rows = mapped.chunks_exact(padded_row as usize);
        Ok(rows
            .flat_map(|padded| &padded[..row as usize])
            .copied()
            .collect())
    }
}
