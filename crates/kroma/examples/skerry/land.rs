//! The shape of the ground: a height for every corner of a square net.

use kroma::Point;

pub const COLUMNS: usize = 301;
pub const ROWS: usize = 201;
/// Metres between two corners.
pub const STEP: f32 = 4.0;
pub const WIDTH: f32 = (COLUMNS - 1) as f32 * STEP;
pub const HEIGHT: f32 = (ROWS - 1) as f32 * STEP;

pub fn is_on_sheet(place: Point) -> bool {
    (0.0..=WIDTH).contains(&place.x) && (0.0..=HEIGHT).contains(&place.y)
}

const CENTIMETRES: f32 = 100.0;
const LOWEST: f32 = -90.0;
const HIGHEST: f32 = 240.0;

#[derive(Clone)]
pub struct Land {
    heights: Vec<f32>,
}

/// What a brush does to the ground.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Brush {
    Raise,
    Lower,
    Smooth,
}

/// The corners that a brush has changed, first and last ones included.
#[derive(Clone, Copy, Debug)]
pub struct Touched {
    pub columns: (usize, usize),
    pub rows: (usize, usize),
}

impl Land {
    /// Reads heights in centimetres, two bytes for each corner, row by row.
    pub fn read(file: &[u8]) -> Result<Self, String> {
        let heights: Vec<f32> = file
            .as_chunks::<2>()
            .0
            .iter()
            .map(|bytes| f32::from(i16::from_le_bytes(*bytes)) / CENTIMETRES)
            .collect();
        if heights.len() == COLUMNS * ROWS {
            Ok(Self { heights })
        } else {
            let (given, needed) = (heights.len(), COLUMNS * ROWS);
            Err(format!("the land has {given} heights and needs {needed}"))
        }
    }

    pub fn corner(&self, column: usize, row: usize) -> f32 {
        self.heights[row * COLUMNS + column]
    }

    /// The height at a place, in metres above the sea.
    pub fn at(&self, place: Point) -> f32 {
        let x = (place.x / STEP).clamp(0.0, (COLUMNS - 1) as f32 - 0.001);
        let y = (place.y / STEP).clamp(0.0, (ROWS - 1) as f32 - 0.001);
        let (column, row) = (x as usize, y as usize);
        let (across, down) = (x - column as f32, y - row as f32);
        let top = mix(
            self.corner(column, row),
            self.corner(column + 1, row),
            across,
        );
        let bottom = mix(
            self.corner(column, row + 1),
            self.corner(column + 1, row + 1),
            across,
        );
        mix(top, bottom, down)
    }

    /// Which way is up at a place, and how many metres it rises on each metre.
    pub fn rise(&self, place: Point) -> Point {
        let by = |x: f32, y: f32| self.at(Point::new(place.x + x, place.y + y));
        Point::new(
            (by(STEP, 0.0) - by(-STEP, 0.0)) / (2.0 * STEP),
            (by(0.0, STEP) - by(0.0, -STEP)) / (2.0 * STEP),
        )
    }

    /// Works on the ground around a place. `strength` is in metres for raising and lowering.
    pub fn brush(&mut self, brush: Brush, center: Point, radius: f32, strength: f32) -> Touched {
        let span = |middle: f32, corners: usize| {
            let last = (corners - 1) as f32;
            let first = ((middle - radius) / STEP).floor().clamp(0.0, last);
            let end = ((middle + radius) / STEP).ceil().clamp(0.0, last);
            (first as usize, end as usize)
        };
        let touched = Touched {
            columns: span(center.x, COLUMNS),
            rows: span(center.y, ROWS),
        };
        let before = self.clone();
        for row in touched.rows.0..=touched.rows.1 {
            for column in touched.columns.0..=touched.columns.1 {
                let x = column as f32 * STEP - center.x;
                let y = row as f32 * STEP - center.y;
                let inside = 1.0 - (x * x + y * y) / (radius * radius);
                if inside <= 0.0 {
                    continue;
                }
                let share = inside * inside;
                let height = before.corner(column, row);
                let new = match brush {
                    Brush::Raise => height + strength * share,
                    Brush::Lower => height - strength * share,
                    Brush::Smooth => {
                        let goal = before.average_around(column, row);
                        mix(height, goal, (strength * share).min(1.0))
                    }
                };
                self.heights[row * COLUMNS + column] = new.clamp(LOWEST, HIGHEST);
            }
        }
        touched
    }

    fn average_around(&self, column: usize, row: usize) -> f32 {
        let columns = column.saturating_sub(1)..=(column + 1).min(COLUMNS - 1);
        let mut sum = 0.0;
        let mut count = 0.0;
        for row in row.saturating_sub(1)..=(row + 1).min(ROWS - 1) {
            for column in columns.clone() {
                sum += self.corner(column, row);
                count += 1.0;
            }
        }
        sum / count
    }

    /// Where water would run from a spring, down to the sea or into a hollow.
    pub fn stream(&self, spring: Point) -> Vec<Point> {
        const LONGEST: usize = 400;
        const PACE: f32 = 3.0;
        /// Water keeps some of its direction, so it doesn't turn in corners.
        const DRIFT: f32 = 0.45;
        let mut course = vec![spring];
        let mut place = spring;
        let mut heading = Point::default();
        for _ in 0..LONGEST {
            let rise = self.rise(place);
            heading.x = heading.x * DRIFT - rise.x * (1.0 - DRIFT);
            heading.y = heading.y * DRIFT - rise.y * (1.0 - DRIFT);
            let length = heading.x.hypot(heading.y);
            if length < 0.004 {
                break;
            }
            place.x += heading.x / length * PACE;
            place.y += heading.y / length * PACE;
            course.push(place);
            if self.at(place) < 0.0 {
                break;
            }
        }
        course
    }
}

pub fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}
