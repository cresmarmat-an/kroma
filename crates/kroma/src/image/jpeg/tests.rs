use super::*;

const MOST_BYTES: usize = 1 << 24;

/// A picture with smooth colors, and copies of it that another program saved.
const ORIGINAL: &[u8] = include_bytes!("samples/original.png");
const PLAIN: &[u8] = include_bytes!("samples/plain.jpg");
const HALVED: &[u8] = include_bytes!("samples/halved.jpg");
const PROGRESSIVE: &[u8] = include_bytes!("samples/progressive.jpg");
const GRAY: &[u8] = include_bytes!("samples/gray.jpg");

/// The largest difference between two pictures, and the mean one.
fn difference(one: &[u8], other: &[u8]) -> (u8, f32) {
    assert_eq!(one.len(), other.len());
    let apart = one
        .iter()
        .zip(other)
        .map(|(one, other)| one.abs_diff(*other));
    let sum: u32 = apart.clone().map(u32::from).sum();
    (apart.max().unwrap_or(0), sum as f32 / one.len() as f32)
}

#[test]
fn photos_look_like_the_picture_they_were_made_from() {
    let original = super::super::png(ORIGINAL).expect("a valid file");
    for (name, file) in [
        ("plain", PLAIN),
        ("halved", HALVED),
        ("progressive", PROGRESSIVE),
    ] {
        let photo = read(file, MOST_BYTES).expect(name);
        assert_eq!((photo.width, photo.height), (45, 35));
        let (most, mean) = difference(&photo.bytes, original.pixels());
        assert!(
            most < 24 && mean < 2.0,
            "{name}: {most} at most, {mean} on average"
        );
    }
}

#[test]
fn a_gray_photo_is_gray() {
    let photo = read(GRAY, MOST_BYTES).expect("a valid file");
    let (pixels, _) = photo.bytes.as_chunks::<4>();
    assert!(
        pixels
            .iter()
            .all(|[red, green, blue, opacity]| red == green && green == blue && *opacity == 255)
    );
    // The original is dark at its top left and light at its bottom right.
    assert!(pixels[0][0] < 60 && pixels[pixels.len() - 1][0] > 200);
}

#[test]
fn broken_photos_are_errors_or_come_out_wrong_but_never_crash() {
    for file in [PLAIN, HALVED, PROGRESSIVE, GRAY] {
        for length in (0..file.len()).step_by(7) {
            let _ = read(&file[..length], MOST_BYTES);
        }
        for index in 0..file.len() {
            let mut broken = file.to_vec();
            for value in [0x00, 0xff, broken[index] ^ 0x55] {
                broken[index] = value;
                let _ = read(&broken, MOST_BYTES);
            }
        }
    }
    assert!(read(b"not a photo", MOST_BYTES).is_err());
    assert!(read(PLAIN, 1000).is_err());
}
