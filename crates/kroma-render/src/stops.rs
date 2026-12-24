//! The texture that shaders read the colors of rich gradients from.

/// A texture of numbers, rewritten whenever a frame has rich gradients.
pub(crate) struct Stops {
    texture: wgpu::Texture,
}

/// Pixels in one row. The shader has the same number.
const COLUMNS: u32 = 256;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const BYTES_PER_PIXEL: u32 = 16;

impl Stops {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            texture: create(device, 1),
        }
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.texture
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    /// Sends the stops of a frame to the GPU.
    pub fn send(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pixels: &[[f32; 4]]) {
        // A window with more gradients than this shows black ones, and keeps working.
        let most = (device.limits().max_texture_dimension_2d * COLUMNS) as usize;
        let pixels = &pixels[..pixels.len().min(most)];
        if pixels.is_empty() {
            return;
        }
        let rows = (pixels.len() as u32).div_ceil(COLUMNS);
        if rows > self.texture.height() {
            let limit = device.limits().max_texture_dimension_2d;
            self.texture = create(device, rows.next_power_of_two().min(limit));
        }
        let mut bytes: Vec<u8> = pixels
            .as_flattened()
            .iter()
            .flat_map(|number| number.to_ne_bytes())
            .collect();
        bytes.resize((rows * COLUMNS * BYTES_PER_PIXEL) as usize, 0);
        queue.write_texture(
            self.texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(COLUMNS * BYTES_PER_PIXEL),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: COLUMNS,
                height: rows,
                depth_or_array_layers: 1,
            },
        );
    }
}

fn create(device: &wgpu::Device, rows: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kroma stops"),
        size: wgpu::Extent3d {
            width: COLUMNS,
            height: rows,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
