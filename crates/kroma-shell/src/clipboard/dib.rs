//! Pictures the way Windows keeps them on its clipboard: a header, sometimes masks, and rows of
//! pixels that mostly start at the bottom.

use kroma_core::image::Image;

/// The first header Windows had for this, and the one that brings the masks with it.
const SHORT_HEADER: usize = 40;
const HEADER_WITH_MASKS: usize = 56;
/// `BI_RGB` and `BI_BITFIELDS`: how the pixels are written down.
const PLAIN: u32 = 0;
const MASKED: u32 = 3;
/// The masks of plain pixels: red, green, blue, and nothing about what is see-through.
const PLAIN_MASKS: [u32; 4] = [0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0];
/// Larger pictures than this are refused, because the numbers may be made up.
const MOST_PIXELS: usize = 64 * 1024 * 1024;

/// Reads a picture with 24 or 32 bits for each pixel, which is what programs put there.
pub(super) fn read(bytes: &[u8]) -> Option<Image> {
    let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let header = number(0)? as usize;
    if header < SHORT_HEADER {
        return None;
    }
    let width = usize::try_from(number(4)?.cast_signed()).ok()?;
    let signed_height = number(8)?.cast_signed();
    let height = signed_height.unsigned_abs() as usize;
    let bits = usize::from(u16::from_le_bytes(bytes.get(14..16)?.try_into().ok()?));
    let written = number(16)?;
    if width == 0 || height == 0 || width.checked_mul(height)? > MOST_PIXELS {
        return None;
    }
    let (masks, start) = match (bits, written) {
        (24, PLAIN) => (PLAIN_MASKS, header),
        (32, PLAIN) => (PLAIN_MASKS, header),
        (32, MASKED) => {
            let opacity = if header >= HEADER_WITH_MASKS {
                number(52)?
            } else {
                0
            };
            let masks = [number(40)?, number(44)?, number(48)?, opacity];
            // Behind the short header, the three masks come before the pixels.
            (masks, header.max(SHORT_HEADER + 12))
        }
        _ => return None,
    };
    // Every row fills whole groups of four bytes.
    let row = (width * bits).div_ceil(32) * 4;
    let rows = bytes.get(start..)?.get(..row.checked_mul(height)?)?;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for line in 0..height {
        let line = if signed_height > 0 {
            height - 1 - line
        } else {
            line
        };
        let row = &rows[line * row..][..width * bits / 8];
        for pixel in row.chunks_exact(bits / 8) {
            let mut whole = [0; 4];
            whole[..pixel.len()].copy_from_slice(pixel);
            let value = u32::from_le_bytes(whole);
            pixels.extend(masks.map(|mask| part(value, mask)));
        }
    }
    make_visible(&mut pixels);
    Image::from_rgba(width as u32, height as u32, pixels).ok()
}

/// One color of a pixel, stretched to a whole byte.
fn part(value: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let most = u64::from(mask >> shift);
    let part = u64::from((value & mask) >> shift);
    (part * u64::from(u8::MAX) / most) as u8
}

/// Many programs leave the opacity at zero without meaning it. Nobody copies an empty picture.
fn make_visible(pixels: &mut [u8]) {
    let (pixels, _) = pixels.as_chunks_mut::<4>();
    if pixels.iter().all(|pixel| pixel[3] == 0) {
        for pixel in pixels {
            pixel[3] = u8::MAX;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn header(width: i32, height: i32, bits: u16, written: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend((SHORT_HEADER as u32).to_le_bytes());
        bytes.extend(width.to_le_bytes());
        bytes.extend(height.to_le_bytes());
        bytes.extend(1_u16.to_le_bytes());
        bytes.extend(bits.to_le_bytes());
        bytes.extend(written.to_le_bytes());
        bytes.resize(SHORT_HEADER, 0);
        bytes
    }

    /// A red pixel and a blue one beside it.
    pub fn two_pixels() -> Vec<u8> {
        let mut bytes = header(2, 1, 32, PLAIN);
        bytes.extend([0, 0, 255, 0, 255, 0, 0, 0]);
        bytes
    }

    #[test]
    fn plain_pixels_are_read_and_nothing_is_see_through() {
        let picture = read(&two_pixels()).expect("it is a picture");
        assert_eq!((picture.width(), picture.height()), (2, 1));
        assert_eq!(picture.pixels(), [255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn rows_start_at_the_bottom_unless_the_height_is_negative() {
        // One gray pixel in each of two rows, with a byte to fill up the row.
        let rows = [10, 10, 10, 0, 200, 200, 200, 0];
        for (height, top) in [(2, 200), (-2, 10)] {
            let mut bytes = header(1, height, 24, PLAIN);
            bytes.extend(rows);
            let picture = read(&bytes).expect("it is a picture");
            assert_eq!(picture.pixels()[0], top);
        }
    }

    #[test]
    fn masks_say_where_the_colors_are() {
        let mut bytes = header(1, 1, 32, MASKED);
        for mask in [0x0000_00FF_u32, 0x0000_FF00, 0x00FF_0000] {
            bytes.extend(mask.to_le_bytes());
        }
        bytes.extend([1, 2, 3, 4]);
        let picture = read(&bytes).expect("it is a picture");
        assert_eq!(picture.pixels(), [1, 2, 3, 255]);

        // The longer header brings a mask for what is see-through.
        let mut bytes = header(1, 1, 32, MASKED);
        bytes[..4].copy_from_slice(&124_u32.to_le_bytes());
        for mask in [0x00FF_0000_u32, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000] {
            bytes.extend(mask.to_le_bytes());
        }
        bytes.resize(124, 0);
        bytes.extend([3, 2, 1, 128]);
        let picture = read(&bytes).expect("it is a picture");
        assert_eq!(picture.pixels(), [1, 2, 3, 128]);
    }

    #[test]
    fn broken_pictures_are_refused() {
        let whole = two_pixels();
        for end in 0..whole.len() {
            assert!(read(&whole[..end]).is_none(), "only {end} bytes");
        }
        let huge = header(i32::MAX, i32::MIN, 32, PLAIN);
        assert!(read(&huge).is_none());
        assert!(read(&header(-1, 1, 32, PLAIN)).is_none());
        assert!(read(&header(1, 1, 8, PLAIN)).is_none(), "color tables");
    }
}
