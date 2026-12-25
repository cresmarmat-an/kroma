//! Cuts one shape out of another, with room around it and soft corners where the two edges meet.

mod edge;
mod grid;
mod joints;

use std::rc::Rc;

use super::{Path, Step};
use crate::geometry::{Area, Point};
use crate::hash::FastMap;
use edge::Edge;
use grid::{CELL, Cell, DIAGONAL, Side};
use joints::{Joints, Run};

impl Path {
    /**
        Makes room for a shape: everything closer to it than `gap` goes. Where the edge of the cut
        meets the edge of this path, one runs softly into the other, over a corner about as round
        as a circle of radius `lip`.

        The shape can lie anywhere. Inside this path it leaves a hole, on an edge it leaves a bay,
        and strips too thin for round corners go away by themselves. A small move of the shape
        makes only a small change, so a cut can follow something that is dragged.

        ```
        use kroma_core::geometry::{Area, Point};
        use kroma_core::path::Path;

        let panel = Path::rounded(Area::new(0.0, 0.0, 200.0, 100.0), [16.0; 4]);
        let button = Path::circle((200.0, 50.0), 20.0);
        let with_room = panel.cut(&button, 8.0, 12.0);
        let beside_button = Point::new(175.0, 50.0);
        assert!(panel.contains(beside_button) && !with_room.contains(beside_button));
        ```

        The lines of either path should not cross each other.
    */
    pub fn cut(&self, shape: &Path, gap: f32, lip: f32) -> Self {
        let lip = lip.max(0.0);
        let near = shape.reach().grow(gap.max(0.0) + lip + EDGE_OF_CHANGE);
        let numbers = [near.x, near.y, near.width, near.height, gap, lip];
        let is_apart = !near.meets(self.reach());
        if is_apart || shape.is_empty() || !numbers.iter().all(|number| number.is_finite()) {
            return self.clone();
        }
        let mut cut = Cut {
            base: Edge::new(self, near.grow(lip + CELL * 2.0)),
            shape: Edge::new(shape, near),
            gap,
            lip,
            near,
            gaps: FastMap::default(),
            heights: FastMap::default(),
        };
        let mut joints = Joints::default();
        let mut whole = Vec::new();
        for part in cut.base.parts.clone() {
            cut.keep(part, &mut joints, &mut whole);
        }
        cut.trace(&mut joints);
        if joints.is_empty() && whole.len() == cut.base.parts.len() {
            return self.clone();
        }
        whole.extend(joints.into_loops());
        Self::from_loops(&whole)
    }

    /// Closed parts, one inside the other or side by side, whichever way each of them runs.
    fn from_loops(loops: &[Vec<Point>]) -> Self {
        let mut steps = Vec::with_capacity(loops.iter().map(|points| points.len() + 1).sum());
        for points in loops {
            let Some((first, rest)) = points.split_first() else {
                continue;
            };
            steps.push(Step::Move(*first));
            steps.extend(rest.iter().map(|point| Step::Line(*point)));
            steps.push(Step::Close);
        }
        Self {
            steps: Rc::new(steps),
            even_odd: true,
        }
    }
}

/**
    One cut being worked out. What is left is where `height` is below zero. Far from the shape that
    is the same as inside the base, so the edge of the base is kept there as it is. Only the cells
    of a fine grid that the shape changes are searched for the new edge.
*/
struct Cut {
    base: Edge,
    shape: Edge,
    gap: f32,
    lip: f32,
    /// Nothing outside this changes.
    near: Area,
    /// How far the corners of cells are inside the gap.
    gaps: FastMap<Cell, f32>,
    /// The height at the corners of cells.
    heights: FastMap<Cell, f32>,
}

/// A changed cell begins at most a diagonal away from where anything changes, and is one cell wide.
const EDGE_OF_CHANGE: f32 = DIAGONAL + CELL + SLACK;
/// How fast the height can rise, compared to the distance. Where both edges run the same way.
const STEEPEST: f32 = std::f32::consts::SQRT_2;
/// Room for what rounding numbers leaves behind.
const SLACK: f32 = 0.1;
/// Cells are looked at in squares of this many first, and most are left out at once.
const COARSEST: i32 = 16;

impl Cut {
    /// Above zero for what is cut away. Close to the edge it is about the distance to it.
    fn height(&self, point: Point) -> f32 {
        self.blend(self.base.distance(point), self.within_gap(point))
    }

    /// Joins two edges, given how far a point is outside the base and inside the gap.
    fn blend(&self, outside: f32, within_gap: f32) -> f32 {
        if within_gap <= -self.lip {
            return outside.max(within_gap);
        }
        // A round corner: far from it, only the closer of the two edges counts.
        let over = |distance: f32| (self.lip + distance).max(0.0);
        outside.max(within_gap).min(-self.lip) + over(outside).hypot(over(within_gap))
    }

    /// How far a point is inside the room around the shape. Below zero outside of it.
    fn within_gap(&self, point: Point) -> f32 {
        self.gap - self.shape.distance(point)
    }

    fn gap_at(&mut self, corner: Cell) -> f32 {
        if let Some(known) = self.gaps.get(&corner) {
            return *known;
        }
        let within_gap = self.within_gap(corner.corner());
        self.gaps.insert(corner, within_gap);
        within_gap
    }

    fn height_at(&mut self, corner: Cell) -> f32 {
        if let Some(known) = self.heights.get(&corner) {
            return *known;
        }
        let within_gap = self.gap_at(corner);
        let height = self.blend(self.base.distance(corner.corner()), within_gap);
        self.heights.insert(corner, height);
        height
    }

