//! Draws without a window, for tests and pictures.

use std::sync::{Mutex, PoisonError};

use kroma_core::text::TextEngine;

use crate::Scene;
use crate::gpu::{self, Gpu, RenderError};
use crate::renderer::{Canvas, Renderer};

/// Draws scenes into memory.
pub struct Offscreen {
    renderer: Renderer,
    canvas: Canvas,
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The one connection that every picture of the program goes through, unless it was lost.
static CONNECTION: Mutex<Option<Gpu>> = Mutex::new(None);

/**
    Tests run side by side, and each would open a connection of its own and close it again. That
    takes longer than most tests, and drivers are not at their best when several do it at once.
*/
fn connection() -> Result<Gpu, RenderError> {
    // A test that failed meanwhile leaves a whole connection or none, so it can still be used.
    let mut shared = CONNECTION.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(gpu) = shared.as_ref().filter(|gpu| !gpu.is_lost()) {
        return Ok(gpu.clone());
    }
    let gpu = Gpu::connect(&gpu::start(None, false), None)?;
    Ok(shared.insert(gpu).clone())
}

impl Offscreen {
    /// Connects to a GPU without opening a window.
    pub fn new() -> Result<Self, RenderError> {
        Ok(Self {
            renderer: Renderer::new(connection()?, FORMAT),
            canvas: Canvas::new(),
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
        self.renderer
            .draw(scene, engine, &texture, &mut self.canvas);
        let complaints = self.renderer.complaints();
        if !complaints.is_empty() {
            return Err(RenderError::BadShader(complaints.join("\n")));
        }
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
        let mut pixels: Vec<u8> = rows
            .flat_map(|padded| &padded[..row as usize])
            .copied()
            .collect();
        for pixel in pixels.as_chunks_mut().0 {
            *pixel = straight(*pixel);
        }
        Ok(pixels)
    }
}

/// The GPU works with colors that are already dimmed by their opacity. Picture files don't.
fn straight([red, green, blue, opacity]: [u8; 4]) -> [u8; 4] {
    let whole = u32::from(opacity);
    let part = |dimmed: u8| match whole {
        0 => 0,
        // Rounding on the GPU can leave a color a little brighter than its opacity allows.
        _ => ((u32::from(dimmed) * 255 + whole / 2) / whole).min(255) as u8,
    };
    [part(red), part(green), part(blue), opacity]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn see_through_colors_keep_their_brightness() {
        assert_eq!(straight([128, 64, 0, 128]), [255, 128, 0, 128]);
        assert_eq!(straight([10, 20, 30, 255]), [10, 20, 30, 255]);
        assert_eq!(straight([0, 0, 0, 0]), [0, 0, 0, 0]);
        assert_eq!(straight([201, 0, 0, 200]), [255, 0, 0, 200]);
    }
}
