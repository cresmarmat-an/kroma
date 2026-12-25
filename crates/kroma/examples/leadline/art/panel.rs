//! Panels that fit around each other, with true circles at every corner.

use kroma::{Path, Point};

use super::brush::at;

/// A corner of a panel. The corners go clockwise, and the sides between them are upright or level.
#[derive(Clone, Copy)]
pub enum Corner {
    /// The side turns here, inward or outward, along a circle.
    Turn { x: f32, y: f32, radius: f32 },
    /**
        The panel gives way to something round. `x` and `y` lie on the panel's sides as if nothing
        were there. The bay keeps `radius` from the middle, and `lip` rounds where it meets a side.
    */
    Bay {
        x: f32,
        y: f32,
        middle: (f32, f32),
        radius: f32,
        lip: f32,
    },
}

pub const fn turn(x: f32, y: f32, radius: f32) -> Corner {
    Corner::Turn { x, y, radius }
}

impl Corner {
    fn place(self) -> Point {
        let (Self::Turn { x, y, .. } | Self::Bay { x, y, .. }) = self;
        at(x, y)
    }
}

/// The outline through all corners.
pub fn outline(corners: &[Corner]) -> Path {
    let count = corners.len();
    let mut path = Path::new();
    for (index, corner) in corners.iter().enumerate() {
        let place = corner.place();
        let before = towards(corners[(index + count - 1) % count].place(), place);
        let after = towards(place, corners[(index + 1) % count].place());
        path = match *corner {
            Corner::Turn { radius, .. } => {
                let start = along(place, before, -radius);
                let end = along(place, after, radius);
                curve(path, along(start, after, radius), start, end)
            }
            Corner::Bay {
                middle,
                radius,
                lip,
                ..
            } => {
                let middle = at(middle.0, middle.1);
                let (start, first) = lip_of(place, before, middle, radius, lip, -1.0);
                let (end, second) = lip_of(place, after, middle, radius, lip, 1.0);
                let enter = along(first, towards(first, middle), lip);
                let leave = along(second, towards(second, middle), lip);
                let path = curve(path, first, start, enter);
                let path = curve(path, middle, enter, leave);
                curve(path, second, leave, end)
            }
        };
    }
    path.close()
}

/// Where a side ends at a bay, and the middle of the circle that rounds that edge.
fn lip_of(
    place: Point,
    side: Point,
    middle: Point,
    radius: f32,
    lip: f32,
    way: f32,
) -> (Point, Point) {
    // The inside of the panel is on the right of its sides.
    let inside = at(-side.y, side.x);
    let (across, deep) = (dot(place, middle, side), dot(place, middle, inside));
    let far = ((radius + lip).powi(2) - (lip - deep).powi(2))
        .max(0.0)
        .sqrt();
    let end = along(place, side, across + far * way);
    (end, along(end, inside, lip))
}

/// Goes along a circle between two of its points, the short way.
fn curve(path: Path, middle: Point, from: Point, to: Point) -> Path {
    let angle = |point: Point| (point.y - middle.y).atan2(point.x - middle.x).to_degrees();
    let (start, end) = (angle(from), angle(to));
    let short = (end - start + 540.0).rem_euclid(360.0) - 180.0;
    let radius = (from.x - middle.x).hypot(from.y - middle.y);
    let path = if path.is_empty() {
        path.move_to(from)
    } else {
        path
    };
    path.arc_around(middle, radius, start, start + short)
}

fn towards(from: Point, to: Point) -> Point {
    let length = (to.x - from.x).hypot(to.y - from.y).max(f32::EPSILON);
    at((to.x - from.x) / length, (to.y - from.y) / length)
}

fn along(from: Point, direction: Point, far: f32) -> Point {
    at(from.x + direction.x * far, from.y + direction.y * far)
}

fn dot(from: Point, to: Point, direction: Point) -> f32 {
    (to.x - from.x) * direction.x + (to.y - from.y) * direction.y
}
