//! From logical pixels to physical ones.

use kroma_core::geometry::{Area, Point};
use kroma_core::transform::Transform;

/**
    Where a drawing goes on the screen. Moving and resizing happen here, so an upright drawing
    lands on exact pixels. Turning is left to the GPU.
*/
#[derive(Clone, Copy)]
pub(crate) struct Space {
    /// Physical pixels in one pixel of the drawing.
    pub zoom: f32,
    shift: Point,
    /// What is left to do on the GPU.
    turn: Transform,
}

impl Space {
    pub fn new(transform: &Transform, scale: f32) -> Self {
        let offset = Point::new(transform.offset.x * scale, transform.offset.y * scale);
        let still = Point::default();
        let turned = transform.is_turned();
        let (shift, rest) = if turned {
            (still, offset)
        } else {
            (offset, still)
        };
        Self {
            zoom: transform.scale * scale,
            shift,
            turn: Transform {
                scale: 1.0,
                offset: rest,
                ..*transform
            },
        }
    }

    pub fn is_turned(&self) -> bool {
        self.turn.is_turned()
    }

    /// The turn as the shader wants it: cosine, sine, and how far to move afterwards.
    pub fn numbers(&self) -> [f32; 4] {
        let Transform {
            cos, sin, offset, ..
        } = self.turn;
        [cos, sin, offset.x, offset.y]
    }

    pub fn point(&self, point: Point) -> Point {
        Point::new(
            point.x * self.zoom + self.shift.x,
            point.y * self.zoom + self.shift.y,
        )
    }

    pub fn area(&self, area: Area) -> Area {
        let corner = self.point(Point::new(area.x, area.y));
        Area::new(
            corner.x,
            corner.y,
            area.width * self.zoom,
            area.height * self.zoom,
        )
    }

    /// The upright part of the screen that a placed area lies in.
    pub fn on_screen(&self, area: Area) -> Area {
        self.turn.bounds(area)
    }

    /// The part of the drawing that ends up in an upright part of the screen.
    pub fn before_turning(&self, area: Area) -> Area {
        self.turn.undo_bounds(area)
    }
}
