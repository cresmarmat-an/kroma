//! Covers the inside of a path.

use kroma_core::geometry::Point;
use kroma_core::path::Outline;

use super::byte;

/**
    How much of each pixel is inside. Every line adds, to each row it crosses, the area between
    itself and the right edge: positive on its way down, negative on its way up. Summed up from
    left to right, that is how often the path runs around a pixel, with exact shares at the edges.
*/
pub(super) fn cover(outline: &Outline, even_odd: bool, width: usize, height: usize) -> Vec<u8> {
    let turns = vec![0.0; height];
    cover_lines(outline.closed_lines(), &turns, even_odd, width, height)
}

/// The same for any lines. `turns` says how often the path runs around the left end of each row.
pub(super) fn cover_lines(
    lines: impl Iterator<Item = (Point, Point)>,
    turns: &[f32],
    even_odd: bool,
    width: usize,
    height: usize,
) -> Vec<u8> {
    let mut rows = Rows {
        // One more on each row, for what a line leaves to the pixel on its right.
        changes: vec![0.0; (width + 1) * height],
        width,
        height,
    };
    for (from, to) in lines {
        rows.add(from, to);
    }
    let mut pixels = Vec::with_capacity(width * height);
    for (row, turns) in rows.changes.chunks_exact(width + 1).zip(turns) {
        let mut turns = *turns;
        pixels.extend(row[..width].iter().map(|change| {
            turns += change;
            byte(share(turns, even_odd))
        }));
    }
    pixels
}

/// How much of a pixel is covered that the path runs around so often.
pub(super) fn share(turns: f32, even_odd: bool) -> f32 {
    if even_odd {
        let rest = turns.abs() % 2.0;
        rest.min(2.0 - rest)
    } else {
        turns.abs().min(1.0)
    }
}

struct Rows {
    changes: Vec<f32>,
    width: usize,
    height: usize,
}

impl Rows {
    fn add(&mut self, from: Point, to: Point) {
        let (direction, top, bottom) = if from.y < to.y {
            (1.0, from, to)
        } else {
            (-1.0, to, from)
        };
        let (start, end) = (top.y.max(0.0), bottom.y.min(self.height as f32));
        if start >= end {
            return;
        }
        let slope = (bottom.x - top.x) / (bottom.y - top.y);
        let x_at = |y: f32| top.x + (y - top.y) * slope;
        for row in start as usize..(end.ceil() as usize).min(self.height) {
            let (high, low) = (start.max(row as f32), end.min(row as f32 + 1.0));
            // What lies left of the mask counts as lying on its edge, and the same on the right.
            let within = |x: f32| x.clamp(0.0, self.width as f32);
            let (a, b) = (within(x_at(high)), within(x_at(low)));
            self.add_in_row(row, a.min(b), a.max(b), (low - high) * direction);
        }
    }

    /// Adds the piece of a line that lies in one row, from `left` to `right`.
    fn add_in_row(&mut self, row: usize, left: f32, right: f32, amount: f32) {
        let start = row * (self.width + 1);
        let cells = &mut self.changes[start..start + self.width + 1];
        let first = (left as usize).min(self.width);
        let last = ((right.ceil() as usize).max(first + 1) - 1).min(self.width);
        let run = right - left;
        for column in first..=last {
            let (from, to) = (left.max(column as f32), right.min(column as f32 + 1.0));
            let share = if run > 0.0 {
                amount * (to - from) / run
            } else {
                amount
            };
            // The middle of the piece says how much of this pixel lies to its right.
            let to_the_right = column as f32 + 1.0 - (from + to) / 2.0;
            cells[column] += share * to_the_right;
            if let Some(next) = cells.get_mut(column + 1) {
                *next += share * (1.0 - to_the_right);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::path::Path;

    fn polygon(points: &[(f32, f32)]) -> Path {
        let points: Vec<Point> = points.iter().copied().map(Point::from).collect();
        Path::polygon(&points)
    }

    fn total(pixels: &[u8]) -> f32 {
        pixels.iter().map(|&pixel| f32::from(pixel) / 255.0).sum()
    }

    #[test]
    fn half_covered_pixels_are_half_dark() {
        let square = polygon(&[(0.5, 0.0), (2.5, 0.0), (2.5, 1.5), (0.5, 1.5)]);
        let pixels = cover(&square.outline(1.0), false, 3, 2);
        assert_eq!(pixels, [128, 255, 128, 64, 128, 64]);
    }

    #[test]
    fn the_covered_area_is_right_for_slopes_and_curves() {
        let triangle = polygon(&[(1.0, 1.0), (18.3, 4.2), (6.1, 17.9)]);
        let exact = ((18.3 - 1.0) * (17.9 - 1.0) - (6.1 - 1.0) * (4.2 - 1.0)) / 2.0;
        let covered = total(&cover(&triangle.outline(1.0), false, 20, 20));
        assert!(
            (covered - exact).abs() < 0.2,
            "{covered} instead of {exact}"
        );

        let circle = Path::circle((10.0, 10.0), 8.0);
        let covered = total(&cover(&circle.outline(1.0), false, 20, 20));
        assert!(
            (covered - 64.0 * std::f32::consts::PI).abs() < 1.5,
            "{covered}"
        );
    }

    #[test]
    fn what_starts_outside_still_covers_the_inside() {
        let wide = polygon(&[(-50.0, -50.0), (50.0, -50.0), (50.0, 50.0), (-50.0, 50.0)]);
        assert_eq!(cover(&wide.outline(1.0), false, 2, 2), [255; 4]);
        let beside = polygon(&[(5.0, 0.0), (9.0, 0.0), (9.0, 2.0)]);
        assert_eq!(cover(&beside.outline(1.0), false, 2, 2), [0; 4]);
    }

    #[test]
    fn both_ways_of_making_holes_work() {
        let inner = Path::circle((5.0, 5.0), 2.0);
        let outer = Path::circle((5.0, 5.0), 5.0);
        let middle =
            |path: &Path| cover(&path.outline(1.0), path.is_even_odd(), 10, 10)[5 * 10 + 5];
        assert_eq!(middle(&outer.clone().and(&inner)), 255);
        assert_eq!(middle(&outer.clone().and(&inner).even_odd()), 0);
        assert_eq!(middle(&outer.hole(&inner)), 0);
    }
}
