//! The water in front of the big photo: real waves on a grid, which run, cross and bounce back.

use kroma::{Area, Grid, Path, Point};

/// The side of a cell, in the units of the sheet.
const CELL: f32 = 5.8;
/// How far waves run in a second.
const SPEED: f32 = 250.0;
/// The grid moves in steps of this many seconds, however fast the screen is.
const STEP: f32 = 1.0 / 120.0;
/// After a stall, the water skips time instead of catching up with it.
const MOST_STEPS: u32 = 6;
/// What is left of a wave after a second.
const LASTING: f32 = 0.42;
/// How fast the smallest waves smooth out. It keeps the water from looking grainy.
const THICK: f32 = 0.09;
/// Waves lower than this can't be seen any more.
const FLAT: f32 = 0.004;

/// Something round that waves can't go through.
#[derive(Clone, Copy, PartialEq)]
pub struct Disc {
    pub middle: Point,
    pub radius: f32,
}

pub struct Water {
    area: Area,
    columns: usize,
    rows: usize,
    now: Vec<f32>,
    before: Vec<f32>,
    /// Cells outside the panel.
    walls: Vec<bool>,
    /// The same with the button in the way.
    blocked: Vec<bool>,
    disc: Option<Disc>,
    owed: f32,
}

impl Water {
    /// Still water over an area, in a basin of any form.
    pub fn new(area: Area, basin: &Path) -> Self {
        let columns = (area.width / CELL).ceil() as usize;
        let rows = (area.height / CELL).ceil() as usize;
        let mut water = Self {
            area,
            columns,
            rows,
            now: vec![0.0; columns * rows],
            before: vec![0.0; columns * rows],
            walls: Vec::new(),
            blocked: Vec::new(),
            disc: None,
            owed: 0.0,
        };
        let outline = basin.clone();
        water.walls = (0..columns * rows)
            .map(|index| !outline.contains(water.place(index)))
            .collect();
        water.blocked = water.walls.clone();
        water
    }

    /// The middle of a cell on the sheet.
    fn place(&self, index: usize) -> Point {
        let (column, row) = (index % self.columns, index / self.columns);
        Point::new(
            self.area.x + (column as f32 + 0.5) / self.columns as f32 * self.area.width,
            self.area.y + (row as f32 + 0.5) / self.rows as f32 * self.area.height,
        )
    }

    /// Pushes the water down or up around a point. `force` is about the height of the wave.
    pub fn touch(&mut self, point: Point, radius: f32, force: f32) {
        self.each_near(point, radius, |water, index, far| {
            let share = 1.0 - (far / radius).powi(2);
            water.now[index] += force * share * share;
        });
    }

    /**
        Puts the round button somewhere else. Water piles up in front of it and sinks behind it,
        as at the bow and the stern of a boat.
    */
    pub fn push(&mut self, disc: Disc, moved: Point) {
        const RIM: f32 = 46.0;
        if self.disc != Some(disc) {
            self.disc = Some(disc);
            self.blocked.copy_from_slice(&self.walls);
            self.each_near(disc.middle, disc.radius, |water, index, _| {
                water.blocked[index] = true;
                (water.now[index], water.before[index]) = (0.0, 0.0);
            });
        }
        let far = moved.x.hypot(moved.y);
        if far < 0.05 {
            return;
        }
        self.each_near(
            disc.middle,
            disc.radius + RIM,
            |water, index, from_middle| {
                if from_middle <= disc.radius {
                    return;
                }
                let place = water.place(index);
                let ahead = ((place.x - disc.middle.x) * moved.x
                    + (place.y - disc.middle.y) * moved.y)
                    / (from_middle * far);
                let share = 1.0 - (from_middle - disc.radius) / RIM;
                water.now[index] += ahead * share * share * far.min(20.0) * 0.016;
            },
        );
    }

    fn each_near(
        &mut self,
        middle: Point,
        radius: f32,
        mut work: impl FnMut(&mut Self, usize, f32),
    ) {
        let onto = |length: f32, cells: usize, whole: f32| length / whole * cells as f32;
        let column = |x: f32| onto(x - self.area.x, self.columns, self.area.width);
        let row = |y: f32| onto(y - self.area.y, self.rows, self.area.height);
        let within = |low: f32, high: f32, most: usize| {
            low.floor().clamp(0.0, most as f32) as usize
                ..high.ceil().clamp(0.0, most as f32) as usize
        };
        let columns = within(
            column(middle.x - radius),
            column(middle.x + radius),
            self.columns,
        );
        for row in within(row(middle.y - radius), row(middle.y + radius), self.rows) {
            for column in columns.clone() {
                let index = row * self.columns + column;
                let place = self.place(index);
                let far = (place.x - middle.x).hypot(place.y - middle.y);
                if far <= radius && !self.walls[index] {
                    work(self, index, far);
                }
            }
        }
    }

