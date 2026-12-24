//! Finds room for small pictures in a big one.

/// A row of pictures that are about equally tall.
#[derive(Clone, Copy, Debug)]
struct Shelf {
    top: u32,
    height: u32,
    used: u32,
}

/// Fills a square with shelves, from the top down.
#[derive(Debug)]
pub(crate) struct Packer {
    side: u32,
    shelves: Vec<Shelf>,
}

/// New shelves are a multiple of this tall, so letters of nearly the same height share one.
const HEIGHT_STEP: u32 = 4;

impl Packer {
    pub fn new(side: u32) -> Self {
        Self {
            side,
            shelves: Vec::new(),
        }
    }

    /// The left and top of a free spot, or nothing when the square is full.
    pub fn place(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if width > self.side || height > self.side {
            return None;
        }
        let side = self.side;
        let fits = |shelf: &&mut Shelf| shelf.height >= height && shelf.used + width <= side;
        let best = self
            .shelves
            .iter_mut()
            .filter(fits)
            .min_by_key(|shelf| shelf.height);
        // A tall shelf would waste most of its height on a small picture.
        if let Some(shelf) = best.filter(|shelf| shelf.height <= height + height / 2 + HEIGHT_STEP)
        {
            let spot = (shelf.used, shelf.top);
            shelf.used += width;
            return Some(spot);
        }
        let top = self
            .shelves
            .last()
            .map_or(0, |shelf| shelf.top + shelf.height);
        let free = side - top;
        if height > free {
            return self.squeeze(width, height);
        }
        let shelf_height = height.next_multiple_of(HEIGHT_STEP).min(free);
        self.shelves.push(Shelf {
            top,
            height: shelf_height,
            used: width,
        });
        Some((0, top))
    }

    /// Takes any shelf with room once no new one fits.
    fn squeeze(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        let side = self.side;
        let shelf = self
            .shelves
            .iter_mut()
            .find(|shelf| shelf.height >= height && shelf.used + width <= side)?;
        let spot = (shelf.used, shelf.top);
        shelf.used += width;
        Some(spot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_overlaps_and_nothing_sticks_out() {
        const SIDE: u32 = 256;
        let mut packer = Packer::new(SIDE);
        let mut taken = vec![false; (SIDE * SIDE) as usize];
        let sizes = (0_u32..).map(|step| (5 + step * 7 % 23, 6 + step * 11 % 19));
        let mut placed = 0;
        for (width, height) in sizes {
            let Some((left, top)) = packer.place(width, height) else {
                break;
            };
            assert!(left + width <= SIDE && top + height <= SIDE);
            for y in top..top + height {
                for x in left..left + width {
                    let pixel = &mut taken[(y * SIDE + x) as usize];
                    assert!(!*pixel, "{x},{y} was already taken");
                    *pixel = true;
                }
            }
            placed += 1;
        }
        let share = taken.iter().filter(|&&pixel| pixel).count() as f32 / taken.len() as f32;
        assert!(
            placed > 100 && share > 0.7,
            "{placed} pictures filled only {share}"
        );
    }

    #[test]
    fn too_large_is_refused() {
        assert_eq!(Packer::new(16).place(17, 4), None);
        assert_eq!(Packer::new(16).place(4, 17), None);
        assert_eq!(Packer::new(16).place(16, 16), Some((0, 0)));
    }
}
