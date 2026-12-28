//! Pictures.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::geometry::{Area, Size};

/// A picture. Copies share the same pixels.
#[derive(Clone, Debug)]
pub struct Image {
    id: u64,
    width: u32,
    height: u32,
    pixels: Arc<[u8]>,
}

/// Two pictures are the same if one is a copy of the other. Their pixels aren't compared.
impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// Why pixels could not become an [`Image`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WrongPixelCount {
    /// Bytes the size calls for.
    pub expected: usize,
    /// Bytes that were given.
    pub given: usize,
}

impl std::fmt::Display for WrongPixelCount {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            formatter,
            "the image size needs {} bytes, not {}",
            self.expected, self.given
        )
    }
}

impl std::error::Error for WrongPixelCount {}

impl Image {
    /// Makes a picture from rows of red, green, blue and opacity bytes.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, WrongPixelCount> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let expected = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if pixels.len() != expected {
            return Err(WrongPixelCount {
                expected,
                given: pixels.len(),
            });
        }
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            id,
            width,
            height,
            pixels: pixels.into(),
        })
    }

    /// A number no other picture in this program has.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Where the picture goes to fill an area without being squeezed. It may stick out.
    pub fn cover(&self, area: Area) -> Area {
        let (width, height) = (self.width.max(1) as f32, self.height.max(1) as f32);
        let factor = (area.width / width).max(area.height / height);
        let center = area.center();
        let size = Size::new(width * factor, height * factor);
        Area::new(
            center.x - size.width / 2.0,
            center.y - size.height / 2.0,
            size.width,
            size.height,
        )
    }

    /// Rows of red, green, blue and opacity bytes.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_check_their_size() {
        assert!(Image::from_rgba(2, 2, vec![0; 16]).is_ok());
        let error = Image::from_rgba(2, 2, vec![0; 15]).expect_err("one byte is missing");
        assert_eq!(
            error,
            WrongPixelCount {
                expected: 16,
                given: 15
            }
        );
    }

    #[test]
    fn covering_keeps_proportions() {
        let wide = Image::from_rgba(4, 2, vec![0; 32]).expect("the size is right");
        let place = wide.cover(Area::new(0.0, 0.0, 10.0, 10.0));
        assert_eq!(place, Area::new(-5.0, 0.0, 20.0, 10.0));
    }

    #[test]
    fn huge_image_sizes_are_refused() {
        assert!(Image::from_rgba(u32::MAX, u32::MAX, Vec::new()).is_err());
    }
}
