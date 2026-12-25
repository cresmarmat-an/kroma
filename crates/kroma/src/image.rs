//! Reads pictures from files.

mod jpeg;

use std::fmt;
use std::io::Cursor;

use kroma_core::image::Image;

/// Why a file could not become a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageError(String);

impl fmt::Display for ImageError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "the picture can't be read: {}", self.0)
    }
}

impl std::error::Error for ImageError {}

/// A picture may take this much memory. It stops a tiny file from unpacking into gigabytes.
const MOST_BYTES: usize = 256 * 1024 * 1024;

/// Reads a PNG picture from the bytes of its file.
pub fn png(file: &[u8]) -> Result<Image, ImageError> {
    let failed = |error: png::DecodingError| ImageError(error.to_string());
    let limits = png::Limits { bytes: MOST_BYTES };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(file), limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(failed)?;
    let size = reader
        .output_buffer_size()
        .filter(|size| *size <= MOST_BYTES)
        .ok_or_else(|| ImageError("it is too large".into()))?;
    let mut bytes = vec![0; size];
    let info = reader.next_frame(&mut bytes).map_err(failed)?;
    bytes.truncate(info.buffer_size());
    let pixels = to_rgba(&bytes, info.color_type);
    Image::from_rgba(info.width, info.height, pixels).map_err(|error| ImageError(error.to_string()))
}

/**
    Reads a JPEG photo from the bytes of its file. Photos made for printing, with four colors, are
    refused.
*/
pub fn jpeg(file: &[u8]) -> Result<Image, ImageError> {
    let photo = jpeg::read(file, MOST_BYTES).map_err(ImageError)?;
    Image::from_rgba(photo.width, photo.height, photo.bytes)
        .map_err(|error| ImageError(error.to_string()))
}

fn to_rgba(bytes: &[u8], kind: png::ColorType) -> Vec<u8> {
    match kind {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::GrayscaleAlpha => {
            let (pixels, _) = bytes.as_chunks::<2>();
            pixels
                .iter()
                .flat_map(|&[gray, opacity]| [gray, gray, gray, opacity])
                .collect()
        }
        png::ColorType::Grayscale => bytes
            .iter()
            .flat_map(|&gray| [gray, gray, gray, u8::MAX])
            .collect(),
        // The decoder turns color tables into plain colors before they get here.
        png::ColorType::Rgb | png::ColorType::Indexed => {
            let (pixels, _) = bytes.as_chunks::<3>();
            pixels
                .iter()
                .flat_map(|&[red, green, blue]| [red, green, blue, u8::MAX])
                .collect()
        }
    }
}

/// Writes a picture as a PNG file, for [`crate::testing::Screenshot::save`].
pub(crate) fn write_png(
    path: &std::path::Path,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<(), ImageError> {
    let file = std::fs::File::create(path).map_err(|error| ImageError(error.to_string()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|error| ImageError(error.to_string()))?;
    writer
        .write_image_data(pixels)
        .map_err(|error| ImageError(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(kind: png::ColorType, pixels: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 2, 1);
        encoder.set_color(kind);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("the size is valid");
        writer.write_image_data(pixels).expect("two pixels");
        writer.finish().expect("writing to memory works");
        file
    }

    #[test]
    fn every_kind_of_pixel_becomes_rgba() {
        for (kind, pixels, expected) in [
            (
                png::ColorType::Grayscale,
                vec![9, 200],
                [9, 9, 9, 255, 200, 200, 200, 255],
            ),
            (
                png::ColorType::GrayscaleAlpha,
                vec![9, 8, 7, 6],
                [9, 9, 9, 8, 7, 7, 7, 6],
            ),
            (
                png::ColorType::Rgb,
                vec![1, 2, 3, 4, 5, 6],
                [1, 2, 3, 255, 4, 5, 6, 255],
            ),
            (
                png::ColorType::Rgba,
                vec![1, 2, 3, 4, 5, 6, 7, 8],
                [1, 2, 3, 4, 5, 6, 7, 8],
            ),
        ] {
            let image = png(&encode(kind, &pixels)).expect("a valid file");
            assert_eq!(image.pixels(), expected, "{kind:?}");
        }
    }

    #[test]
    fn broken_files_are_errors_and_not_crashes() {
        let whole = encode(png::ColorType::Rgb, &[1, 2, 3, 4, 5, 6]);
        for length in 0..whole.len() - 12 {
            assert!(png(&whole[..length]).is_err(), "{length} bytes were enough");
        }
        assert!(png(b"not a picture").is_err());
    }
}
