//! Colors and gradients the way the shader reads them.

use kroma_core::color::Color;
use kroma_core::fill::{Course, Fill, Stop};
use kroma_core::geometry::Area;

use crate::space::Space;

/// Codes for how a gradient runs. The shader has the same ones.
const SOLID: f32 = 0.0;
const STRAIGHT: f32 = 1.0;
const OUTWARD: f32 = 2.0;
const AROUND: f32 = 3.0;
/// Added to the code when the colors are in the list of stops.
const LISTED: f32 = 4.0;

/// Pixels of the stop texture that one stop takes up: its color, and its place.
const PIXELS_PER_STOP: usize = 2;

/// What an instance is filled with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paint {
    /// The first color. For a listed gradient, where its stops begin and how many there are.
    pub from: [f32; 4],
    /// The last color.
    pub to: [f32; 4],
    /// The area the gradient or picture is stretched over, in physical pixels.
    pub frame: Area,
    /// How the gradient runs.
    pub course: f32,
    /// Direction, or center and reach, or start.
    pub details: [f32; 3],
}

/// The stops of every gradient in a frame that has more than two colors.
#[derive(Default)]
pub(crate) struct Gradients {
    /// Pixels for a texture that shaders can read numbers from.
    pub pixels: Vec<[f32; 4]>,
}

impl Gradients {
    pub fn clear(&mut self) {
        self.pixels.clear();
    }

    /// Prepares a fill. `area` is what it fills, which is only looked up for a gradient.
    pub fn paint(&mut self, fill: &Fill, area: impl FnOnce() -> Area, space: &Space) -> Paint {
        if let Some(color) = fill.solid() {
            return Paint::solid(color);
        }
        let (course, details) = match fill.course() {
            Course::Straight { angle } => {
                let (sin, cos) = angle.to_radians().sin_cos();
                (STRAIGHT, [cos, sin, 0.0])
            }
            Course::Outward { center, reach } => (OUTWARD, [center.x, center.y, reach]),
            Course::Around { start } => (AROUND, [start.to_radians(), 0.0, 0.0]),
        };
        // Two colors from end to end are common, and need no list.
        let (from, to, listed) = if let Some((first, last)) = fill.ends() {
            (channels(first), channels(last), 0.0)
        } else {
            let stops = fill.stops();
            let start = self.pixels.len() as f32;
            self.pixels.extend(stops.iter().flat_map(listed_stop));
            ([start, stops.len() as f32, 0.0, 0.0], [0.0; 4], LISTED)
        };
        Paint {
            from,
            to,
            frame: space.area(fill.frame().unwrap_or_else(area)),
            course: course + listed,
            details,
        }
    }
}

impl Paint {
    /// Whether it takes the full version of the GPU program.
    pub fn is_rich(&self) -> bool {
        self.course > STRAIGHT
    }

    /// Whether every pixel gets the same color.
    pub fn is_solid(&self) -> bool {
        self.course == SOLID
    }

    fn solid(color: Color) -> Self {
        Self {
            from: channels(color),
            to: channels(color),
            frame: Area::default(),
            course: SOLID,
            details: [0.0; 3],
        }
    }

    /// Makes a picture show with some opacity. `frame` is where the whole picture would be.
    pub fn picture(frame: Area, opacity: f32) -> Self {
        Self {
            from: [0.0, 0.0, 0.0, opacity],
            to: [0.0; 4],
            frame,
            course: SOLID,
            details: [0.0; 3],
        }
    }
}

fn listed_stop(stop: &Stop) -> [[f32; 4]; PIXELS_PER_STOP] {
    [channels(stop.color), [stop.at, 0.0, 0.0, 0.0]]
}

pub(crate) fn channels(color: Color) -> [f32; 4] {
    [color.red, color.green, color.blue, color.opacity]
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::color::{BLACK, WHITE};
    use kroma_core::transform::STILL;

    const AREA: Area = Area::new(1.0, 2.0, 3.0, 4.0);

    #[test]
    fn only_rich_gradients_are_listed() {
        let mut gradients = Gradients::default();
        let space = Space::new(&STILL, 2.0);
        gradients.paint(&WHITE.into(), || AREA, &space);
        let two = gradients.paint(&Fill::gradient(WHITE, BLACK, 0.0), || AREA, &space);
        assert_eq!(
            (two.course, two.frame),
            (STRAIGHT, Area::new(2.0, 4.0, 6.0, 8.0))
        );
        assert!(gradients.pixels.is_empty());

        let ring = Fill::around(90.0, [(0.0, WHITE), (0.5, BLACK), (1.0, WHITE)]);
        for start in [0.0, 6.0] {
            let paint = gradients.paint(&ring, || AREA, &space);
            assert_eq!(paint.course, AROUND + LISTED);
            assert_eq!(paint.from, [start, 3.0, 0.0, 0.0]);
        }
    }
}
