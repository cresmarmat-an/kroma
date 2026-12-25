//! The bits of a pass, and the codes they form. Common numbers have short codes.

use super::Wrong;

/// Reads single bits, the highest one of each byte first.
pub(super) struct Bits<'a> {
    file: &'a [u8],
    next: usize,
    /// Bits that were taken from the file and not used yet, at the lower end.
    waiting: u32,
    count: u32,
}

impl<'a> Bits<'a> {
    pub fn new(file: &'a [u8]) -> Self {
        Self {
            file,
            next: 0,
            waiting: 0,
            count: 0,
        }
    }

    fn fill(&mut self) {
        while self.count <= 24 {
            // After the last byte, or before a marker, there are only zeros.
            let byte = match self.file[self.next..] {
                [0xff, 0, ..] => {
                    self.next += 2;
                    0xff
                }
                [0xff, ..] | [] => 0,
                [byte, ..] => {
                    self.next += 1;
                    byte
                }
            };
            self.waiting = self.waiting << 8 | u32::from(byte);
            self.count += 8;
        }
    }

    /// The next bits as a number. At most 16 at once.
    pub fn take(&mut self, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        self.fill();
        self.count -= count;
        self.waiting >> self.count & ((1 << count) - 1)
    }

    pub fn is_set(&mut self) -> bool {
        self.take(1) == 1
    }

    /// The next bits as a number that can be negative. The smaller half of them are.
    pub fn signed(&mut self, count: u32) -> i32 {
        let number = self.take(count) as i32;
        if count > 0 && number < 1 << (count - 1) {
            number - (1 << count) + 1
        } else {
            number
        }
    }

    /// The number behind the next code.
    pub fn code(&mut self, codes: &Codes) -> Result<u8, Wrong> {
        self.fill();
        let ahead = (self.waiting >> (self.count - 16) & 0xffff) as i32;
        for (index, level) in codes.levels.iter().enumerate() {
            let length = index as u32 + 1;
            let code = ahead >> (16 - length);
            if code < level.end {
                self.count -= length;
                let place = (code - level.start) as usize + level.first;
                return Ok(codes.values[place]);
            }
        }
        Err("one of its codes means nothing".into())
    }

    /// Goes on after the next marker, which the passes have between them and at some places inside.
    pub fn skip_marker(&mut self) {
        let is_marker = |pair: &[u8]| pair[0] == 0xff && (0xd0..=0xd7).contains(&pair[1]);
        let rest = &self.file[self.next.min(self.file.len())..];
        if let Some(far) = rest.windows(2).position(is_marker) {
            self.next += far + 2;
        }
        (self.waiting, self.count) = (0, 0);
    }

    /// The file from the marker that ends the pass.
    pub fn rest(self) -> &'a [u8] {
        let rest = &self.file[self.next.min(self.file.len())..];
        let ends = |pair: &[u8]| pair[0] == 0xff && !matches!(pair[1], 0 | 0xd0..=0xd7);
        match rest.windows(2).position(ends) {
            Some(end) => &rest[end..],
            None => &[],
        }
    }
}

/// Codes of up to 16 bits, and the numbers they stand for.
pub(super) struct Codes {
    levels: [Level; 16],
    values: Vec<u8>,
}

/// The codes of one length. They follow each other.
#[derive(Clone, Copy, Default)]
struct Level {
    start: i32,
    end: i32,
    /// Where the numbers for them begin.
    first: usize,
}

impl Codes {
    pub fn new(counts: &[u8; 16], values: &[u8]) -> Result<Self, Wrong> {
        let mut levels = [Level::default(); 16];
        let (mut code, mut first) = (0, 0);
        for (index, (level, count)) in levels.iter_mut().zip(counts).enumerate() {
            let end = code + i32::from(*count);
            if end > 2 << index {
                return Err("it has more codes than fit".into());
            }
            *level = Level {
                start: code,
                end,
                first,
            };
            first += usize::from(*count);
            code = end * 2;
        }
        Ok(Self {
            levels,
            values: values.to_vec(),
        })
    }
}
