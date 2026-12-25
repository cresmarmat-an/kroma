//! Keeps the pictures of all letters and paths on screen in three textures.

use std::collections::HashMap;
use std::rc::Rc;

use kroma_core::text::TextEngine;

use crate::mask::{Job, Look, Piece, Tile};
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

/// A piece of a path's mask, and where its picture is in the texture, from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Patch {
    pub piece: Piece,
    pub texture: [f32; 4],
}

/// What there is no room left for. That part of the atlas has to be emptied or made larger.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Full {
    Letters,
    Masks,
}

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
const LARGEST_LETTERS: u32 = 4096;
/// A large, very sharp screen full of thin lines needs more than 4096.
const LARGEST_MASKS: u32 = 8192;

impl Page {
    fn new(device: &wgpu::Device, side: u32, format: wgpu::TextureFormat) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kroma atlas"),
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

    /// Forgets everything in it, and doubles its side if it should be `larger`.
    fn empty(&mut self, device: &wgpu::Device, larger: bool, limit: u32) {
        let side = if larger { self.side * 2 } else { self.side };
        let side = side.min(limit);
        if side == self.side {
            // Frames before this one have been handed to the GPU, so it can be written over.
            self.packer = Packer::new(side);
        } else {
            *self = Self::new(device, side, self.texture.format());
        }
    }

    /// Finds room for a picture and gives its left, top, right and bottom, from 0 to 1.
    fn put(
        &mut self,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Option<[f32; 4]> {
        let (left, top) = self.packer.place(width + MARGIN * 2, height + MARGIN * 2)?;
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
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * self.bytes_per_pixel),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let share = |pixel: u32| pixel as f32 / self.side as f32;
        Some([
            share(origin.x),
            share(origin.y),
            share(origin.x + width),
            share(origin.y + height),
        ])
    }
}

/// The pictures of all letters and paths on screen.
pub(crate) struct Atlas {
    plain: Page,
    colored: Page,
    /// Letters with nothing to show are remembered as such.
    letters: HashMap<GlyphKey, Option<Spot>>,
    mask_page: Page,
    masks: HashMap<MaskKey, Rc<[Patch]>>,
    /// Where the squares of large shapes are, which many masks of one moving shape share.
    tiles: HashMap<u64, [f32; 4]>,
    /// The middle of a few covered pixels, which every full piece shows.
    covered: Option<[f32; 4]>,
}

/// Which path it is, and whether its mask may be cut into pieces.
type MaskKey = (u64, bool);

/// A square of this many covered pixels has a middle that no smoothing reaches from outside.
const COVERED_SIDE: u32 = 3;