    /// Lets time pass.
    pub fn run(&mut self, seconds: f32) {
        self.owed = (self.owed + seconds).min(STEP * MOST_STEPS as f32);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.step();
        }
        self.level();
    }

    /// Whatever pushed the water also left it a little higher or lower everywhere. It sinks back.
    fn level(&mut self) {
        let water = self
            .now
            .iter()
            .zip(&self.blocked)
            .filter(|(_, blocked)| !**blocked);
        let (sum, count) = water.fold((0.0, 0.0), |(sum, count), (height, _)| {
            (sum + height, count + 1.0)
        });
        let mean = sum / f32::max(count, 1.0);
        for (height, blocked) in self
            .now
            .iter_mut()
            .chain(&mut self.before)
            .zip(self.blocked.iter().cycle())
        {
            if !blocked {
                *height -= mean;
            }
        }
    }

    fn step(&mut self) {
        let share = (SPEED * STEP / CELL).powi(2) + THICK;
        let kept = LASTING.powf(STEP);
        for row in 0..self.rows {
            for column in 0..self.columns {
                let index = row * self.columns + column;
                if self.blocked[index] {
                    continue;
                }
                let own = self.now[index];
                let speed = (own - self.before[index]) * kept;
                self.before[index] =
                    own + speed + (self.around(&self.now, column, row) - own) * 4.0 * share;
            }
        }
        std::mem::swap(&mut self.now, &mut self.before);
    }

    /**
        The mean of the eight cells around one. The ones at the corners count a quarter, so waves
        run as fast slantwise as straight. A wall holds the water beside it as high as it is there,
        and that sends waves back.
    */
    fn around(&self, heights: &[f32], column: usize, row: usize) -> f32 {
        let own = row * self.columns + column;
        let at = |right: isize, down: isize| {
            let (x, y) = (
                column.wrapping_add_signed(right),
                row.wrapping_add_signed(down),
            );
            let index = y.wrapping_mul(self.columns).wrapping_add(x);
            let is_water = x < self.columns && y < self.rows && !self.blocked[index];
            heights[if is_water { index } else { own }]
        };
        let straight = at(-1, 0) + at(1, 0) + at(0, -1) + at(0, 1);
        let slanted = at(-1, -1) + at(1, -1) + at(-1, 1) + at(1, 1);
        straight * 0.2 + slanted * 0.05
    }

    /// Whether nothing can be seen moving.
    pub fn is_flat(&self) -> bool {
        let still = |heights: &[f32]| heights.iter().all(|height| height.abs() < FLAT);
        still(&self.now) && still(&self.before)
    }

    /// Slope and height of every cell, for the shader. The slope is per unit of the sheet.
    pub fn grid(&self) -> Grid {
        let (columns, rows) = (self.columns, self.rows);
        // The smallest waves of the grid look like cloth, so they are left out.
        let mut heights = self.now.clone();
        for _ in 0..3 {
            heights = (0..columns * rows)
                .map(|index| {
                    if self.blocked[index] {
                        return 0.0;
                    }
                    let around = self.around(&heights, index % columns, index / columns);
                    (heights[index] + around) / 2.0
                })
                .collect();
        }
        let at = |column: usize, row: usize, own: usize| {
            let index = row * columns + column;
            heights[if self.blocked[index] { own } else { index }]
        };
        Grid::from_fn(columns as u32, rows as u32, |column, row| {
            let (column, row) = (column as usize, row as usize);
            let own = row * columns + column;
            // Behind a wall there is no slope, or the panel would get a bright edge.
            if self.blocked[own] {
                return [0.0; 4];
            }
            let across = at((column + 1).min(columns - 1), row, own)
                - at(column.saturating_sub(1), row, own);
            let down =
                at(column, (row + 1).min(rows - 1), own) - at(column, row.saturating_sub(1), own);
            [
                across / (CELL * 2.0),
                down / (CELL * 2.0),
                heights[own],
                0.0,
            ]
        })
    }
}
