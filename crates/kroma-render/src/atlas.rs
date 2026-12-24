//! Keeps the pictures of all letters on screen in two textures.

use std::collections::HashMap;

use kroma_core::text::{GlyphImage, TextEngine};

use crate::packer::Packer;

/// A letter at one size and one position within a pixel.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct GlyphKey {
    pub font: u32,
    pub size: u32,
    pub glyph: u32,
    /// Quarters of a pixel to the right.
    pub shift: u8,
}

/// Letters are drawn at this many positions within a pixel. More would not be visible.
pub(crate) const SHIFTS: u8 = 4;

/// Where a letter's picture is. Sizes are in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    /// From the letter's position to the left edge.
    pub left: f32,
    /// From the line the letter stands on up to the top edge.
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// Left, top, right and bottom in the texture, from 0 to 1.
    pub texture: [f32; 4],
    pub colored: bool,
}

/// There is no room left. The atlas has to be emptied or made larger.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Full;

/// One texture and what is free in it.
struct Page {
    texture: wgpu::Texture,
    packer: Packer,
    side: u32,
    bytes_per_pixel: u32,
}

/// Empty pixels around each picture, so smoothing never picks up a neighbor.
const MARGIN: u32 = 1;
const FIRST_SIDE: u32 = 512;
const LARGEST_SIDE: u32 = 4096;

impl Page {
    fn new(device: &wgpu::Device, side: u32, format: wgpu::TextureFormat) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kroma letters"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let bytes_per_pixel = format.block_copy_size(None).unwrap_or(1);
        Self {
            texture,
            packer: Packer::new(side),
            side,
            bytes_per_pixel,
        }
    }

    fn put(&mut self, queue: &wgpu::Queue, image: &GlyphImage) -> Result<[f32; 4], Full> {
        let (width, height) = (image.width + MARGIN * 2, image.height + MARGIN * 2);
        let (left, top) = self.packer.place(width, height).ok_or(Full)?;
        let origin = wgpu::Origin3d {
            x: left + MARGIN,
            y: top + MARGIN,
            z: 0,
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            &image.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * self.bytes_per_pixel),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
        );
        let share = |pixel: u32| pixel as f32 / self.side as f32;
        Ok([
            share(origin.x),
            share(origin.y),
            share(origin.x + image.width),
            share(origin.y + image.height),
        ])
    }
}

/// The pictures of all letters on screen. Letters with nothing to show are remembered as such.
pub(crate) struct Atlas {
    plain: Page,
    colored: Page,
    spots: HashMap<GlyphKey, Option<Spot>>,
}

const PLAIN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
const COLORED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            plain: Page::new(device, FIRST_SIDE, PLAIN_FORMAT),
            // Most windows never show a colored letter, so this one starts tiny.
            colored: Page::new(device, FIRST_SIDE / 4, COLORED_FORMAT),
            spots: HashMap::new(),
        }
    }

    pub fn views(&self) -> [wgpu::TextureView; 2] {
        [&self.plain, &self.colored].map(|page| {
            page.texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        })
    }

    /// Finds a letter's picture, drawing it first if it is new.
    pub fn spot(
        &mut self,
        queue: &wgpu::Queue,
        engine: &mut dyn TextEngine,
        key: GlyphKey,
    ) -> Result<Option<Spot>, Full> {
        if let Some(spot) = self.spots.get(&key) {
            return Ok(*spot);
        }
        let shift = f32::from(key.shift) / f32::from(SHIFTS);
        let image = engine.draw(key.font, f32::from_bits(key.size), key.glyph, shift);
        let spot = if image.width == 0 || image.height == 0 {
            None
        } else {
            let page = if image.colored {
                &mut self.colored
            } else {
                &mut self.plain
            };
            Some(Spot {
                left: image.left as f32,
                top: image.top as f32,
                width: image.width as f32,
                height: image.height as f32,
                texture: page.put(queue, &image)?,
                colored: image.colored,
            })
        };
        self.spots.insert(key, spot);
        Ok(spot)
    }

    /// Starts over with larger pages. Returns false when they are as large as they may be.
    pub fn enlarge(&mut self, device: &wgpu::Device) -> bool {
        let limit = device.limits().max_texture_dimension_2d.min(LARGEST_SIDE);
        let could_grow = self.plain.side < limit || self.colored.side < limit;
        let larger = |page: &Page| (page.side * 2).min(limit);
        self.plain = Page::new(device, larger(&self.plain), PLAIN_FORMAT);
        self.colored = Page::new(device, larger(&self.colored), COLORED_FORMAT);
        self.spots.clear();
        could_grow
    }
}
