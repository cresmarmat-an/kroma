//! Shapes of any form, made of lines and curves.

mod cut;
mod flatten;
mod shapes;
mod stroke;
mod svg;

pub use flatten::{Outline, Part};
pub use stroke::{Corners, Ends, Stroke};
pub use svg::SvgPathError;

use std::rc::Rc;

use crate::geometry::{Area, Point};
use crate::transform::Transform;

/// One step of the pen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Lifts the pen and puts it down somewhere else.
    Move(Point),
    /// Draws a straight line.
    Line(Point),
    /// Draws a curve that bends towards one point.
    Bend(Point, Point),
    /// Draws a curve that leaves towards the first point and arrives from the second.
    Curve(Point, Point, Point),
    /// Draws a straight line back to where this part began.
    Close,
}

impl Step {
    /// The points it needs, ending with the one the pen stops at.
    pub fn points(&self) -> impl Iterator<Item = Point> {
        let points = match *self {
            Self::Move(end) | Self::Line(end) => [Some(end), None, None],
            Self::Bend(towards, end) => [Some(towards), Some(end), None],
            Self::Curve(leave, arrive, end) => [Some(leave), Some(arrive), Some(end)],
            Self::Close => [None; 3],
        };
        points.into_iter().flatten()
    }

    fn map(self, change: impl Fn(Point) -> Point) -> Self {
        match self {
            Self::Move(end) => Self::Move(change(end)),
            Self::Line(end) => Self::Line(change(end)),
            Self::Bend(towards, end) => Self::Bend(change(towards), change(end)),
            Self::Curve(leave, arrive, end) => {
                Self::Curve(change(leave), change(arrive), change(end))
            }
            Self::Close => Self::Close,
        }
    }
}

/**
    A shape of any form. Every method returns the path, so it can be written in one go:

    ```
    use kroma_core::path::Path;

    let arrow = Path::new().move_to((0.0, 0.0)).line_to((12.0, 8.0)).line_to((0.0, 16.0)).close();
    ```
*/
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    steps: Rc<Vec<Step>>,
    even_odd: bool,
}

impl Path {
    /// A path with nothing in it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts the pen down at a point.
    pub fn move_to(self, point: impl Into<Point>) -> Self {
        self.with(Step::Move(point.into()))
    }

    /// Draws a straight line to a point.
    pub fn line_to(self, point: impl Into<Point>) -> Self {
        self.with(Step::Line(point.into()))
    }

    /// Draws a curve to `end` that bends towards one point.
    pub fn bend_to(self, towards: impl Into<Point>, end: impl Into<Point>) -> Self {
        self.with(Step::Bend(towards.into(), end.into()))
    }

    /// Draws a curve to `end` that leaves towards the first point and arrives from the second.
    pub fn curve_to(
        self,
        leave: impl Into<Point>,
        arrive: impl Into<Point>,
        end: impl Into<Point>,
    ) -> Self {
        self.with(Step::Curve(leave.into(), arrive.into(), end.into()))
    }

    /// Draws a straight line back to where this part began.
    pub fn close(self) -> Self {
        self.with(Step::Close)
    }

    /// Adds another path to this one.
    pub fn and(mut self, other: &Self) -> Self {
        Rc::make_mut(&mut self.steps).extend_from_slice(&other.steps);
        self
    }

    /// Cuts a hole. The other path should lie inside this one.
    pub fn hole(self, other: &Self) -> Self {
        // A part inside another that runs the other way around is left empty.
        let same_way = self.outline(1.0).turning() * other.outline(1.0).turning() > 0.0;
        if same_way {
            let backwards = other.backwards();
            self.and(&backwards)
        } else {
            self.and(other)
        }
    }

    /**
        Leaves every second layer empty where parts of the path overlap. Drawing tools call this
        the even-odd rule, and say so beside the paths they export.
    */
    pub fn even_odd(mut self) -> Self {
        self.even_odd = true;
        self
    }

    /// Whether every second layer is left empty.
    pub fn is_even_odd(&self) -> bool {
        self.even_odd
    }

