//! The numbers that go to programs of the app, laid out the way the GPU reads them.

use kroma_core::geometry::Area;
use kroma_core::shader::{Inputs, Number, Texture};

use super::{MOST_TEXTURES, TextureId};

/// Blocks can only start at multiples of this.
const STEP: usize = 256;
/// The size of the shape, a pixel and the time. Then a place on each picture, and its level.
const FRAME_NUMBERS: usize = 4 + MOST_TEXTURES * 4 + MOST_TEXTURES;
pub(super) const FRAME_BYTES: u64 = (FRAME_NUMBERS * size_of::<f32>()) as u64;

/// What one use of a program reads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Block {
    pub program: u64,
    pub textures: Vec<TextureId>,
    /// Where the numbers from Kroma begin, and how many bytes there are.
    pub frame: (u64, u64),
    /// The same for the values from the app.
    pub values: (u64, u64),
}

/// All blocks of one frame.
#[derive(Default)]
pub(crate) struct Blocks {
    pub bytes: Vec<u8>,
    pub list: Vec<Block>,
}

impl Blocks {
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.list.clear();
    }

    /**
        Adds the numbers for one use of a program and returns its place in the list. `area` is what
        the program counts across, in logical pixels, and `zoom` says how many physical ones each
        of those has.
    */
    pub fn add(
        &mut self,
        program: u64,
        inputs: &Inputs,
        area: Area,
        zoom: f32,
        time: f32,
    ) -> usize {
        let mut numbers = [0.0; FRAME_NUMBERS];
        numbers[..4].copy_from_slice(&[area.width, area.height, 1.0 / zoom, time]);
        let (fits, levels) = numbers[4..].split_at_mut(MOST_TEXTURES * 4);
        let fits = fits.as_chunks_mut::<4>().0.iter_mut();
        for ((fit, level), (_, texture)) in fits.zip(levels).zip(inputs.textures()) {
            (*fit, *level) = lay(texture, area, zoom);
        }
        let frame = self.put(numbers.as_slice());

        let padded = inputs.values().iter().map(|(_, value)| match *value {
            Number::One(one) => [one, 0.0, 0.0, 0.0],
            Number::Two([one, two]) => [one, two, 0.0, 0.0],
            Number::Four(four) => four,
        });
        let values: Vec<[f32; 4]> = padded.collect();
        // Something has to be bound, even if the program never looks at it.
        let values = if values.is_empty() {
            frame
        } else {
            self.put(values.as_flattened())
        };
        let textures = inputs.textures().iter();
        self.list.push(Block {
            program,
            textures: textures
                .map(|(_, texture)| TextureId::of(texture))
                .collect(),
            frame,
            values,
        });
        self.list.len() - 1
    }

    fn put(&mut self, numbers: &[f32]) -> (u64, u64) {
        let start = self.bytes.len().next_multiple_of(STEP);
        self.bytes.resize(start, 0);
        self.bytes
            .extend(numbers.iter().flat_map(|number| number.to_ne_bytes()));
        (start as u64, size_of_val(numbers) as u64)
    }
}

/// How a place on the shape becomes one on the texture, and which of its sizes to look at.
fn lay(texture: &Texture, area: Area, zoom: f32) -> ([f32; 4], f32) {
    let Texture::Image(image, over) = texture else {
        return ([1.0, 1.0, 0.0, 0.0], 0.0);
    };
    let whole = over.unwrap_or_else(|| image.cover(area));
    let (width, height) = (whole.width.max(0.001), whole.height.max(0.001));
    let fit = [
        area.width / width,
        area.height / height,
        (area.x - whole.x) / width,
        (area.y - whole.y) / height,
    ];
    let pixels_in_one = image.width() as f32 / (width * zoom);
    (fit, pixels_in_one.max(1.0).log2())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::image::Image;

    const AREA: Area = Area::new(10.0, 20.0, 100.0, 50.0);

    #[test]
    fn every_block_starts_where_the_gpu_allows_it() {
        let mut blocks = Blocks::default();
        let inputs = Inputs::new().set("one", 1.0).set("two", (2.0, 3.0));
        for _ in 0..3 {
            blocks.add(7, &inputs, AREA, 2.0, 0.5);
        }
        for block in &blocks.list {
            for (start, bytes) in [block.frame, block.values] {
                assert_eq!(start % STEP as u64, 0);
                assert!(start + bytes <= blocks.bytes.len() as u64);
            }
        }
        let start = blocks.list[2].values.0 as usize;
        let second = &blocks.bytes[start + 16..start + 24];
        assert_eq!(second, [2.0_f32, 3.0].map(f32::to_ne_bytes).as_flattened());
    }

    #[test]
    fn a_program_without_values_still_has_something_bound() {
        let mut blocks = Blocks::default();
        blocks.add(7, &Inputs::new(), AREA, 1.0, 0.0);
        assert_eq!(blocks.list[0].frame, blocks.list[0].values);
    }

    #[test]
    fn a_picture_covers_the_shape_unless_it_is_placed() {
        let image = Image::from_rgba(200, 200, vec![0; 160_000]).expect("the size is right");
        let (fit, level) = lay(&Texture::Image(image.clone(), None), AREA, 1.0);
        // The shape is half as high as it is wide, so a quarter is cut off at both ends.
        assert_eq!((fit, level), ([1.0, 0.5, 0.0, 0.25], 1.0));
        let placed = Texture::Image(image, Some(Area::new(0.0, 0.0, 200.0, 200.0)));
        assert_eq!(lay(&placed, AREA, 1.0).0, [0.5, 0.25, 0.05, 0.1]);
    }
}
