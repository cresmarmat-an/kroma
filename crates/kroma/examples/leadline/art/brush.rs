//! Small tools that every picture is made with.

use kroma::{Area, Color, Fill, Path, Point};

/// Numbers that look thrown but are the same every time, so a picture never changes by itself.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(2_654_435_769) | 1)
    }

    /// From 0 to 1.
    pub fn share(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

pub fn at(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// A shape with every corner rounded by its own radius, inward corners too.
pub fn rounded(corners: &[(f32, f32, f32)]) -> Path {
    const PULL: f32 = 0.36;
    let count = corners.len();
    let mut path = Path::new();
    for index in 0..count {
        let (x, y, radius) = corners[index];
        let toward = |other: (f32, f32, f32), far: f32| {
            let length = (other.0 - x).hypot(other.1 - y).max(0.001);
            at(
                x + (other.0 - x) / length * far,
                y + (other.1 - y) / length * far,
            )
        };
        let before = corners[(index + count - 1) % count];
        let after = corners[(index + 1) % count];
        let start = toward(before, radius);
        path = if index == 0 {
            path.move_to(start)
        } else {
            path.line_to(start)
        };
        path = path.curve_to(
            toward(before, radius * PULL),
            toward(after, radius * PULL),
            toward(after, radius),
        );
    }
    path.close()
}

/// A soft round light or shade.
pub fn soft(color: Color) -> Fill {
    Fill::outward([
        (0.0, color),
        (0.35, color.alpha(color.opacity * 0.62)),
        (0.7, color.alpha(color.opacity * 0.18)),
        (1.0, color.alpha(0.0)),
    ])
}

pub fn around(middle: Point, width: f32, height: f32) -> Area {
    Area::new(
        middle.x - width / 2.0,
        middle.y - height / 2.0,
        width,
        height,
    )
}
