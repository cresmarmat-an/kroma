//! Points, sizes and areas, in logical pixels unless a name says otherwise.

/// A position. `y` grows downwards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Distance from the left edge.
    pub x: f32,
    /// Distance from the top edge.
    pub y: f32,
}

impl Point {
    /// Makes a point.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl From<(f32, f32)> for Point {
    fn from((x, y): (f32, f32)) -> Self {
        Self::new(x, y)
    }
}

/// A width and a height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// Horizontal extent.
    pub width: f32,
    /// Vertical extent.
    pub height: f32,
}

impl Size {
    /// Makes a size.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// A rectangle on the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Horizontal extent.
    pub width: f32,
    /// Vertical extent.
    pub height: f32,
}

impl Area {
    /// Makes an area from its top left corner and its size.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The smallest area that holds every point. No points give an empty one.
    pub fn around(points: &[Point]) -> Self {
        let Some(first) = points.first() else {
            return Self::default();
        };
        let (mut low, mut high) = (*first, *first);
        for point in points {
            low = Point::new(low.x.min(point.x), low.y.min(point.y));
            high = Point::new(high.x.max(point.x), high.y.max(point.y));
        }
        Self::new(low.x, low.y, high.x - low.x, high.y - low.y)
    }

    /// The four corners, clockwise from the top left.
    pub fn corners(self) -> [Point; 4] {
        [
            Point::new(self.x, self.y),
            Point::new(self.right(), self.y),
            Point::new(self.right(), self.bottom()),
            Point::new(self.x, self.bottom()),
        ]
    }

    /// The right edge.
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// The bottom edge.
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// The middle.
    pub fn center(self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// The width and height.
    pub fn size(self) -> Size {
        Size::new(self.width, self.height)
    }

    /// The same area moved down. Negative moves it up.
    pub fn down(self, distance: f32) -> Self {
        Self {
            y: self.y + distance,
            ..self
        }
    }

    /// The same area moved right. Negative moves it left.
    pub fn across(self, distance: f32) -> Self {
        Self {
            x: self.x + distance,
            ..self
        }
    }

    /// Grows every side outwards. A negative distance shrinks it, never below zero size.
    pub fn grow(self, distance: f32) -> Self {
        let width = (self.width + distance * 2.0).max(0.0);
        let height = (self.height + distance * 2.0).max(0.0);
        let center = self.center();
        Self::new(
            center.x - width / 2.0,
            center.y - height / 2.0,
            width,
            height,
        )
    }

    /// Shrinks every side inwards.
    pub fn shrink(self, distance: f32) -> Self {
        self.grow(-distance)
    }

    /// Removes a margin of its own for each side.
    pub fn inset(self, insets: Insets) -> Self {
        Self::new(
            self.x + insets.left,
            self.y + insets.top,
            (self.width - insets.horizontal()).max(0.0),
            (self.height - insets.vertical()).max(0.0),
        )
    }

    /// Scales the area around its own center.
    pub fn scaled(self, factor: f32) -> Self {
        let center = self.center();
        let (width, height) = (self.width * factor, self.height * factor);
        Self::new(
            center.x - width / 2.0,
            center.y - height / 2.0,
            width,
            height,
        )
    }

    /// Whether a point is inside. The right and bottom edges belong to the neighbor.
    pub fn contains(self, point: Point) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }

    /// The part both areas cover. It has zero size when they don't touch.
    pub fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let width = (self.right().min(other.right()) - x).max(0.0);
        let height = (self.bottom().min(other.bottom()) - y).max(0.0);
        Self::new(x, y, width, height)
    }

    /// Whether the two areas share at least a point, even if one of them has no width or height.
    pub(crate) fn meets(self, other: Self) -> bool {
        self.x <= other.right()
            && other.x <= self.right()
            && self.y <= other.bottom()
            && other.y <= self.bottom()
    }

    /// The shortest distance from a point to this area. Zero inside.
    pub fn distance_to(self, point: Point) -> f32 {
        let dx = (self.x - point.x).max(point.x - self.right()).max(0.0);
        let dy = (self.y - point.y).max(point.y - self.bottom()).max(0.0);
        dx.hypot(dy)
    }
}

/// Space along the four sides of an area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// Space on the left.
    pub left: f32,
    /// Space at the top.
    pub top: f32,
    /// Space on the right.
    pub right: f32,
    /// Space at the bottom.
    pub bottom: f32,
}

impl Insets {
    /// The same space on every side.
    pub const fn all(space: f32) -> Self {
        Self {
            left: space,
            top: space,
            right: space,
            bottom: space,
        }
    }

    /// One space for left and right, another for top and bottom.
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            left: horizontal,
            top: vertical,
            right: horizontal,
            bottom: vertical,
        }
    }

    /// Left and right together.
    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    /// Top and bottom together.
    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_past_zero_keeps_the_center() {
        let area = Area::new(10.0, 10.0, 4.0, 20.0).shrink(5.0);
        assert_eq!(area, Area::new(12.0, 15.0, 0.0, 10.0));
    }

    #[test]
    fn edges_belong_to_one_neighbor_only() {
        let left = Area::new(0.0, 0.0, 10.0, 10.0);
        let right = left.across(10.0);
        let border = Point::new(10.0, 5.0);
        assert!(!left.contains(border));
        assert!(right.contains(border));
    }

    #[test]
    fn distant_areas_share_nothing() {
        let shared = Area::new(0.0, 0.0, 5.0, 5.0).intersect(Area::new(9.0, 9.0, 5.0, 5.0));
        assert_eq!(shared.size(), Size::default());
    }

    #[test]
    fn distance_is_measured_to_the_nearest_edge() {
        let area = Area::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(area.distance_to(Point::new(5.0, 5.0)), 0.0);
        assert_eq!(area.distance_to(Point::new(13.0, 14.0)), 5.0);
    }
}