    /// Whether the shape can change the edge in a cell.
    fn is_changed(&mut self, cell: Cell) -> bool {
        self.gap_at(cell) > -self.lip - DIAGONAL
    }

    /// Keeps what the shape doesn't change of one closed part of the base.
    fn keep(&mut self, part: Vec<Point>, joints: &mut Joints, whole: &mut Vec<Vec<Point>>) {
        let mut runs: Vec<Run> = Vec::new();
        let mut run = Some(Run::default());
        let ends = part.iter().copied().skip(1).chain(part.first().copied());
        for (index, (from, to)) in part.iter().copied().zip(ends).enumerate() {
            let is_far = !Area::around(&[from, to]).meets(self.near);
            if index == 0 && !is_far && self.is_changed(Cell::at(from)) {
                run = None;
            }
            if let Some(run) = &mut run {
                run.points.push(from);
            }
            if is_far {
                continue;
            }
            for (cell, entered) in grid::cells_along(from, to) {
                let Some((knot, place)) = entered else {
                    continue;
                };
                match (self.is_changed(cell), run.take()) {
                    (true, Some(mut ended)) => {
                        ended.end = Some(knot);
                        joints.place(knot, place);
                        runs.push(ended);
                    }
                    (false, None) => {
                        joints.place(knot, place);
                        run = Some(Run {
                            start: Some(knot),
                            ..Run::default()
                        });
                    }
                    (_, unchanged) => run = unchanged,
                }
            }
        }
        match run {
            Some(run) if runs.is_empty() && run.start.is_none() => whole.push(run.points),
            // The part began in the middle of a run.
            Some(mut last) if runs.first().is_some_and(|first| first.start.is_none()) => {
                let first = &mut runs[0];
                last.points.append(&mut first.points);
                last.end = first.end;
                *first = last;
            }
            Some(last) => runs.push(last),
            None => {}
        }
        for run in runs {
            joints.join(run);
        }
    }

    /// Finds the new edge in the cells that the shape changes.
    fn trace(&mut self, joints: &mut Joints) {
        let (first, last) = (
            Cell::at(Point::new(self.near.x, self.near.y)),
            Cell::at(Point::new(self.near.right(), self.near.bottom())),
        );
        for row in (first.row..=last.row).step_by(COARSEST as usize) {
            for column in (first.column..=last.column).step_by(COARSEST as usize) {
                self.search(Cell { column, row }, COARSEST, joints);
            }
        }
    }

    /// Looks for the edge in a square of cells, leaving out quarters that it can't be in.
    fn search(&mut self, first: Cell, side: i32, joints: &mut Joints) {
        if side == 1 {
            if self.is_changed(first) {
                self.cross(first, joints);
            }
            return;
        }
        let half = side / 2;
        let middle = first.moved(half, half);
        let reach = DIAGONAL * half as f32;
        let within_gap = self.gap_at(middle);
        let rise = reach * STEEPEST + SLACK;
        // The height is never below what is in the gap, so most of the base can be left alone.
        if within_gap < -self.lip - reach - DIAGONAL
            || within_gap > rise
            || self.height_at(middle).abs() > rise
        {
            return;
        }
        for (right, down) in [(0, 0), (half, 0), (0, half), (half, half)] {
            self.search(first.moved(right, down), half, joints);
        }
    }

    /// Joins the places where the edge enters and leaves one cell.
    fn cross(&mut self, cell: Cell, joints: &mut Joints) {
        let corners = cell
            .corners()
            .map(|corner| (corner, self.height_at(corner)));
        let crossed = |side: usize| {
            let (from, to) = (corners[side], corners[(side + 1) % corners.len()]);
            ((from.1 < 0.0) != (to.1 < 0.0)).then_some(side)
        };
        let sides: Vec<usize> = (0..corners.len()).filter_map(crossed).collect();
        let pairs: &[(usize, usize)] = match sides[..] {
            [one, other] => &[(one, other)],
            [_, _, _, _] => {
                // Two corners across from each other are left. The middle says if they touch.
                let first_is_left = corners[0].1 < 0.0;
                let middle_is_left = self.height(cell.center()) < 0.0;
                if first_is_left == middle_is_left {
                    &[(0, 1), (2, 3)]
                } else {
                    &[(3, 0), (1, 2)]
                }
            }
            _ => return,
        };
        let knots = cell.knots();
        for side in sides {
            let (from, to) = (corners[side], corners[(side + 1) % corners.len()]);
            if !joints.is_placed(knots[side]) {
                let place = self.zero_between(knots[side].side, from, to);
                joints.place(knots[side], place);
            }
        }
        for (one, other) in pairs {
            joints.join(Run::between(knots[*one], knots[*other]));
        }
    }

    /// Where the height is zero on one side of a cell.
    fn zero_between(&self, side: Side, from: (Cell, f32), to: (Cell, f32)) -> Point {
        let start = from.0.corner();
        let end = to.0.corner();
        let at = |share: f32| match side {
            Side::Top => Point::new(start.x + (end.x - start.x) * share, start.y),
            Side::Left => Point::new(start.x, start.y + (end.y - start.y) * share),
        };
        /*
            The height is nearly straight over such a short way. So a guess along it is close, and
            a second one from there is exact.
        */
        let guess =
            |low: (f32, f32), high: (f32, f32)| low.0 + (high.0 - low.0) * low.1 / (low.1 - high.1);
        let (low, high) = ((0.0, from.1), (1.0, to.1));
        let share = guess(low, high);
        let closer = (share, self.height(at(share)));
        at(match (closer.1 < 0.0) == (low.1 < 0.0) {
            true => guess(closer, high),
            false => guess(low, closer),
        })
    }
}

#[cfg(test)]
mod tests;
