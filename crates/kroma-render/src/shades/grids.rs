//! Copies of the app's tables of numbers on the GPU.

use std::collections::HashMap;

use kroma_core::shader::Grid;

use crate::gpu::Gpu;
use crate::users::{Users, WindowNumber};

struct Kept {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    users: Users,
}

/**
    Grids on screen. One that moves is a new one in every frame, so the place of one that is no
    longer drawn is used again.
*/
#[derive(Default)]
pub(super) struct Grids {
    grids: HashMap<u64, Kept>,
}

/// Numbers that every GPU can blend smoothly.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const BYTES_PER_CELL: u32 = 8;

impl Grids {
    /// Starts over for one window. What it doesn't draw again can be used for something else.
    pub fn begin_frame(&mut self, window: WindowNumber) {
        for kept in self.grids.values_mut() {
            kept.users.remove(window);
        }
    }

    /// Lets go of what only this window used.
    pub fn forget(&mut self, window: WindowNumber) {
        self.grids.retain(|_, kept| kept.users.remove(window));
    }

    pub fn load(&mut self, window: WindowNumber, gpu: &Gpu, grid: &Grid) -> Result<(), String> {
        if let Some(kept) = self.grids.get_mut(&grid.id()) {
            kept.users.add(window);
            return Ok(());
        }
        let (width, height) = (grid.width(), grid.height());
        if width == 0 || height == 0 {
            return Ok(());
        }
        let limit = gpu.device.limits().max_texture_dimension_2d;
        if width.max(height) > limit {
            return Err(format!(
                "is a grid of {width} by {height}, and this GPU allows {limit} each way"
            ));
        }
        let mut free = self.grids.iter().filter(|(_, kept)| {
            kept.users.is_empty()
                && kept.texture.width() == width
                && kept.texture.height() == height
        });
        let free = free.next().map(|(id, _)| *id);
        let kept = free
            .and_then(|id| self.grids.remove(&id))
            .unwrap_or_else(|| Kept::new(gpu, width, height));
        self.grids.retain(|_, kept| !kept.users.is_empty());

        let numbers = grid.cells().as_flattened().iter();
        let bytes: Vec<u8> = numbers
            .flat_map(|number| half(*number).to_ne_bytes())
            .collect();
        gpu.queue.write_texture(
            kept.texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * BYTES_PER_CELL),
                rows_per_image: None,
            },
            kept.texture.size(),
        );
        let mut kept = kept;
        kept.users.add(window);
        self.grids.insert(grid.id(), kept);
        Ok(())
    }

    pub fn view(&self, id: u64) -> Option<&wgpu::TextureView> {
        self.grids.get(&id).map(|kept| &kept.view)
    }
}

impl Kept {
    fn new(gpu: &Gpu, width: u32, height: u32) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kroma grid"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            texture,
            users: Users::default(),
        }
    }
}

/// A single cell of zeros. The GPU clears a texture that nothing was written to.
pub(super) fn empty(gpu: &Gpu) -> wgpu::TextureView {
    Kept::new(gpu, 1, 1).view
}

/// The same number in half as many bits, as close as they allow. Too large ones become the largest.
fn half(number: f32) -> u16 {
    const LARGEST: f32 = 65504.0;
    // The smallest number that keeps all its digits is two to the power of -14.
    const SMALLEST_WHOLE: f32 = 1.0 / 16384.0;
    // Numbers below that are counted in steps of two to the power of -24.
    const STEPS: f32 = 16_777_216.0;
    if number.is_nan() {
        return 0;
    }
    let sign = u16::from(number.is_sign_negative()) << 15;
    let size = number.abs().min(LARGEST);
    if size < SMALLEST_WHOLE {
        return sign | (size * STEPS).round() as u16;
    }
    // Both kinds have the same layout. Only the zero of the exponent and the digits differ.
    let bits = size.to_bits() - ((127 - 15) << 23);
    sign | ((bits + (1 << 12)) >> 13) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_three_digits_in_half_the_bits() {
        let known = [
            (0.0, 0x0000),
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (0.5, 0x3800),
            (65504.0, 0x7bff),
            (1e9, 0x7bff),
            (f32::NAN, 0x0000),
            (1.0 / 16384.0, 0x0400),
            (1.0 / 16_777_216.0, 0x0001),
            (1.000_976_6, 0x3c01),
        ];
        for (number, expected) in known {
            assert_eq!(half(number), expected, "{number}");
        }
    }
}
