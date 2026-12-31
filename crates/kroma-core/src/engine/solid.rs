//! Finds out whether a window shows something at a point, so that clicks beside it can go to
//! whatever is behind the window.

use crate::geometry::{Area, Point};
use crate::paint::{Drawing, Primitive, Shape};

/// What is fainter than this doesn't look like something to click on.
const FAINTEST: f32 = 0.05;

/// Whether something is drawn at a point. Shadows and lines along a path don't count.
pub(super) fn covers(primitive: &Primitive, at: Point) -> bool {
    let clip = &primitive.clip;
    if !is_inside(clip.area, clip.radius, clip.transform.undo(at)) {
        return false;
    }
    let at = primitive.transform.undo(at);
    match &primitive.drawing {
        Drawing::Shape(shape) => is_visible(shape) && is_inside(shape.area, shape.radius, at),
        Drawing::Path {
            path,
            stroke: None,
            fill,
        } => fill.solid().is_none_or(|color| color.opacity > FAINTEST) && path.contains(at),
        Drawing::Text { text, origin, .. } => {
            Area::new(origin.x, origin.y, text.size.width, text.size.height).contains(at)
        }
        Drawing::Image {
            area,
            radius,
            opacity,
            ..
        } => *opacity > FAINTEST && is_inside(*area, *radius, at),
        Drawing::Cutout { path, opacity, .. } | Drawing::Shade { path, opacity, .. } => {
            *opacity > FAINTEST && path.contains(at)
        }
        Drawing::Path { .. } | Drawing::Shadow { .. } | Drawing::Capture { .. } => false,
    }
}

fn is_visible(shape: &Shape) -> bool {
    let filled = shape
        .fill
        .solid()
        .is_none_or(|color| color.opacity > FAINTEST);
    let has_edge = shape.border.width > 0.0 && shape.border.color.opacity > FAINTEST;
    shape.blur == 0.0 && (filled || has_edge)
}

/// Whether a point is in an area with round corners.
fn is_inside(area: Area, radius: f32, at: Point) -> bool {
    if !area.contains(at) {
        return false;
    }
    let radius = radius.min(area.width / 2.0).min(area.height / 2.0);
    // How far the point is into the square around the closest corner.
    let x = (area.x + radius - at.x).max(at.x - area.right() + radius);
    let y = (area.y + radius - at.y).max(at.y - area.bottom() + radius);
    x <= 0.0 || y <= 0.0 || x.hypot(y) <= radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_corners_are_not_part_of_an_area() {
        let area = Area::new(10.0, 10.0, 100.0, 40.0);
        assert!(is_inside(area, 20.0, Point::new(60.0, 11.0)));
        assert!(is_inside(area, 20.0, Point::new(11.0, 30.0)));
        assert!(!is_inside(area, 20.0, Point::new(12.0, 12.0)));
        assert!(is_inside(area, 0.0, Point::new(12.0, 12.0)));
        assert!(!is_inside(area, 0.0, Point::new(5.0, 30.0)));
    }
}
