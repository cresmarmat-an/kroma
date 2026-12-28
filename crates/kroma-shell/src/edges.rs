//! The edges of a window without the system's frame, which the user can still take to resize it.

use kroma_core::geometry::{Point, Size};
use winit::window::ResizeDirection;

/// How close to the edge the mouse has to be, in logical pixels.
const REACH: f32 = 5.0;
/// Near a corner, this much of both edges resizes both ways.
const CORNER: f32 = 14.0;

/// Which way the window grows if it is taken here, or nothing away from its edges.
pub(crate) fn direction_at(at: Point, window: Size) -> Option<ResizeDirection> {
    let (left, top) = (at.x, at.y);
    let (right, bottom) = (window.width - at.x, window.height - at.y);
    if left.min(top).min(right).min(bottom) > REACH {
        return None;
    }
    Some(
        match (top < CORNER, bottom < CORNER, left < CORNER, right < CORNER) {
            (true, _, true, _) => ResizeDirection::NorthWest,
            (true, _, _, true) => ResizeDirection::NorthEast,
            (_, true, true, _) => ResizeDirection::SouthWest,
            (_, true, _, true) => ResizeDirection::SouthEast,
            (true, ..) => ResizeDirection::North,
            (_, true, ..) => ResizeDirection::South,
            (_, _, true, _) => ResizeDirection::West,
            _ => ResizeDirection::East,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_and_corners_resize_and_the_inside_does_not() {
        let window = Size::new(400.0, 300.0);
        let at = |x, y| direction_at(Point::new(x, y), window);
        assert_eq!(at(200.0, 150.0), None);
        assert_eq!(
            at(200.0, 10.0),
            None,
            "the title bar still moves the window"
        );
        assert_eq!(at(200.0, 1.0), Some(ResizeDirection::North));
        assert_eq!(at(200.0, 299.0), Some(ResizeDirection::South));
        assert_eq!(at(1.0, 150.0), Some(ResizeDirection::West));
        assert_eq!(at(399.0, 150.0), Some(ResizeDirection::East));
        assert_eq!(at(2.0, 10.0), Some(ResizeDirection::NorthWest));
        assert_eq!(at(395.0, 2.0), Some(ResizeDirection::NorthEast));
        assert_eq!(at(10.0, 297.0), Some(ResizeDirection::SouthWest));
        assert_eq!(at(397.0, 290.0), Some(ResizeDirection::SouthEast));
    }
}
