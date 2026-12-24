//! Turning, resizing and moving a drawing, without ever bending it.

use crate::geometry::{Area, Point};

/// Resizes, then turns, then moves. Any chain of the three can be written as one of these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// Size compared to before.
    pub scale: f32,
    /// Cosine of the turn.
    pub cos: f32,
    /// Sine of the turn. Positive turns clockwise on the screen.
    pub sin: f32,
    /// Where the point zero ends up.
    pub offset: Point,
}

/// Leaves everything where it is.
pub const STILL: Transform = Transform {
    scale: 1.0,
    cos: 1.0,
    sin: 0.0,
    offset: Point::new(0.0, 0.0),
};

impl Transform {
    /// Turns clockwise around the point zero.
    pub fn turn(degrees: f32) -> Self {
        let (sin, cos) = exact_sin_cos(degrees);
        Self { sin, cos, ..STILL }
    }

    /// Resizes by `scale` and turns clockwise by `degrees`, both around one point.
    pub fn around(center: Point, scale: f32, degrees: f32) -> Self {
        let turned = Self {
            scale,
            ..Self::turn(degrees)
        };
        let moved = turned.apply(center);
        Self {
            offset: Point::new(center.x - moved.x, center.y - moved.y),
            ..turned
        }
    }

    /// Where a point ends up.
    pub fn apply(&self, point: Point) -> Point {
        let (x, y) = (point.x * self.scale, point.y * self.scale);
        Point::new(
            x * self.cos - y * self.sin + self.offset.x,
            x * self.sin + y * self.cos + self.offset.y,
        )
    }

    /// Where a point came from.
    pub fn undo(&self, point: Point) -> Point {
        // Something shrunk to nothing came from everywhere. Its own zero is as good as any.
        let shrink = if self.scale == 0.0 {
            0.0
        } else {
            1.0 / self.scale
        };
        let (x, y) = (point.x - self.offset.x, point.y - self.offset.y);
        Point::new(
            (x * self.cos + y * self.sin) * shrink,
            (y * self.cos - x * self.sin) * shrink,
        )
    }

    /// Does this one first and `outer` after it.
    pub fn then(&self, outer: &Self) -> Self {
        Self {
            scale: self.scale * outer.scale,
            cos: self.cos * outer.cos - self.sin * outer.sin,
            sin: self.sin * outer.cos + self.cos * outer.sin,
            offset: outer.apply(self.offset),
        }
    }

    /// Whether anything is turned.
    pub fn is_turned(&self) -> bool {
        self.sin != 0.0 || self.cos != 1.0
    }

    /// The smallest upright area that a moved area fits in.
    pub fn bounds(&self, area: Area) -> Area {
        Area::around(&area.corners().map(|corner| self.apply(corner)))
    }

    /// The smallest upright area that ends up covering all of another one.
    pub fn undo_bounds(&self, area: Area) -> Area {
        Area::around(&area.corners().map(|corner| self.undo(corner)))
    }
}

/// Quarter turns come out exact, so what was straight stays straight.
fn exact_sin_cos(degrees: f32) -> (f32, f32) {
    let turn = degrees.rem_euclid(360.0);
    match turn {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        _ => turn.to_radians().sin_cos(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 0.001 && (a.y - b.y).abs() < 0.001
    }

    #[test]
    fn a_quarter_turn_is_clockwise_and_exact() {
        let turn = Transform::around(Point::new(10.0, 10.0), 1.0, 90.0);
        assert_eq!(turn.apply(Point::new(20.0, 10.0)), Point::new(10.0, 20.0));
    }

    #[test]
    fn a_chain_does_what_its_steps_do() {
        let first = Transform::around(Point::new(3.0, 4.0), 2.0, 30.0);
        let second = Transform::around(Point::new(-5.0, 1.0), 0.5, -75.0);
        let point = Point::new(7.0, -2.0);
        let one_by_one = second.apply(first.apply(point));
        assert!(near(first.then(&second).apply(point), one_by_one));
        assert!(near(first.undo(first.apply(point)), point));
    }

    #[test]
    fn shrinking_to_nothing_stays_a_number() {
        let gone = Transform::around(Point::new(3.0, 4.0), 0.0, 0.0);
        assert_eq!(gone.undo(Point::new(9.0, 9.0)), Point::default());
    }
}
