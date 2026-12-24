//! Turns curves into short straight lines.

use super::Step;
use crate::geometry::{Area, Point};

/// How far a line may stray from the curve it stands for, in pixels. Less than anyone can see.
const TOLERANCE: f32 = 0.03;
/// A broken or gigantic curve stops here instead of filling the memory.
const MOST_LINES_PER_CURVE: f32 = 512.0;

/// Points joined by straight lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    /// The points in order.
    pub points: Vec<Point>,
    /// For each point, whether two steps of the path meet there. The others lie on a curve.
    pub corners: Vec<bool>,
    /// Whether the last point is joined to the first.
    pub closed: bool,
}

/// A whole path as straight lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    parts: Vec<Part>,
}

impl Outline {
    pub(super) fn new(steps: &[Step], scale: f32) -> Self {
        let mut outline = Self::default();
        let mut start = Point::default();
        let mut pen = Point::default();
        let mut drawing = false;
        for step in steps {
            // Drawing without putting the pen down first starts from where it is.
            if !matches!(step, Step::Move(_) | Step::Close) && !drawing {
                outline.begin(pen);
                start = pen;
                drawing = true;
            }
            match *step {
                Step::Move(end) => {
                    (pen, drawing) = (end, false);
                }
                Step::Line(end) => {
                    outline.add(end, true);
                    pen = end;
                }
                Step::Bend(towards, end) => {
                    let bend = second_difference(pen, towards, end);
                    let count = line_count(bend / 4.0, scale);
                    outline.curve(count, end, |t| {
                        lerp(lerp(pen, towards, t), lerp(towards, end, t), t)
                    });
                    pen = end;
                }
                Step::Curve(leave, arrive, end) => {
                    let bend = second_difference(pen, leave, arrive)
                        .max(second_difference(leave, arrive, end));
                    let count = line_count(bend * 0.75, scale);
                    outline.curve(count, end, |t| {
                        let (a, b, c) = (
                            lerp(pen, leave, t),
                            lerp(leave, arrive, t),
                            lerp(arrive, end, t),
                        );
                        lerp(lerp(a, b, t), lerp(b, c, t), t)
                    });
                    pen = end;
                }
                Step::Close => {
                    if drawing {
                        outline.close();
                    }
                    (pen, drawing) = (start, false);
                }
            }
        }
        outline
    }

    /// The separate parts.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Every line, with the ones that close each part, whether the path closes it or not.
    pub fn closed_lines(&self) -> impl Iterator<Item = (Point, Point)> {
        self.parts.iter().flat_map(|part| {
            let next = part.points.iter().cycle().skip(1);
            part.points.iter().copied().zip(next.copied())
        })
    }

    /// The smallest area everything fits in.
    pub fn bounds(&self) -> Area {
        let points: Vec<Point> = self
            .parts
            .iter()
            .flat_map(|part| part.points.iter().copied())
            .collect();
        Area::around(&points)
    }

    /// How often the path runs around a point. Turns the other way around count as less.
    pub(super) fn turns_around(&self, point: Point) -> i32 {
        let mut turns = 0;
        for (from, to) in self.closed_lines() {
            let crosses = (from.y <= point.y) != (to.y <= point.y);
            if crosses {
                let x = from.x + (point.y - from.y) / (to.y - from.y) * (to.x - from.x);
                if x > point.x {
                    turns += if from.y < to.y { 1 } else { -1 };
                }
            }
        }
        turns
    }

    /// Positive when the path runs clockwise on the screen, and negative the other way.
    pub(super) fn turning(&self) -> f32 {
        self.closed_lines()
            .map(|(from, to)| from.x * to.y - to.x * from.y)
            .sum()
    }

    fn begin(&mut self, point: Point) {
        self.parts.push(Part {
            points: vec![point],
            corners: vec![true],
            closed: false,
        });
    }

    fn add(&mut self, point: Point, corner: bool) {
        let Some(part) = self.parts.last_mut() else {
            return;
        };
        // A line of no length has no direction, which would upset whoever draws it.
        if part.points.last() == Some(&point) {
            return;
        }
        part.points.push(point);
        part.corners.push(corner);
    }

    fn curve(&mut self, count: usize, end: Point, at: impl Fn(f32) -> Point) {
        for index in 1..count {
            self.add(at(index as f32 / count as f32), false);
        }
        self.add(end, true);
    }

    fn close(&mut self) {
        let Some(part) = self.parts.last_mut() else {
            return;
        };
        if part.points.len() > 1 && part.points.first() == part.points.last() {
            part.points.pop();
            part.corners.pop();
        }
        part.closed = part.points.len() > 1;
    }
}

fn lerp(from: Point, to: Point, t: f32) -> Point {
    Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
}

/// How sharply three points bend. Zero when the middle one is halfway.
fn second_difference(a: Point, b: Point, c: Point) -> f32 {
    (a.x - 2.0 * b.x + c.x).hypot(a.y - 2.0 * b.y + c.y)
}

/// Halving the length of the lines makes the error four times smaller.
fn line_count(error_of_one: f32, scale: f32) -> usize {
    let wanted = (error_of_one * scale / TOLERANCE).sqrt().ceil();
    // A curve with a broken number in it has a broken error, and becomes one line.
    if wanted.is_nan() {
        1
    } else {
        wanted.clamp(1.0, MOST_LINES_PER_CURVE) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::Path;

    #[test]
    fn a_circle_is_round_to_a_part_of_a_pixel() {
        let center = Point::new(50.0, 50.0);
        let outline = Path::circle(center, 40.0).outline(1.0);
        for point in &outline.parts()[0].points {
            let distance = (point.x - center.x).hypot(point.y - center.y);
            assert!((distance - 40.0).abs() < TOLERANCE, "{distance}");
        }
        assert!(outline.parts()[0].points.len() < 100);
    }

    #[test]
    fn larger_means_more_lines() {
        let circle = Path::circle(Point::default(), 10.0);
        let count = |scale: f32| circle.outline(scale).parts()[0].points.len();
        assert!(count(8.0) > count(1.0));
    }

    #[test]
    fn broken_numbers_end() {
        let broken = Path::new().move_to((0.0, 0.0)).curve_to(
            (f32::NAN, 0.0),
            (f32::INFINITY, 1.0),
            (5.0, 5.0),
        );
        assert!(broken.outline(1.0).parts()[0].points.len() <= 513);
    }

    #[test]
    fn a_new_part_can_follow_a_closed_one() {
        let path = Path::new()
            .move_to((1.0, 1.0))
            .line_to((2.0, 1.0))
            .line_to((2.0, 2.0))
            .close()
            .line_to((0.0, 0.0));
        let outline = path.outline(1.0);
        assert_eq!(outline.parts().len(), 2);
        // Closing puts the pen back where the part began.
        assert_eq!(outline.parts()[1].points[0], Point::new(1.0, 1.0));
    }
}