    /// Moves the path.
    pub fn moved(self, right: f32, down: f32) -> Self {
        self.map(|point| Point::new(point.x + right, point.y + down))
    }

    /// Resizes the path, away from the point zero.
    pub fn scaled(self, factor: f32) -> Self {
        self.map(|point| Point::new(point.x * factor, point.y * factor))
    }

    /// Turns the path clockwise around a point.
    pub fn turned(self, degrees: f32, center: impl Into<Point>) -> Self {
        let turn = Transform::around(center.into(), 1.0, degrees);
        self.map(|point| turn.apply(point))
    }

    /// Resizes and moves the path so that it just fits in the middle of an area.
    pub fn fit(self, area: Area) -> Self {
        let bounds = self.bounds();
        let share = |room: f32, size: f32| {
            if size > 0.0 {
                room / size
            } else {
                f32::INFINITY
            }
        };
        let factor = share(area.width, bounds.width).min(share(area.height, bounds.height));
        let factor = if factor.is_finite() { factor } else { 1.0 };
        let (from, to) = (bounds.center(), area.center());
        self.map(|point| {
            Point::new(
                to.x + (point.x - from.x) * factor,
                to.y + (point.y - from.y) * factor,
            )
        })
    }

    /// The steps in order.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The smallest area the path fits in.
    pub fn bounds(&self) -> Area {
        self.outline(1.0).bounds()
    }

    /// An area that holds the whole path and is quick to find, but may be a little too large.
    pub fn reach(&self) -> Area {
        // A curve never leaves the space between its points.
        let points: Vec<Point> = self.steps.iter().flat_map(Step::points).collect();
        Area::around(&points)
    }

    /// Whether a point is inside the filled path.
    pub fn contains(&self, point: Point) -> bool {
        let turns = self.outline(1.0).turns_around(point);
        if self.even_odd {
            turns % 2 != 0
        } else {
            turns != 0
        }
    }

    /// The path as straight lines, fine enough to look round when enlarged by `scale`.
    pub fn outline(&self, scale: f32) -> Outline {
        Outline::new(&self.steps, scale)
    }

    fn with(mut self, step: Step) -> Self {
        Rc::make_mut(&mut self.steps).push(step);
        self
    }

    /// Changes every point of the path.
    pub fn map(mut self, change: impl Fn(Point) -> Point) -> Self {
        for step in Rc::make_mut(&mut self.steps) {
            *step = step.map(&change);
        }
        self
    }

    /// The same shape drawn from its last point to its first. Every part comes out closed.
    fn backwards(&self) -> Self {
        let mut path = Self::new();
        for part in self.outline(1.0).parts() {
            let mut points = part.points.iter().rev();
            if let Some(first) = points.next() {
                path = path.move_to(*first);
                path = points
                    .fold(path, |path, point| path.line_to(*point))
                    .close();
            }
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(from: f32, to: f32) -> Path {
        Path::polygon(&[(from, from), (to, from), (to, to), (from, to)].map(Point::from))
    }

    #[test]
    fn a_hole_is_outside_whichever_way_it_was_drawn() {
        let clockwise = square(4.0, 6.0);
        let other_way =
            Path::polygon(&[(4.0, 4.0), (4.0, 6.0), (6.0, 6.0), (6.0, 4.0)].map(Point::from));
        for hole in [clockwise, other_way] {
            let ring = square(0.0, 10.0).hole(&hole);
            assert!(ring.contains(Point::new(2.0, 2.0)));
            assert!(!ring.contains(Point::new(5.0, 5.0)));
        }
    }

    #[test]
    fn fitting_keeps_proportions_and_centers() {
        let wide =
            Path::polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)].map(Point::from));
        let bounds = wide.fit(Area::new(100.0, 100.0, 40.0, 40.0)).bounds();
        assert_eq!(bounds, Area::new(100.0, 110.0, 40.0, 20.0));
    }

    #[test]
    fn an_empty_path_does_no_harm() {
        let nothing = Path::new().fit(Area::new(1.0, 2.0, 3.0, 4.0));
        assert!(nothing.is_empty() && !nothing.contains(Point::default()));
        assert_eq!(nothing.bounds(), Area::default());
    }
}