const PLAIN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
const COLORED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            plain: Page::new(device, FIRST_SIDE, PLAIN_FORMAT),
            // Most windows never show a colored letter, so this one starts tiny.
            colored: Page::new(device, FIRST_SIDE / 4, COLORED_FORMAT),
            letters: HashMap::new(),
            mask_page: Page::new(device, FIRST_SIDE / 2, PLAIN_FORMAT),
            masks: HashMap::new(),
            tiles: HashMap::new(),
            covered: None,
        }
    }

    pub fn views(&self) -> [wgpu::TextureView; 3] {
        [&self.plain, &self.colored, &self.mask_page].map(|page| {
            page.texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        })
    }

    /// Finds a letter's picture, drawing it first if it is new.
    pub fn letter(
        &mut self,
        queue: &wgpu::Queue,
        engine: &mut dyn TextEngine,
        key: GlyphKey,
    ) -> Result<Option<Spot>, Full> {
        if let Some(spot) = self.letters.get(&key) {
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
                texture: page
                    .put(queue, image.width, image.height, &image.pixels)
                    .ok_or(Full::Letters)?,
                colored: image.colored,
            })
        };
        self.letters.insert(key, spot);
        Ok(spot)
    }

    /**
        Finds a path's mask, drawing it first if it is new. One that lies straight on the pixels
        of the screen comes in pieces. The others are stretched or turned, and that would show
        where two pieces meet.
    */
    pub fn mask(
        &mut self,
        queue: &wgpu::Queue,
        job: &Job,
        is_straight: bool,
    ) -> Result<Rc<[Patch]>, Full> {
        let key = (job.key, is_straight && job.is_exact());
        if let Some(patches) = self.masks.get(&key) {
            return Ok(patches.clone());
        }
        let tiles = if key.1 { job.tiles() } else { None };
        let patches: Rc<[Patch]> = match tiles {
            Some(tiles) => self.put_tiles(queue, tiles)?.into(),
            None => self.put_pieces(queue, job, key.1)?.into(),
        };
        self.masks.insert(key, patches.clone());
        Ok(patches)
    }

    /// Draws the squares of a large shape that are new.
    fn put_tiles(&mut self, queue: &wgpu::Queue, tiles: Vec<Tile>) -> Result<Vec<Patch>, Full> {
        let mut patches = Vec::with_capacity(tiles.len());
        for Tile { piece, ink } in tiles {
            let texture = match ink {
                None => self.covered(queue)?,
                Some(ink) => match self.tiles.get(&ink.key) {
                    Some(texture) => *texture,
                    None => {
                        let pixels = ink.draw();
                        let texture = self.put_mask(queue, piece.width, piece.height, &pixels)?;
                        self.tiles.insert(ink.key, texture);
                        texture
                    }
                },
            };
            patches.push(Patch { piece, texture });
        }
        Ok(patches)
    }

    /// Draws a whole mask, and cuts it into pieces if it may be cut.
    fn put_pieces(
        &mut self,
        queue: &wgpu::Queue,
        job: &Job,
        in_pieces: bool,
    ) -> Result<Vec<Patch>, Full> {
        let mask = job.draw();
        let pieces = if in_pieces {
            mask.pieces()
        } else {
            mask.whole()
        };
        pieces
            .into_iter()
            .map(|piece| {
                let texture = match piece.look {
                    Look::Full => self.covered(queue)?,
                    Look::Mixed => {
                        let pixels = mask.cut_out(&piece);
                        self.put_mask(queue, piece.width, piece.height, &pixels)?
                    }
                };
                Ok(Patch { piece, texture })
            })
            .collect()
    }

    fn put_mask(
        &mut self,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<[f32; 4], Full> {
        self.mask_page
            .put(queue, width, height, pixels)
            .ok_or(Full::Masks)
    }

    fn covered(&mut self, queue: &wgpu::Queue) -> Result<[f32; 4], Full> {
        if let Some(texture) = self.covered {
            return Ok(texture);
        }
        let pixels = [u8::MAX; (COVERED_SIDE * COVERED_SIDE) as usize];
        let [left, top, right, bottom] =
            self.put_mask(queue, COVERED_SIDE, COVERED_SIDE, &pixels)?;
        let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
        self.covered = Some([x, y, x, y]);
        Ok([x, y, x, y])
    }

    /// Makes room by forgetting old pictures, on a larger page if `larger` says so.
    pub fn make_room(&mut self, device: &wgpu::Device, full: Full, larger: bool) {
        let limit = largest_side(device, full);
        match full {
            Full::Letters => {
                self.plain.empty(device, larger, limit);
                self.colored.empty(device, larger, limit);
                self.letters.clear();
            }
            Full::Masks => {
                self.mask_page.empty(device, larger, limit);
                self.masks.clear();
                self.tiles.clear();
                self.covered = None;
            }
        }
    }

    pub fn can_grow(&self, device: &wgpu::Device, full: Full) -> bool {
        let limit = largest_side(device, full);
        match full {
            Full::Letters => self.plain.side < limit || self.colored.side < limit,
            Full::Masks => self.mask_page.side < limit,
        }
    }
}

fn largest_side(device: &wgpu::Device, full: Full) -> u32 {
    let largest = match full {
        Full::Letters => LARGEST_LETTERS,
        Full::Masks => LARGEST_MASKS,
    };
    device.limits().max_texture_dimension_2d.min(largest)
}
