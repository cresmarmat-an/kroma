//! Cuts large masks into squares, because most of them are nearly empty or nearly full.

use super::Mask;

/// What one part of a mask looks like.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Look {
    /// Every pixel is covered, so nothing has to be kept.
    Full,
    /// It has an edge in it.
    Mixed,
}

/// A part of a mask in which something shows, in pixels from its top left corner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Piece {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub look: Look,
}

pub(super) const SIDE: u32 = 64;
/// Cutting a mask up to this large would cost more than it saves.
pub(super) const SMALL: u32 = SIDE * SIDE * 3;
const COVERED: u8 = 255;

/// Makes a full piece longer by a full one right behind it, and says if that was possible.
pub(super) fn join(last: &mut Piece, next: &Piece) -> bool {
    let is_behind = last.top == next.top && last.left + last.width == next.left;
    let is_full = last.look == Look::Full && next.look == Look::Full;
    if is_behind && is_full {
        last.width += next.width;
    }
    is_behind && is_full
}

impl Mask {
    /// The mask in one piece.
    pub fn whole(&self) -> Vec<Piece> {
        vec![Piece {
            left: 0,
            top: 0,
            width: self.width,
            height: self.height,
            look: Look::Mixed,
        }]
    }

    /// The parts in which something shows. Full squares next to each other become one piece.
    pub fn pieces(&self) -> Vec<Piece> {
        if self.width * self.height <= SMALL {
            return self.whole();
        }
        let mut pieces: Vec<Piece> = Vec::new();
        for top in (0..self.height).step_by(SIDE as usize) {
            let height = SIDE.min(self.height - top);
            for left in (0..self.width).step_by(SIDE as usize) {
                let width = SIDE.min(self.width - left);
                let Some(look) = self.look_at(left, top, width, height) else {
                    continue;
                };
                let piece = Piece {
                    left,
                    top,
                    width,
                    height,
                    look,
                };
                if !pieces.last_mut().is_some_and(|last| join(last, &piece)) {
                    pieces.push(piece);
                }
            }
        }
        pieces
    }

    /// The pixels of a piece, row by row.
    pub fn cut_out(&self, piece: &Piece) -> Vec<u8> {
        let mut pixels = Vec::with_capacity((piece.width * piece.height) as usize);
        for row in self.rows(piece.left, piece.top, piece.width, piece.height) {
            pixels.extend_from_slice(row);
        }
        pixels
    }

    fn look_at(&self, left: u32, top: u32, width: u32, height: u32) -> Option<Look> {
        let is_all = |byte: u8| {
            let mut rows = self.rows(left, top, width, height);
            rows.all(|row| row.iter().all(|pixel| *pixel == byte))
        };
        if is_all(0) {
            None
        } else if is_all(COVERED) {
            Some(Look::Full)
        } else {
            Some(Look::Mixed)
        }
    }

    fn rows(&self, left: u32, top: u32, width: u32, height: u32) -> impl Iterator<Item = &[u8]> {
        (top..top + height).map(move |row| {
            let start = (row * self.width + left) as usize;
            &self.pixels[start..start + width as usize]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mask of three squares by two, of which `covered` says how much each pixel is covered.
    fn mask(covered: impl Fn(u32, u32) -> u8) -> Mask {
        let (width, height) = (SIDE * 3, SIDE * 2);
        let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        Mask {
            width,
            height,
            pixels: places.map(|(x, y)| covered(x, y)).collect(),
        }
    }

    #[test]
    fn empty_squares_go_and_full_ones_are_joined() {
        let mask = mask(|x, y| match (x / SIDE, y / SIDE) {
            (0 | 1, 0) => COVERED,
            (2, 1) => 9,
            _ => 0,
        });
        let full = Piece {
            left: 0,
            top: 0,
            width: SIDE * 2,
            height: SIDE,
            look: Look::Full,
        };
        let mixed = Piece {
            left: SIDE * 2,
            top: SIDE,
            width: SIDE,
            height: SIDE,
            look: Look::Mixed,
        };
        assert_eq!(mask.pieces(), [full, mixed]);
        assert!(mask.cut_out(&mixed).iter().all(|pixel| *pixel == 9));
    }

    #[test]
    fn small_masks_stay_whole() {
        let small = Mask {
            width: 20,
            height: 10,
            pixels: vec![0; 200],
        };
        assert_eq!(small.pieces(), small.whole());
    }
}
