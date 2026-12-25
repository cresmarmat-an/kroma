//! The fine grid on which a new edge is found. It never moves, so what doesn't change stays still.

use crate::geometry::Point;

/// The side of a cell, in logical pixels. A line this short can't be told from a curve.
pub(super) const CELL: f32 = 2.0;
/// From one corner of a cell to the one across from it.
pub(super) const DIAGONAL: f32 = CELL * std::f32::consts::SQRT_2;
/// Straight edges mostly lie on whole pixels. The grid lies beside them, so none runs along it.
const ASIDE: f64 = 0.2371;

/// One cell, or the corner at its top left.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Cell {
    pub column: i32,
    pub row: i32,
}

/// Which side of a cell. The other two belong to its neighbors.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Side {
    Top,
    Left,
}

/// One side of one cell, where an edge crosses it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Knot {
    pub cell: Cell,
    pub side: Side,
}

impl Cell {
    /// The cell a point is in.
    pub fn at(point: Point) -> Self {
        Self {
            column: onto_grid(f64::from(point.x)).floor() as i32,
            row: onto_grid(f64::from(point.y)).floor() as i32,
        }
    }

    pub fn moved(self, right: i32, down: i32) -> Self {
        Self {
            column: self.column + right,
            row: self.row + down,
        }
    }

    /// Its top left corner.
    pub fn corner(self) -> Point {
        Point::new(
            off_grid(f64::from(self.column)) as f32,
            off_grid(f64::from(self.row)) as f32,
        )
    }

    pub fn center(self) -> Point {
        let corner = self.corner();
        Point::new(corner.x + CELL / 2.0, corner.y + CELL / 2.0)
    }

    /// Its corners clockwise from the top left.
    pub fn corners(self) -> [Self; 4] {
        [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(right, down)| self.moved(right, down))
    }

    /// Its sides, each following the corner with the same number.
    pub fn knots(self) -> [Knot; 4] {
        let knot = |cell, side| Knot { cell, side };
        [
            knot(self, Side::Top),
            knot(self.moved(1, 0), Side::Left),
            knot(self.moved(0, 1), Side::Top),
            knot(self, Side::Left),
        ]
    }
}

fn onto_grid(length: f64) -> f64 {
    length / f64::from(CELL) - ASIDE
}

fn off_grid(line: f64) -> f64 {
    (line + ASIDE) * f64::from(CELL)
}

/// The cells on a straight way, each with the side it is entered through and where.
pub(super) fn cells_along(from: Point, to: Point) -> Vec<(Cell, Option<(Knot, Point)>)> {
    let start = [f64::from(from.x), f64::from(from.y)].map(onto_grid);
    let end = [f64::from(to.x), f64::from(to.y)].map(onto_grid);
    let along = [end[0] - start[0], end[1] - start[1]];

    // Every line of the grid on the way, with how far along the way it is.
    let mut lines: Vec<(f64, usize)> = Vec::new();
    for axis in 0..2 {
        let (low, high) = (start[axis].min(end[axis]), start[axis].max(end[axis]));
        let mut line = low.floor() + 1.0;
        while line <= high {
            lines.push(((line - start[axis]) / along[axis], axis));
            line += 1.0;
        }
    }
    lines.sort_unstable_by(|one, other| one.0.total_cmp(&other.0));

    let mut cell = Cell::at(from);
    let mut cells = vec![(cell, None)];
    for (share, axis) in lines {
        let forward = along[axis] > 0.0;
        let step = if forward { 1 } else { -1 };
        let next = if axis == 0 {
            cell.moved(step, 0)
        } else {
            cell.moved(0, step)
        };
        let knot = Knot {
            // The side between two cells belongs to the one further right or down.
            cell: if forward { next } else { cell },
            side: if axis == 0 { Side::Left } else { Side::Top },
        };
        let place = Point::new(
            from.x + (to.x - from.x) * share as f32,
            from.y + (to.y - from.y) * share as f32,
        );
        cells.push((next, Some((knot, place))));
        cell = next;
    }
    cells
}
