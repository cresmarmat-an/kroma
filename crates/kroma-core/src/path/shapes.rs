//! Paths that everybody needs.

use super::Path;
use crate::geometry::{Area, Point};

/// With its handles this far out, a curve follows a quarter circle to a few thousandths.
const QUARTER_CIRCLE: f32 = 0.552_284_8;
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2;

impl Path {
    /// Straight lines through points and back to the first.
    pub fn polygon(points: &[Point]) -> Self {
        let mut points = points.iter();
        let Some(first) = points.next() else {
            return Self::new();
        };
        let start = Self::new().move_to(*first);
        points
            .fold(start, |path, point| path.line_to(*point))
            .close()
    }

    /// A shape with equal sides, such as a hexagon. The first corner points up.
    pub fn regular(center: impl Into<Point>, radius: f32, sides: usize) -> Self {
        let center = center.into();
        let corner = |index: usize| {
            let turn = std::f32::consts::TAU * index as f32 / sides as f32 - QUARTER_TURN;
            on_circle(center, radius, turn)
        };
        Self::polygon(&(0..sides).map(corner).collect::<Vec<_>>())
    }

    /// A circle.
    pub fn circle(center: impl Into<Point>, radius: f32) -> Self {
        let center = center.into();
        let size = radius * 2.0;
        let area = Area::new(center.x - radius, center.y - radius, size, size);
        Self::rounded(area, [radius; 4])
    }

    /// A box with its own rounding for each corner, clockwise from the top left.
    pub fn rounded(area: Area, radii: [f32; 4]) -> Self {
        let most = area.width.min(area.height).max(0.0) / 2.0;
        let [top_left, top_right, bottom_right, bottom_left] = radii.map(|r| r.clamp(0.0, most));
        let (left, top, right, bottom) = (area.x, area.y, area.right(), area.bottom());
        let near = 1.0 - QUARTER_CIRCLE;
        let mut path = Self::new()
            .move_to((left + top_left, top))
            .line_to((right - top_right, top));
        if top_right > 0.0 {
            path = path.curve_to(
                (right - top_right * near, top),
                (right, top + top_right * near),
                (right, top + top_right),
            );
        }
        path = path.line_to((right, bottom - bottom_right));
        if bottom_right > 0.0 {
            path = path.curve_to(
                (right, bottom - bottom_right * near),
                (right - bottom_right * near, bottom),
                (right - bottom_right, bottom),
            );
        }
        path = path.line_to((left + bottom_left, bottom));
        if bottom_left > 0.0 {
            path = path.curve_to(
                (left + bottom_left * near, bottom),
                (left, bottom - bottom_left * near),
                (left, bottom - bottom_left),
            );
        }
        path = path.line_to((left, top + top_left));
        if top_left > 0.0 {
            path = path.curve_to(
                (left, top + top_left * near),
                (left + top_left * near, top),
                (left + top_left, top),
            );
        }
        path.close()
    }

    /// Part of a circle's edge, for drawing as a line. 0 degrees is on the right, clockwise.
    pub fn arc(center: impl Into<Point>, radius: f32, from: f32, to: f32) -> Self {
        let center = center.into();
        let start = on_circle(center, radius, from.to_radians());
        Self::new().move_to(start).arc_on(center, radius, from, to)
    }

    /// A slice of a ring. With an inner radius of 0 it is a slice of a pie.
    pub fn slice(center: impl Into<Point>, inner: f32, outer: f32, from: f32, to: f32) -> Self {
        let center = center.into();
        let outside = Self::arc(center, outer, from, to);
        if inner <= 0.0 {
            return outside.line_to(center).close();
        }
        outside.arc_around(center, inner, to, from).close()
    }

    /// A smooth line through points, for charts and waves.
    pub fn smooth(points: &[Point]) -> Self {
        let Some(first) = points.first() else {
            return Self::new();
        };
        let mut path = Self::new().move_to(*first);
        for index in 1..points.len() {
            let (from, to) = (points[index - 1], points[index]);
            let before = points[index.saturating_sub(2)];
            let after = points[(index + 1).min(points.len() - 1)];
            // Each curve leaves a point in the direction between its two neighbors.
            path = path.curve_to(
                (
                    from.x + (to.x - before.x) / 6.0,
                    from.y + (to.y - before.y) / 6.0,
                ),
                (
                    to.x - (after.x - from.x) / 6.0,
                    to.y - (after.y - from.y) / 6.0,
                ),
                to,
            );
        }
        path
    }

    /// Goes on in a straight line to a circle, and then along it from one angle to another.
    pub fn arc_around(self, center: impl Into<Point>, radius: f32, from: f32, to: f32) -> Self {
        let center = center.into();
        self.line_to(on_circle(center, radius, from.to_radians()))
            .arc_on(center, radius, from, to)
    }

    /// Goes on along a circle, from one angle to another.
    pub(super) fn arc_on(self, center: Point, radius: f32, from: f32, to: f32) -> Self {
        let (from, to) = (from.to_radians(), to.to_radians());
        // More than one full turn would only draw over itself.
        let turn = (to - from).clamp(-std::f32::consts::TAU, std::f32::consts::TAU);
        let count = (turn.abs() / QUARTER_TURN - 0.001).ceil().max(1.0);
        let step = turn / count;
        let handle = 4.0 / 3.0 * (step / 4.0).tan();
        let mut path = self;
        for index in 0..count as usize {
            let (a, b) = (from + step * index as f32, from + step * (index + 1) as f32);
            let (start, end) = (on_circle(center, radius, a), on_circle(center, radius, b));
            path = path.curve_to(
                (
                    start.x - (start.y - center.y) * handle,
                    start.y + (start.x - center.x) * handle,
                ),
                (
                    end.x + (end.y - center.y) * handle,
                    end.y - (end.x - center.x) * handle,
                ),
                end,
            );
        }
        path
    }
}

fn on_circle(center: Point, radius: f32, angle: f32) -> Point {
    Point::new(
        center.x + angle.cos() * radius,
        center.y + angle.sin() * radius,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slice_covers_its_angles_and_nothing_else() {
        let slice = Path::slice((0.0, 0.0), 10.0, 20.0, 0.0, 90.0);
        assert!(slice.contains(Point::new(11.0, 11.0)));
        assert!(!slice.contains(Point::new(5.0, 5.0)), "inside the ring");
        assert!(!slice.contains(Point::new(-11.0, 11.0)), "past the end");
    }

    #[test]
    fn a_hexagon_points_up() {
        let bounds = Path::regular((50.0, 50.0), 10.0, 6).bounds();
        assert!((bounds.y - 40.0).abs() < 0.001 && (bounds.height - 20.0).abs() < 0.001);
        assert!(bounds.width < 17.4);
    }

    #[test]
    fn corners_never_overlap() {
        let area = Area::new(0.0, 0.0, 20.0, 10.0);
        assert_eq!(Path::rounded(area, [50.0; 4]).bounds(), area);
        assert_eq!(Path::rounded(area, [0.0; 4]).steps().len(), 6);
    }

    #[test]
    fn a_smooth_line_goes_through_every_point() {
        let points = [(0.0, 0.0), (10.0, 5.0), (20.0, -5.0)].map(Point::from);
        let outline = Path::smooth(&points).outline(1.0);
        for point in points {
            assert!(outline.parts()[0].points.contains(&point));
        }
    }

    #[test]
    fn too_few_points_draw_nothing() {
        assert!(Path::polygon(&[]).is_empty() && Path::smooth(&[]).is_empty());
        assert!(Path::regular((0.0, 0.0), 5.0, 0).is_empty());
    }
}
