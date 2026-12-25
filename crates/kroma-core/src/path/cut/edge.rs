//! The edge of a shape, and how far away it is.

use super::super::{Outline, Path};
use crate::geometry::{Area, Point};

/// The lines around a filled shape.
pub(super) struct Edge {
    /// The closed parts it is made of, without those that have the shape on both sides.
    pub parts: Vec<Vec<Point>>,
    /// The lines that can be the closest one.
    near: Vec<Line>,
    /// The lines that can be to the right of a point, to tell inside from outside.
    beside: Vec<Line>,
}

/// Fine enough for screens with two pixels in each logical one.
const DETAIL: f32 = 2.0;
/// Where a line of the edge is looked at from both sides, in logical pixels.
const BESIDE: f32 = 0.05;

impl Edge {
    /**
        The edge of a path, for measuring distances from places in `area`. The ones to lines
        outside of it may come out too long.
    */
    pub fn new(path: &Path, area: Area) -> Self {
        let outline = path.outline(DETAIL);
        let mut parts: Vec<Vec<Point>> = outline
            .parts()
            .iter()
            .filter(|part| part.points.len() > 2)
            .map(|part| part.points.clone())
            .collect();
        // A single part is always an edge.
        if parts.len() > 1 {
            parts.retain(|part| is_edge(part, &outline, path.is_even_odd()));
        }
        let all: Vec<Line> = parts.iter().flat_map(|part| lines_of(part)).collect();
        let to_the_right = Area { width: FAR, ..area };
        let within = |area: Area| {
            let is_within = move |line: &&Line| Area::around(&[line.from, line.to]).meets(area);
            all.iter().filter(is_within).copied().collect()
        };
        Self {
            near: within(area),
            beside: within(to_the_right),
            parts,
        }
    }

    /// How far a point is outside the shape. Below zero inside of it.
    pub fn distance(&self, point: Point) -> f32 {
        let squared = self
            .near
            .iter()
            .map(|line| line.distance_squared(point))
            .fold(FAR * FAR, f32::min);
        let distance = squared.sqrt();
        if self.contains(point) {
            -distance
        } else {
            distance
        }
    }

    fn contains(&self, point: Point) -> bool {
        let crossed = self.beside.iter().filter(|line| line.is_right_of(point));
        crossed.count() % 2 != 0
    }
}

/// Farther than anything on a screen, but small enough to be multiplied by itself.
const FAR: f32 = 1e6;

fn lines_of(part: &[Point]) -> impl Iterator<Item = Line> {
    let ends = part.iter().skip(1).chain(part.first());
    part.iter()
        .zip(ends)
        .map(|(from, to)| Line::new(*from, *to))
}

/// Whether a part of a path has the filled shape on one side only.
fn is_edge(part: &[Point], outline: &Outline, even_odd: bool) -> bool {
    let is_inside = |point: Point| {
        let turns = outline.turns_around(point);
        if even_odd { turns % 2 != 0 } else { turns != 0 }
    };
    let longest = lines_of(part).max_by(|one, other| one.squared.total_cmp(&other.squared));
    longest.is_some_and(|line| {
        let (one, other) = line.both_sides(BESIDE);
        is_inside(one) != is_inside(other)
    })
}

#[derive(Clone, Copy)]
struct Line {
    from: Point,
    to: Point,
    along: Point,
    /// The square of its length.
    squared: f32,
    /// One divided by that, or zero for a line without a length.
    per_squared: f32,
}

impl Line {
    fn new(from: Point, to: Point) -> Self {
        let along = Point::new(to.x - from.x, to.y - from.y);
        let squared = along.x * along.x + along.y * along.y;
        Self {
            from,
            to,
            along,
            squared,
            per_squared: if squared > 0.0 { 1.0 / squared } else { 0.0 },
        }
    }

    fn distance_squared(&self, point: Point) -> f32 {
        let (x, y) = (point.x - self.from.x, point.y - self.from.y);
        let share = (x * self.along.x + y * self.along.y) * self.per_squared;
        let share = share.clamp(0.0, 1.0);
        let (x, y) = (x - self.along.x * share, y - self.along.y * share);
        x * x + y * y
    }

    /// Whether going right from the point crosses the line.
    fn is_right_of(&self, point: Point) -> bool {
        let is_level = (self.from.y <= point.y) != (self.to.y <= point.y);
        is_level && self.from.x + (point.y - self.from.y) / self.along.y * self.along.x > point.x
    }

    /// Points beside its middle.
    fn both_sides(&self, distance: f32) -> (Point, Point) {
        let length = self.squared.sqrt().max(f32::MIN_POSITIVE);
        let (x, y) = (
            -self.along.y / length * distance,
            self.along.x / length * distance,
        );
        let middle = Point::new(
            (self.from.x + self.to.x) / 2.0,
            (self.from.y + self.to.y) / 2.0,
        );
        (
            Point::new(middle.x + x, middle.y + y),
            Point::new(middle.x - x, middle.y - y),
        )
    }
}
