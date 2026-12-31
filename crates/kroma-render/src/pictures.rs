//! Copies of the app's pictures on the GPU.

use std::collections::HashMap;

use kroma_core::image::Image;

use crate::users::{Users, WindowNumber};

struct Picture {
    view: wgpu::TextureView,
    users: Users,
}

/// Pictures on screen. One that no window draws any more is given back after the next frame.
#[derive(Default)]
pub(crate) struct Pictures {
    pictures: HashMap<u64, Picture>,
}

impl Pictures {
    /// Starts over for one window. What only its last frame but one drew is gone after this.
    pub fn begin_frame(&mut self, window: WindowNumber) {
        self.pictures
            .retain(|_, picture| picture.users.start_over(window));
    }

    pub fn load(
        &mut self,
        window: WindowNumber,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &Image,
    ) {
        let picture = self.pictures.entry(image.id()).or_insert_with(|| Picture {
            view: upload(device, queue, image),
            users: Users::default(),
        });
        picture.users.add(window);
    }

    /// Lets go of what only this window used.
    pub fn forget(&mut self, window: WindowNumber) {
        self.pictures
            .retain(|_, picture| picture.users.remove(window));
    }

    pub fn view(&self, id: u64) -> Option<&wgpu::TextureView> {
        self.pictures.get(&id).map(|picture| &picture.view)
    }
}

/// Half as many pixels each way, for drawing the picture small without flicker.
struct Level {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, image: &Image) -> wgpu::TextureView {
    let limit = device.limits().max_texture_dimension_2d;
    let mut level = premultiplied(image);
    while level.width > limit || level.height > limit {
        level = halve(&level);
    }
    let size = wgpu::Extent3d {
        width: level.width,
        height: level.height,
        depth_or_array_layers: 1,
    };
    let count = size.max_mips(wgpu::TextureDimension::D2);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kroma picture"),
        size,
        mip_level_count: count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for mip_level in 0..count {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &level.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(level.width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: level.width,
                height: level.height,
                depth_or_array_layers: 1,
            },
        );
        level = halve(&level);
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Colors weighted by opacity, so see-through pixels don't bleed their hidden color.
fn premultiplied(image: &Image) -> Level {
    let weigh = |pixel: &[u8; 4]| {
        let [red, green, blue, opacity] = pixel.map(u16::from);
        [red, green, blue, 255].map(|part| ((part * opacity + 127) / 255) as u8)
    };
    let (pixels, _) = image.pixels().as_chunks::<4>();
    // A texture needs at least one pixel, and an empty picture has none.
    if pixels.is_empty() {
        return Level {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        };
    }
    Level {
        width: image.width(),
        height: image.height(),
        pixels: pixels.iter().flat_map(weigh).collect(),
    }
}

fn halve(level: &Level) -> Level {
    let (width, height) = ((level.width / 2).max(1), (level.height / 2).max(1));
    let at = |x: u32, y: u32, part: usize| {
        let (x, y) = (
            x.min(level.width - 1) as usize,
            y.min(level.height - 1) as usize,
        );
        u16::from(level.pixels[(y * level.width as usize + x) * 4 + part])
    };
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            for part in 0..4 {
                let sum = at(x * 2, y * 2, part)
                    + at(x * 2 + 1, y * 2, part)
                    + at(x * 2, y * 2 + 1, part)
                    + at(x * 2 + 1, y * 2 + 1, part);
                pixels.push(((sum + 2) / 4) as u8);
            }
        }
    }
    Level {
        width,
        height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_averages_four_pixels() {
        let pixels = [
            [0, 0, 0, 0],
            [40, 0, 0, 100],
            [0, 80, 0, 100],
            [0, 0, 0, 200],
        ]
        .concat();
        let half = halve(&Level {
            width: 2,
            height: 2,
            pixels,
        });
        assert_eq!((half.width, half.height), (1, 1));
        assert_eq!(half.pixels, [10, 20, 0, 100]);
    }

    #[test]
    fn odd_and_thin_pictures_halve_down_to_one_pixel() {
        let mut level = Level {
            width: 5,
            height: 1,
            pixels: vec![200; 20],
        };
        for expected in [2, 1, 1] {
            level = halve(&level);
            assert_eq!((level.width, level.height), (expected, 1));
            assert!(level.pixels.iter().all(|&part| part == 200));
        }
    }

    #[test]
    fn hidden_colors_do_not_bleed() {
        let image = Image::from_rgba(1, 1, vec![255, 255, 255, 0]).expect("four bytes");
        assert_eq!(premultiplied(&image).pixels, [0; 4]);
    }
}
