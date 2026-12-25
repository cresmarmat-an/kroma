//! Puts pieces of edges together until every one of them is closed.

use super::grid::Knot;
use crate::geometry::Point;
use crate::hash::FastMap;

/// A piece of an edge between two knots.
#[derive(Debug, Default)]
pub(super) struct Run {
    pub start: Option<Knot>,
    /// What is between the knots.
    pub points: Vec<Point>,
    pub end: Option<Knot>,
}

impl Run {
    /// A straight line from one knot to another.
    pub fn between(start: Knot, end: Knot) -> Self {
        Self {
            start: Some(start),
            points: Vec::new(),
            end: Some(end),
        }
    }
}

/// The knots of all edges, and what runs between them.
#[derive(Default)]
pub(super) struct Joints {
    places: FastMap<Knot, Point>,
    runs: Vec<Option<Run>>,
    /// The runs that end at each knot.
    meeting: FastMap<Knot, Vec<usize>>,
}

/// Points closer together than this are one, in logical pixels.
const SAME: f32 = 0.05;

impl Joints {
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    pub fn is_placed(&self, knot: Knot) -> bool {
        self.places.contains_key(&knot)
    }

    pub fn place(&mut self, knot: Knot, place: Point) {
        self.places.insert(knot, place);
    }

    /// Adds a run. One without knots at both ends can't be joined, and is left out.
    pub fn join(&mut self, run: Run) {
        if let (Some(start), Some(end)) = (run.start, run.end) {
            let index = self.runs.len();
            for knot in [start, end] {
                self.meeting.entry(knot).or_default().push(index);
            }
            self.runs.push(Some(run));
        }
    }

    /// Follows the runs from knot to knot, until nothing is left.
    pub fn into_loops(mut self) -> Vec<Vec<Point>> {
        let mut loops = Vec::new();
        for index in 0..self.runs.len() {
            let Some(first) = self.runs[index].take() else {
                continue;
            };
            let mut points = Vec::new();
            let mut next = first.start.zip(Some(first));
            while let Some((knot, run)) = next {
                points.extend(self.places.get(&knot));
                let far_end = if run.start == Some(knot) {
                    points.extend(run.points);
                    run.end
                } else {
                    points.extend(run.points.into_iter().rev());
                    run.start
                };
                next = far_end.and_then(|knot| Some((knot, self.take_run_at(knot)?)));
            }
            thin_out(&mut points);
            if points.len() > 2 {
                loops.push(points);
            }
        }
        loops
    }

    fn take_run_at(&mut self, knot: Knot) -> Option<Run> {
        let meeting = self.meeting.get(&knot)?;
        meeting.iter().find_map(|index| self.runs[*index].take())
    }
}

/// Takes out points that lie on top of the one before.
fn thin_out(points: &mut Vec<Point>) {
    let is_same = |one: Point, other: Point| (one.x - other.x).hypot(one.y - other.y) < SAME;
    points.dedup_by(|next, kept| is_same(*next, *kept));
    while points.len() > 1 && is_same(points[0], points[points.len() - 1]) {
        points.pop();
    }
}
