//! Finds the lines along which the ground has one height, and the parts that lie above it.

use kroma::{Path, Point};

use crate::land::{Land, STEP};

/// A part of the net: its first and last corner in both directions.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub columns: (usize, usize),
    pub rows: (usize, usize),
}

/// How much of a part lies above a height.
pub enum Cover {
    None,
    All,
    Some(Path),
}

/// One square of the net, from its top left corner clockwise.
struct Square {
    corners: [(Point, f32); 4],
}

impl Square {
    fn new(land: &Land, column: usize, row: usize) -> Self {
        let corner = |across: usize, down: usize| {
            let (column, row) = (column + across, row + down);
            let place = Point::new(column as f32 * STEP, row as f32 * STEP);
            (place, land.corner(column, row))
        };
        Self {
            corners: [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)],
        }
    }

    /// The lowest and the highest corner.
    fn range(&self) -> (f32, f32) {
        self.corners
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), corner| {
                (low.min(corner.1), high.max(corner.1))
            })
    }

    fn is_above(&self, height: f32) -> bool {
        self.corners.iter().all(|corner| corner.1 >= height)
    }

    /// The outline of the part above a height, and which of its points lie on the line itself.
    fn above(&self, height: f32) -> Vec<(Point, bool)> {
        let mut outline = Vec::with_capacity(6);
        for (index, &(place, own)) in self.corners.iter().enumerate() {
            let (next_place, next) = self.corners[(index + 1) % 4];
            if own >= height {
                outline.push((place, false));
            }
            if (own >= height) != (next >= height) {
                let share = (height - own) / (next - own);
                let crossing = Point::new(
                    place.x + (next_place.x - place.x) * share,
                    place.y + (next_place.y - place.y) * share,
                );
                outline.push((crossing, true));
            }
        }
        outline
    }
}

/// The lines of a part of the land, sorted by how they are drawn.
#[derive(Clone, Default)]
pub struct Lines {
    pub coast: Path,
    pub thin: Path,
    /// Every fifth line is stronger, so the eye can count.
    pub strong: Path,
}

/// Metres from one line to the next.
pub const BETWEEN_LINES: f32 = 5.0;
pub const LINES_TO_STRONG: i32 = 5;

/**
    All lines through a part of the land. `place` takes metres to where they are drawn, and
    `hidden` leaves out what a name or a number stands on.
*/
pub fn lines(
    land: &Land,
    part: Part,
    place: impl Fn(Point) -> Point,
    hidden: impl Fn(Point) -> bool,
) -> Lines {
    let mut lines = Lines::default();
    for row in part.rows.0..part.rows.1 {
        for column in part.columns.0..part.columns.1 {
            let square = Square::new(land, column, row);
            let (lowest, highest) = square.range();
            let first = (lowest / BETWEEN_LINES).floor().max(-1.0) as i32 + 1;
            let last = (highest / BETWEEN_LINES).floor() as i32;
            for number in first..=last {
                let path = match number {
                    0 => &mut lines.coast,
                    strong if strong % LINES_TO_STRONG == 0 => &mut lines.strong,
                    _ => &mut lines.thin,
                };
                let outline = square.above(number as f32 * BETWEEN_LINES);
                for (index, &(from, on_line)) in outline.iter().enumerate() {
                    let (to, also_on_line) = outline[(index + 1) % outline.len()];
                    // Two crossings in a row are joined by the line, a corner by the edge.
                    if on_line && also_on_line && !hidden(from) && !hidden(to) {
                        let so_far = std::mem::take(path);
                        *path = so_far.move_to(place(from)).line_to(place(to));
                    }
                }
            }
        }
    }
    lines
}

/// The part of the land above a height. Whole squares in a row become one box.
pub fn above(land: &Land, part: Part, height: f32, place: impl Fn(Point) -> Point) -> Cover {
    let mut path = Path::new();
    let mut whole = 0;
    let mut any = false;
    for row in part.rows.0..part.rows.1 {
        let mut run: Option<(usize, usize)> = None;
        for column in part.columns.0..part.columns.1 {
            let square = Square::new(land, column, row);
            if square.is_above(height) {
                whole += 1;
                run = Some(run.map_or((column, column + 1), |(first, _)| (first, column + 1)));
                continue;
            }
            if let Some(run) = run.take() {
                path = path.and(&stripe(run, row, &place));
            }
            let outline: Vec<Point> = square
                .above(height)
                .into_iter()
                .map(|(point, _)| place(point))
                .collect();
            if outline.len() > 2 {
                any = true;
                path = path.and(&Path::polygon(&outline));
            }
        }
        if let Some(run) = run {
            path = path.and(&stripe(run, row, &place));
        }
    }
    let squares = (part.rows.1 - part.rows.0) * (part.columns.1 - part.columns.0);
    match whole {
        all if all == squares => Cover::All,
        0 if !any => Cover::None,
        _ => Cover::Some(path),
    }
}

fn stripe(run: (usize, usize), row: usize, place: impl Fn(Point) -> Point) -> Path {
    let corners = [
        (run.0, row),
        (run.1, row),
        (run.1, row + 1),
        (run.0, row + 1),
    ];
    let points =
        corners.map(|(column, row)| place(Point::new(column as f32 * STEP, row as f32 * STEP)));
    Path::polygon(&points)
}
