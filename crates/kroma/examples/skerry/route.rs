//! A path that something walks, sails or flies along.

use kroma::Point;

use crate::land::{Land, mix};

/// Steeper than this, nobody walks up, in degrees.
pub const TOO_STEEP: f32 = 40.0;
/// Metres between two places where a course is known.
const PACE: f32 = 3.0;

#[derive(Clone, Debug, Default)]
pub struct Route {
    pub name: String,
    /// Who is on it.
    pub walker: String,
    pub points: Vec<Point>,
    /// Metres in a second.
    pub speed: f32,
    /// Seconds at each end, or at the start of a round.
    pub wait: f32,
    pub round: bool,
}

/// A place on a course.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub place: Point,
    /// Metres from the start.
    pub along: f32,
}

/// The curve through a route's points, as many short steps.
#[derive(Clone, Debug, Default)]
pub struct Course {
    pub stops: Vec<Stop>,
    /// How far along the route its points are.
    pub marks: Vec<f32>,
}

/// What there is to say about walking a route once.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walk {
    pub up: f32,
    pub down: f32,
    /// The steepest place, in degrees, and how far along it is.
    pub steepest: (f32, f32),
}

impl Route {
    /// The direction, one long, in which a corner has the most room beside the route.
    pub fn free_side(&self, corner: usize) -> Point {
        let here = self.points[corner];
        let toward = |other: Option<&Point>| {
            let (x, y) = other.map_or((0.0, 0.0), |other| (other.x - here.x, other.y - here.y));
            let length = x.hypot(y).max(f32::EPSILON);
            Point::new(x / length, y / length)
        };
        let before = toward(
            corner
                .checked_sub(1)
                .and_then(|before| self.points.get(before)),
        );
        let after = toward(self.points.get(corner + 1));
        let (x, y) = (-before.x - after.x, -before.y - after.y);
        let length = x.hypot(y);
        if length > 0.2 {
            return Point::new(x / length, y / length);
        }
        // Nearly straight on: beside the route, above it.
        let side = if after.x > 0.0 { 1.0 } else { -1.0 };
        Point::new(after.y * side, -after.x * side)
    }

    pub fn course(&self) -> Course {
        let count = self.points.len();
        let mut course = Course::default();
        let Some(&first) = self.points.first() else {
            return course;
        };
        course.stops.push(Stop {
            place: first,
            along: 0.0,
        });
        course.marks.push(0.0);
        let legs = if self.round { count } else { count - 1 };
        for leg in 0..legs {
            let ends = [
                leg as isize - 1,
                leg as isize,
                leg as isize + 1,
                leg as isize + 2,
            ];
            let [before, from, to, after] = ends.map(|index| self.point(index));
            let steps = (distance(from, to) / PACE).ceil().max(1.0) as usize;
            for step in 1..=steps {
                let place = between([before, from, to, after], step as f32 / steps as f32);
                course.go_to(place);
            }
            course.marks.push(course.length());
        }
        course
    }

    /// A point by its number. A round goes on with the first one, and other routes stop.
    fn point(&self, index: isize) -> Point {
        let count = self.points.len() as isize;
        let index = if self.round {
            index.rem_euclid(count)
        } else {
            index.clamp(0, count - 1)
        };
        self.points[index as usize]
    }

    /// Seconds for going along it once.
    pub fn seconds(&self, course: &Course) -> f32 {
        course.length() / self.speed.max(0.05)
    }

    /// Where the walker is after some time, and which way it looks, in degrees.
    pub fn at_time(&self, course: &Course, time: f32) -> (Point, f32) {
        let once = self.seconds(course);
        let there = once + self.wait;
        if self.round {
            let gone = (time.rem_euclid(there) - self.wait).max(0.0);
            return course.at(gone * self.speed);
        }
        let now = time.rem_euclid(2.0 * there);
        if now < there {
            course.at(now * self.speed)
        } else {
            let (place, heading) = course.at(course.length() - (now - there) * self.speed);
            (place, heading + 180.0)
        }
    }
}

impl Course {
    fn go_to(&mut self, place: Point) {
        let last = self.stops[self.stops.len() - 1];
        self.stops.push(Stop {
            place,
            along: last.along + distance(last.place, place),
        });
    }

    pub fn length(&self) -> f32 {
        self.stops.last().map_or(0.0, |stop| stop.along)
    }

    /// The place some metres from the start, and which way the course goes there.
    pub fn at(&self, along: f32) -> (Point, f32) {
        let last = self.stops.len().saturating_sub(1);
        let next = self
            .stops
            .partition_point(|stop| stop.along < along)
            .clamp(1.min(last), last);
        let Some((from, to)) = self
            .stops
            .get(next.saturating_sub(1))
            .zip(self.stops.get(next))
        else {
            return (Point::default(), 0.0);
        };
        let length = (to.along - from.along).max(f32::EPSILON);
        let share = ((along - from.along) / length).clamp(0.0, 1.0);
        let place = Point::new(
            mix(from.place.x, to.place.x, share),
            mix(from.place.y, to.place.y, share),
        );
        let heading = (to.place.y - from.place.y).atan2(to.place.x - from.place.x);
        (place, heading.to_degrees())
    }

    /// The nearest place on the course: how far along it is, and how far away.
    pub fn nearest(&self, place: Point) -> (f32, f32) {
        self.stops
            .iter()
            .map(|stop| (stop.along, distance(stop.place, place)))
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .unwrap_or((0.0, f32::MAX))
    }

    pub fn walk(&self, land: &Land) -> Walk {
        let mut walk = Walk::default();
        for pair in self.stops.windows(2) {
            let rise = land.at(pair[1].place) - land.at(pair[0].place);
            walk.up += rise.max(0.0);
            walk.down += (-rise).max(0.0);
        }
        for stop in &self.stops {
            let steepness = self.steepness(land, stop.along);
            if steepness > walk.steepest.0 {
                walk.steepest = (steepness, stop.along);
            }
        }
        walk
    }

    /// How steep the way is some metres from the start, up or down, in degrees.
    pub fn steepness(&self, land: &Land, along: f32) -> f32 {
        const REACH: f32 = 7.0;
        let (from, to) = (self.at(along - REACH).0, self.at(along + REACH).0);
        let across = distance(from, to);
        if across < 1.0 {
            return 0.0;
        }
        ((land.at(to) - land.at(from)).abs() / across)
            .atan()
            .to_degrees()
    }

    /// The stretches that are too steep, from and to.
    pub fn too_steep(&self, land: &Land) -> Vec<(f32, f32)> {
        let mut stretches: Vec<(f32, f32)> = Vec::new();
        for pair in self.stops.windows(2) {
            let (from, to) = (pair[0].along, pair[1].along);
            if self.steepness(land, (from + to) / 2.0) < TOO_STEEP {
                continue;
            }
            match stretches.last_mut() {
                Some(last) if from - last.1 < 0.01 => last.1 = to,
                _ => stretches.push((from, to)),
            }
        }
        stretches
    }
}

pub fn distance(from: Point, to: Point) -> f32 {
    (to.x - from.x).hypot(to.y - from.y)
}

/// A place between the two middle ones of four points, on a curve that goes through all of them.
fn between([before, from, to, after]: [Point; 4], share: f32) -> Point {
    let blend = |a: f32, b: f32, c: f32, d: f32| {
        let (square, cube) = (share * share, share * share * share);
        0.5 * (2.0 * b
            + (c - a) * share
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * square
            + (3.0 * b - a - 3.0 * c + d) * cube)
    };
    Point::new(
        blend(before.x, from.x, to.x, after.x),
        blend(before.y, from.y, to.y, after.y),
    )
}
