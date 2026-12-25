//! Reads JPEG photos, the plain ones and those that get sharper while they load.

mod bits;
mod pixels;
mod scan;

use bits::Codes;
use scan::Scan;

/// Why a file is not a photo this can read.
type Wrong = String;

/// Coefficients in one block of eight by eight pixels.
const BLOCK: usize = 64;

/// The order in which a file has the coefficients of a block, from coarse to fine.
#[rustfmt::skip]
const ZIGZAG: [usize; BLOCK] = [
     0,  1,  8, 16,  9,  2,  3, 10, 17, 24, 32, 25, 18, 11,  4,  5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13,  6,  7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// One of the colors a photo is made of: brightness, or a difference to it.
struct Plane {
    id: u8,
    /// How many blocks it has in each unit of the file.
    across: usize,
    down: usize,
    /// Which table its coefficients were divided by.
    steps: usize,
    /// Blocks in each row, whole units only.
    columns: usize,
    rows: usize,
    blocks: Vec<[i32; BLOCK]>,
}

/// What the file says about the photo.
struct Frame {
    width: usize,
    height: usize,
    progressive: bool,
    /// The most blocks any plane has in a unit, each way.
    across: usize,
    down: usize,
    planes: Vec<Plane>,
}

/// Everything read so far.
#[derive(Default)]
struct Photo {
    steps: [Option<[i32; BLOCK]>; 4],
    coarse: [Option<Codes>; 4],
    fine: [Option<Codes>; 4],
    frame: Option<Frame>,
    /// After how many units a scan starts afresh. Zero is never.
    restart: usize,
    /// Whether the file says that its colors are red, green and blue already.
    is_rgb: bool,
}

/// A photo as rows of red, green, blue and opacity.
pub(super) struct Pixels {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// Reads a file. A photo that would take more memory than `most_bytes` is refused.
pub(super) fn read(file: &[u8], most_bytes: usize) -> Result<Pixels, Wrong> {
    let mut photo = Photo::default();
    let mut rest = file.strip_prefix(&[0xff, 0xd8]).ok_or("it is no JPEG")?;
    let mut has_scan = false;
    loop {
        let (marker, after) = next_marker(rest)?;
        rest = after;
        if marker == marker::END {
            break;
        }
        let (length, _) = rest.split_first_chunk::<2>().ok_or(CUT_SHORT)?;
        let length = usize::from(u16::from_be_bytes(*length));
        let part = rest.get(2..length).ok_or(CUT_SHORT)?;
        rest = &rest[length..];
        match marker {
            marker::STEPS => photo.read_steps(part)?,
            marker::CODES => photo.read_codes(part)?,
            marker::RESTART => photo.restart = usize::from(word(part, 0)?),
            marker::ADOBE => photo.is_rgb = part.starts_with(b"Adobe") && part.get(11) == Some(&0),
            marker::PLAIN | marker::EXTENDED | marker::PROGRESSIVE => {
                if photo.frame.is_some() {
                    return Err("it has two photos in one".into());
                }
                let progressive = marker == marker::PROGRESSIVE;
                photo.frame = Some(Frame::read(part, progressive, most_bytes)?);
            }
            0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                return Err("it is a rare kind of JPEG".into());
            }
            marker::SCAN => {
                rest = photo.read_scan(part, rest)?;
                has_scan = true;
            }
            _ => {}
        }
        // Some cameras leave out the end.
        if rest.is_empty() && has_scan {
            break;
        }
    }
    let Photo {
        frame,
        steps,
        is_rgb,
        ..
    } = photo;
    let frame = frame.filter(|_| has_scan).ok_or(CUT_SHORT)?;
    pixels::paint(&frame, &steps, is_rgb)
}

const CUT_SHORT: &str = "the file ends too soon";

/// What the parts of a file begin with, after a byte of 255.
mod marker {
    pub const PLAIN: u8 = 0xc0;
    pub const EXTENDED: u8 = 0xc1;
    pub const PROGRESSIVE: u8 = 0xc2;
    pub const CODES: u8 = 0xc4;
    pub const END: u8 = 0xd9;
    pub const SCAN: u8 = 0xda;
    pub const STEPS: u8 = 0xdb;
    pub const RESTART: u8 = 0xdd;
    pub const ADOBE: u8 = 0xee;
}

fn next_marker(file: &[u8]) -> Result<(u8, &[u8]), Wrong> {
    let start = file.iter().position(|byte| *byte == 0xff);
    let start = start.ok_or(CUT_SHORT)?;
    let after = &file[start..];
    let filled = after.iter().position(|byte| *byte != 0xff);
    let filled = filled.ok_or(CUT_SHORT)?;
    Ok((after[filled], &after[filled + 1..]))
}

fn byte(part: &[u8], index: usize) -> Result<u8, Wrong> {
    part.get(index).copied().ok_or_else(|| CUT_SHORT.into())
}

fn word(part: &[u8], index: usize) -> Result<u16, Wrong> {
    Ok(u16::from_be_bytes([
        byte(part, index)?,
        byte(part, index + 1)?,
    ]))
}

impl Frame {
    fn read(part: &[u8], progressive: bool, most_bytes: usize) -> Result<Self, Wrong> {
        if byte(part, 0)? != 8 {
            return Err("its colors have more than 8 bits".into());
        }
        let (height, width) = (usize::from(word(part, 1)?), usize::from(word(part, 3)?));
        let count = usize::from(byte(part, 5)?);
        if width == 0 || height == 0 {
            return Err("it is empty".into());
        }
        if !matches!(count, 1 | 3) {
            return Err("its colors are made for printing".into());
        }
        // Four bytes for each pixel of the picture, and four for each coefficient.
        if width * height * (4 + count * 4) > most_bytes {
            return Err("it is too large".into());
        }
        let mut planes = Vec::with_capacity(count);
        for index in 0..count {
            let start = 6 + index * 3;
            let share = byte(part, start + 1)?;
            // A single plane is stored block by block, whatever the file says.
            let (across, down) = if count == 1 {
                (1, 1)
            } else {
                (usize::from(share >> 4), usize::from(share & 15))
            };
            if !(1..=4).contains(&across) || !(1..=4).contains(&down) {
                return Err("its planes don't fit together".into());
            }
            planes.push(Plane {
                id: byte(part, start)?,
                across,
                down,
                steps: usize::from(byte(part, start + 2)? & 3),
                columns: 0,
                rows: 0,
                blocks: Vec::new(),
            });
        }
        let most = |size: fn(&Plane) -> usize| planes.iter().map(size).max().unwrap_or(1);
        let (across, down) = (most(|plane| plane.across), most(|plane| plane.down));
        let units = (width.div_ceil(8 * across), height.div_ceil(8 * down));
        for plane in &mut planes {
            (plane.columns, plane.rows) = (units.0 * plane.across, units.1 * plane.down);
            plane.blocks = vec![[0; BLOCK]; plane.columns * plane.rows];
        }
        Ok(Self {
            width,
            height,
            progressive,
            across,
            down,
            planes,
        })
    }
}

impl Photo {
    fn read_steps(&mut self, mut part: &[u8]) -> Result<(), Wrong> {
        while let Some((&head, after)) = part.split_first() {
            let is_wide = head >> 4 != 0;
            let size = if is_wide { 2 } else { 1 };
            let numbers = after.get(..BLOCK * size).ok_or(CUT_SHORT)?;
            let mut steps = [0; BLOCK];
            for (index, place) in ZIGZAG.into_iter().enumerate() {
                steps[place] = if is_wide {
                    i32::from(word(numbers, index * 2)?)
                } else {
                    i32::from(numbers[index])
                };
            }
            self.steps[usize::from(head & 3)] = Some(steps);
            part = &after[BLOCK * size..];
        }
        Ok(())
    }

    fn read_codes(&mut self, mut part: &[u8]) -> Result<(), Wrong> {
        while let Some((&head, after)) = part.split_first() {
            let (counts, after) = after.split_first_chunk::<16>().ok_or(CUT_SHORT)?;
            let total = counts.iter().map(|count| usize::from(*count)).sum();
            let values = after.get(..total).ok_or(CUT_SHORT)?;
            let codes = Codes::new(counts, values)?;
            let tables = if head >> 4 == 0 {
                &mut self.coarse
            } else {
                &mut self.fine
            };
            tables[usize::from(head & 3)] = Some(codes);
            part = &after[total..];
        }
        Ok(())
    }

    /// Reads one pass over the photo, and returns what comes after it.
    fn read_scan<'a>(&mut self, part: &[u8], file: &'a [u8]) -> Result<&'a [u8], Wrong> {
        let frame = self
            .frame
            .as_mut()
            .ok_or("its parts are in the wrong order")?;
        let count = usize::from(byte(part, 0)?);
        let mut planes = Vec::with_capacity(count);
        for index in 0..count {
            let (id, tables) = (byte(part, 1 + index * 2)?, byte(part, 2 + index * 2)?);
            let plane = frame.planes.iter().position(|plane| plane.id == id);
            let plane = plane.ok_or("it speaks of a plane it doesn't have")?;
            planes.push(scan::Use {
                plane,
                coarse: self.coarse[usize::from(tables >> 4 & 3)].as_ref(),
                fine: self.fine[usize::from(tables & 3)].as_ref(),
            });
        }
        let after = 1 + count * 2;
        let (first, last) = (byte(part, after)?, byte(part, after + 1)?);
        let depth = byte(part, after + 2)?;
        let (first, last, known, shift) = if frame.progressive {
            (first, last, depth >> 4, depth & 15)
        } else {
            (0, 63, 0, 0)
        };
        if first > last || last > 63 || shift > 13 || planes.is_empty() {
            return Err("one of its passes makes no sense".into());
        }
        Scan {
            planes,
            first: usize::from(first),
            last: usize::from(last),
            known: known != 0,
            shift: u32::from(shift),
            restart: self.restart,
        }
        .read(frame, file)
    }
}

#[cfg(test)]
mod tests;
