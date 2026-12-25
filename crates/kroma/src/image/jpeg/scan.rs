//! One pass over a photo. A plain photo has one for everything. The others begin with a few coarse
//! coefficients, and later passes add finer ones and more digits.

use super::bits::{Bits, Codes};
use super::{BLOCK, Frame, Wrong, ZIGZAG};

/// A plane that a pass has coefficients for, and the codes they are written in.
pub(super) struct Use<'a> {
    pub plane: usize,
    pub coarse: Option<&'a Codes>,
    pub fine: Option<&'a Codes>,
}

pub(super) struct Scan<'a> {
    pub planes: Vec<Use<'a>>,
    /// Which coefficients it has, counted from coarse to fine.
    pub first: usize,
    pub last: usize,
    /// Whether it adds a digit to coefficients that came before.
    pub known: bool,
    /// How many digits still follow.
    pub shift: u32,
    pub restart: usize,
}

/// What goes on from block to block.
#[derive(Default)]
struct Memory {
    /// The coarsest coefficient of the block before, for each plane.
    before: [i32; 4],
    /// How many blocks have nothing more to come.
    empty: u32,
}

const NO_CODES: &str = "it lacks the codes for one of its passes";

impl Scan<'_> {
    pub fn read<'a>(&self, frame: &mut Frame, file: &'a [u8]) -> Result<&'a [u8], Wrong> {
        let mut bits = Bits::new(file);
        let mut memory = Memory::default();
        let (columns, rows) = self.units(frame);
        for unit in 0..columns * rows {
            if self.restart > 0 && unit > 0 && unit % self.restart == 0 {
                bits.skip_marker();
                memory = Memory::default();
            }
            let (column, row) = (unit % columns, unit / columns);
            if let [only] = &self.planes[..] {
                let plane = &mut frame.planes[only.plane];
                let block = &mut plane.blocks[row * plane.columns + column];
                self.read_block(&mut bits, only, block, &mut memory)?;
                continue;
            }
            for used in &self.planes {
                let plane = &mut frame.planes[used.plane];
                for index in 0..plane.across * plane.down {
                    let x = column * plane.across + index % plane.across;
                    let y = row * plane.down + index / plane.across;
                    let block = &mut plane.blocks[y * plane.columns + x];
                    self.read_block(&mut bits, used, block, &mut memory)?;
                }
            }
        }
        Ok(bits.rest())
    }

    /// How many steps the pass takes each way. A pass for one plane goes block by block.
    fn units(&self, frame: &Frame) -> (usize, usize) {
        let [only] = &self.planes[..] else {
            let (width, height) = (8 * frame.across, 8 * frame.down);
            return (frame.width.div_ceil(width), frame.height.div_ceil(height));
        };
        let plane = &frame.planes[only.plane];
        let blocks = |size: usize, own: usize, most: usize| (size * own).div_ceil(8 * most);
        (
            blocks(frame.width, plane.across, frame.across),
            blocks(frame.height, plane.down, frame.down),
        )
    }

    fn read_block(
        &self,
        bits: &mut Bits,
        used: &Use,
        block: &mut [i32; BLOCK],
        memory: &mut Memory,
    ) -> Result<(), Wrong> {
        let mut index = self.first;
        if index == 0 {
            self.read_coarsest(bits, used, &mut block[0], memory)?;
            index = 1;
        }
        if index > self.last {
            return Ok(());
        }
        let codes = used.fine.ok_or(NO_CODES)?;
        if self.known {
            self.refine(bits, codes, block, index, memory)
        } else {
            self.read_fine(bits, codes, block, index, memory)
        }
    }

    /// The mean of a block, as the difference to the block before.
    fn read_coarsest(
        &self,
        bits: &mut Bits,
        used: &Use,
        coefficient: &mut i32,
        memory: &mut Memory,
    ) -> Result<(), Wrong> {
        if self.known {
            *coefficient |= i32::from(bits.is_set()) << self.shift;
            return Ok(());
        }
        let size = bits.code(used.coarse.ok_or(NO_CODES)?)?;
        if size > 15 {
            return Err("one of its numbers is too long".into());
        }
        let before = &mut memory.before[used.plane];
        *before = before.wrapping_add(bits.signed(u32::from(size)));
        *coefficient = before.wrapping_shl(self.shift);
        Ok(())
    }

    fn read_fine(
        &self,
        bits: &mut Bits,
        codes: &Codes,
        block: &mut [i32; BLOCK],
        mut index: usize,
        memory: &mut Memory,
    ) -> Result<(), Wrong> {
        if memory.empty > 0 {
            memory.empty -= 1;
            return Ok(());
        }
        while index <= self.last {
            let code = bits.code(codes)?;
            let (zeros, size) = (usize::from(code >> 4), u32::from(code & 15));
            if size == 0 {
                if zeros < 15 {
                    memory.empty = (1 << zeros) - 1 + bits.take(zeros as u32);
                    break;
                }
                index += 16;
                continue;
            }
            index += zeros;
            let place = *ZIGZAG.get(index).ok_or("one of its blocks is too long")?;
            block[place] = bits.signed(size) << self.shift;
            index += 1;
        }
        Ok(())
    }

    /// Adds one digit to the coefficients that are there, and puts in new ones between them.
    fn refine(
        &self,
        bits: &mut Bits,
        codes: &Codes,
        block: &mut [i32; BLOCK],
        mut index: usize,
        memory: &mut Memory,
    ) -> Result<(), Wrong> {
        let digit = 1 << self.shift;
        let sharpen = |bits: &mut Bits, coefficient: &mut i32| {
            if bits.is_set() && *coefficient & digit == 0 {
                *coefficient += digit * coefficient.signum();
            }
        };
        while index <= self.last && memory.empty == 0 {
            let code = bits.code(codes)?;
            let (mut zeros, size) = (code >> 4, code & 15);
            let mut new = 0;
            if size > 0 {
                new = if bits.is_set() { digit } else { -digit };
            } else if zeros < 15 {
                memory.empty = (1 << zeros) + bits.take(u32::from(zeros));
                break;
            }
            while index <= self.last {
                let coefficient = &mut block[ZIGZAG[index]];
                index += 1;
                if *coefficient != 0 {
                    sharpen(bits, coefficient);
                } else if zeros == 0 {
                    *coefficient = new;
                    break;
                } else {
                    zeros -= 1;
                }
            }
        }
        if memory.empty > 0 {
            memory.empty -= 1;
            for place in &ZIGZAG[index..=self.last] {
                if block[*place] != 0 {
                    sharpen(bits, &mut block[*place]);
                }
            }
        }
        Ok(())
    }
}
