/*!
    Writes a picture as a JPEG file. A window full of photos is far too large as a PNG, and a page
    has to load it. Colors are kept at half the size of the brightness, as cameras do.

    The numbers in the tables are the examples from the JPEG standard, ITU-T T.81, Annex K.
*/

use std::f32::consts::{FRAC_1_SQRT_2, PI};

const SIDE: usize = 8;
const VALUES: usize = SIDE * SIDE;
type Block = [f32; VALUES];

/// The order in which the values of a block are written, from coarse to fine.
#[rustfmt::skip]
const ZIGZAG: [usize; VALUES] = [
     0,  1,  8, 16,  9,  2,  3, 10, 17, 24, 32, 25, 18, 11,  4,  5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13,  6,  7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// How coarse each value of a block may become, for brightness and for color.
#[rustfmt::skip]
const COARSE_LIGHT: [f32; VALUES] = [
    16.0, 11.0, 10.0, 16.0,  24.0,  40.0,  51.0,  61.0,
    12.0, 12.0, 14.0, 19.0,  26.0,  58.0,  60.0,  55.0,
    14.0, 13.0, 16.0, 24.0,  40.0,  57.0,  69.0,  56.0,
    14.0, 17.0, 22.0, 29.0,  51.0,  87.0,  80.0,  62.0,
    18.0, 22.0, 37.0, 56.0,  68.0, 109.0, 103.0,  77.0,
    24.0, 35.0, 55.0, 64.0,  81.0, 104.0, 113.0,  92.0,
    49.0, 64.0, 78.0, 87.0, 103.0, 121.0, 120.0, 101.0,
    72.0, 92.0, 95.0, 98.0, 112.0, 100.0, 103.0,  99.0,
];
#[rustfmt::skip]
const COARSE_COLOR: [f32; VALUES] = [
    17.0, 18.0, 24.0, 47.0, 99.0, 99.0, 99.0, 99.0,
    18.0, 21.0, 26.0, 66.0, 99.0, 99.0, 99.0, 99.0,
    24.0, 26.0, 56.0, 99.0, 99.0, 99.0, 99.0, 99.0,
    47.0, 66.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0,
    99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0,
    99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0,
    99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0,
    99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0, 99.0,
];
/// Makes the tables above finer. This much matches a quality of about 85 in other programs.
const FINER: f32 = 0.3;

/// How many codes there are of each length, from 1 to 16 bits, and what they stand for.
struct Codes {
    lengths: [u8; 16],
    symbols: &'static [u8],
}

const FIRST: Codes = Codes {
    lengths: [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    symbols: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};
#[rustfmt::skip]
const REST: Codes = Codes {
    lengths: [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
    symbols: &[
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
        0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52,
        0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25,
        0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45,
        0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83,
        0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
        0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6,
        0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3,
        0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8,
        0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
};
/// Stands for sixteen zeros, and for nothing but zeros up to the end of the block.
const SIXTEEN_ZEROS: u8 = 0xf0;
const END: u8 = 0;

impl Codes {
    /// The bits and their number for every symbol.
    fn table(&self) -> [(u16, u8); 256] {
        let mut table = [(0, 0); 256];
        let mut symbols = self.symbols.iter();
        let mut code = 0;
        for (length, count) in (1..).zip(self.lengths) {
            for symbol in symbols.by_ref().take(count.into()) {
                table[usize::from(*symbol)] = (code, length);
                code += 1;
            }
            code <<= 1;
        }
        table
    }
}

/// Rows of red, green, blue and opacity bytes. The opacity is left out.
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [u8],
}

/// The bytes of a JPEG file, or nothing if the format can't hold a picture of this size.
pub fn write(picture: &Picture) -> Option<Vec<u8>> {
    let (width, height) = (
        u16::try_from(picture.width).ok()?,
        u16::try_from(picture.height).ok()?,
    );
    if width == 0 || height == 0 || picture.pixels.len() < picture.width * picture.height * 4 {
        return None;
    }
    let coarse = [COARSE_LIGHT, COARSE_COLOR].map(finer);
    let mut file = vec![0xff, 0xd8];
    for (number, table) in (0..).zip(&coarse) {
        let mut body = vec![number];
        body.extend(ZIGZAG.map(|place| table[place] as u8));
        section(&mut file, 0xdb, &body);
    }
    let [high, low] = height.to_be_bytes();
    let [wide, narrow] = width.to_be_bytes();
    // Three parts. The first one has two blocks across and down for each one of the others.
    let frame = [
        8, high, low, wide, narrow, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1,
    ];
    section(&mut file, 0xc0, &frame);
    for (kind, codes) in [(0x00, &FIRST), (0x10, &REST)] {
        let mut body = vec![kind];
        body.extend(codes.lengths);
        body.extend(codes.symbols);
        section(&mut file, 0xc4, &body);
    }
    section(&mut file, 0xda, &[3, 1, 0, 2, 0, 3, 0, 0, 63, 0]);
    let mut writer = Writer::new(file);
    let waves = waves();
    for top in (0..picture.height).step_by(SIDE * 2) {
        for left in (0..picture.width).step_by(SIDE * 2) {
            for (part, block, table) in blocks(picture, left, top) {
                writer.block(part, &frequencies(&block, &waves), &coarse[table]);
            }
        }
    }
    Some(writer.end())
}

fn finer(table: [f32; VALUES]) -> [f32; VALUES] {
    table.map(|value| (value * FINER).round().max(1.0))
}

fn section(file: &mut Vec<u8>, kind: u8, body: &[u8]) {
    let length = (body.len() + 2) as u16;
    file.extend([0xff, kind]);
    file.extend(length.to_be_bytes());
    file.extend(body);
}

/// Four blocks of brightness and two of color for a square of 16 pixels, each with its table.
fn blocks(picture: &Picture, left: usize, top: usize) -> [(usize, Block, usize); 6] {
    let mut light = [[0.0; VALUES]; 4];
    let (mut blue, mut red) = ([0.0; VALUES], [0.0; VALUES]);
    for down in 0..SIDE * 2 {
        for across in 0..SIDE * 2 {
            // Past the edge, the last pixel goes on.
            let x = (left + across).min(picture.width - 1);
            let y = (top + down).min(picture.height - 1);
            let start = (y * picture.width + x) * 4;
            let [r, g, b] = [0, 1, 2].map(|part| f32::from(picture.pixels[start + part]));
            let bright = 0.299 * r + 0.587 * g + 0.114 * b;
            let quarter = down / SIDE * 2 + across / SIDE;
            light[quarter][down % SIDE * SIDE + across % SIDE] = bright - 128.0;
            let place = down / 2 * SIDE + across / 2;
            blue[place] += 0.564 * (b - bright) / 4.0;
            red[place] += 0.713 * (r - bright) / 4.0;
        }
    }
    let [a, b, c, d] = light;
    [
        (0, a, 0),
        (0, b, 0),
        (0, c, 0),
        (0, d, 0),
        (1, blue, 1),
        (2, red, 1),
    ]
}

/// Each row is a wave, from a flat one to the finest that fits in eight pixels.
fn waves() -> [[f32; SIDE]; SIDE] {
    std::array::from_fn(|wave| {
        let height = if wave == 0 { FRAC_1_SQRT_2 } else { 1.0 } / 2.0;
        std::array::from_fn(|at| {
            let turn = (2 * at + 1) as f32 * wave as f32 * PI / (2 * SIDE) as f32;
            height * turn.cos()
        })
    })
}

/// How much of every wave is in a block: first across, then down.
fn frequencies(block: &Block, waves: &[[f32; SIDE]; SIDE]) -> Block {
    let across: Block = std::array::from_fn(|place| {
        let (row, wave) = (place / SIDE, place % SIDE);
        (0..SIDE)
            .map(|x| block[row * SIDE + x] * waves[wave][x])
            .sum()
    });
    std::array::from_fn(|place| {
        let (wave, column) = (place / SIDE, place % SIDE);
        (0..SIDE)
            .map(|y| across[y * SIDE + column] * waves[wave][y])
            .sum()
    })
}

struct Writer {
    file: Vec<u8>,
    /// Bits that don't fill a byte yet, and their number.
    waiting: u32,
    held: u32,
    /// The first value of the last block of each part. The next one is written as the change.
    before: [i32; 3],
    first: [(u16, u8); 256],
    rest: [(u16, u8); 256],
}

impl Writer {
    fn new(file: Vec<u8>) -> Self {
        Self {
            file,
            waiting: 0,
            held: 0,
            before: [0; 3],
            first: FIRST.table(),
            rest: REST.table(),
        }
    }

    fn block(&mut self, part: usize, block: &Block, coarse: &Block) {
        let values = ZIGZAG.map(|place| (block[place] / coarse[place]).round() as i32);
        let change = values[0] - self.before[part];
        self.before[part] = values[0];
        let size = size_of(change);
        self.code(self.first[usize::from(size)]);
        self.number(change, size);
        let mut zeros = 0;
        for value in &values[1..] {
            if *value == 0 {
                zeros += 1;
                continue;
            }
            while zeros > 15 {
                self.code(self.rest[usize::from(SIXTEEN_ZEROS)]);
                zeros -= 16;
            }
            let size = size_of(*value);
            self.code(self.rest[usize::from(zeros << 4 | size)]);
            self.number(*value, size);
            zeros = 0;
        }
        if zeros > 0 {
            self.code(self.rest[usize::from(END)]);
        }
    }

    fn code(&mut self, (bits, length): (u16, u8)) {
        self.bits(bits.into(), length.into());
    }

    /// Negative numbers are written as one less, so that they start with a zero.
    fn number(&mut self, value: i32, size: u8) {
        let bits = if value < 0 { value - 1 } else { value };
        self.bits(bits as u32 & ((1 << size) - 1), size.into());
    }

    fn bits(&mut self, bits: u32, length: u32) {
        self.waiting = self.waiting << length | bits;
        self.held += length;
        while self.held >= 8 {
            self.held -= 8;
            let byte = (self.waiting >> self.held) as u8;
            self.file.push(byte);
            if byte == 0xff {
                // Otherwise it would look like the start of a section.
                self.file.push(0);
            }
        }
        self.waiting &= (1 << self.held) - 1;
    }

    fn end(mut self) -> Vec<u8> {
        self.bits(0x7f, 7);
        self.file.extend([0xff, 0xd9]);
        self.file
    }
}

/// How many bits a number takes.
fn size_of(value: i32) -> u8 {
    (32 - value.unsigned_abs().leading_zeros()) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 50;
    const HEIGHT: usize = 35;

    /// Colors that run into each other, in a picture whose sides don't fit whole blocks.
    fn pixels() -> Vec<u8> {
        (0..WIDTH * HEIGHT)
            .flat_map(|at| {
                let (x, y) = (at % WIDTH, at / WIDTH);
                [(x * 5) as u8, (y * 7) as u8, 200 - (x * 3) as u8, 255]
            })
            .collect()
    }

    #[test]
    fn kroma_reads_what_it_wrote() -> real_kroma::Result {
        let pixels = pixels();
        let file = write(&Picture {
            width: WIDTH,
            height: HEIGHT,
            pixels: &pixels,
        });
        let image = real_kroma::jpeg(&file.ok_or("a picture of this size fits")?)?;
        assert_eq!(
            (image.width(), image.height()),
            (WIDTH as u32, HEIGHT as u32)
        );
        let differences = image
            .pixels()
            .iter()
            .zip(&pixels)
            .map(|(read, written)| read.abs_diff(*written));
        assert!(differences.max() < Some(24));
        Ok(())
    }

    #[test]
    fn a_picture_without_pixels_is_refused() {
        for (width, height) in [(0, 0), (4, 0), (1, 1), (70_000, 1)] {
            let picture = Picture {
                width,
                height,
                pixels: &[],
            };
            assert!(write(&picture).is_none());
        }
    }
}
