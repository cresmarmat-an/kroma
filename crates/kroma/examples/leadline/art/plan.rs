//! The dive site from above, as slabs of rock that fit into each other.

use kroma::{Area, Color, Fill, Painter, Path, Point, Shadow, WHITE, rgb};

use super::brush::{Dice, around, at, rounded, soft};
use crate::ink::YELLOW;

/// How far a picked slab is lifted.
const LIFT: f32 = 13.0;

/// A slab, with its corners and its middle.
#[derive(Clone)]
pub struct Slab {
    corners: Vec<Point>,
    pub middle: Point,
    pub shade: f32,
}

/// Cuts a box into slabs: each gets the ground that is closer to it than to any other.
pub fn slabs(area: Area, seeds: &[(f32, f32)], apart: f32) -> Vec<Slab> {
    let mut dice = Dice::new(17);
    let places: Vec<Point> = seeds
        .iter()
        .map(|(x, y)| at(area.x + x * area.width, area.y + y * area.height))
        .collect();
    let bounds = vec![
        at(area.x, area.y),
        at(area.right(), area.y),
        at(area.right(), area.bottom()),
        at(area.x, area.bottom()),
    ];
    places
        .iter()
        .enumerate()
        .map(|(index, own)| {
            let mut corners = bounds.clone();
            for (other_index, other) in places.iter().enumerate() {
                if other_index != index {
                    corners = nearer(&corners, *own, *other, apart);
                }
            }
            let count = corners.len().max(1) as f32;
            let sum = corners.iter().fold((0.0, 0.0), |sum, corner| {
                (sum.0 + corner.x, sum.1 + corner.y)
            });
            Slab {
                middle: at(sum.0 / count, sum.1 / count),
                corners,
                shade: dice.share(),
            }
        })
        .collect()
}

/// The part of an outline that is nearer to one point than to another, less half the gap.
fn nearer(corners: &[Point], own: Point, other: Point, apart: f32) -> Vec<Point> {
    let (x, y) = (other.x - own.x, other.y - own.y);
    let length = x.hypot(y).max(0.001);
    let limit = length / 2.0 - apart / 2.0;
    let far = |point: Point| ((point.x - own.x) * x + (point.y - own.y) * y) / length - limit;
    let mut kept = Vec::new();
    for (index, &corner) in corners.iter().enumerate() {
        let next = corners[(index + 1) % corners.len()];
        let (here, there) = (far(corner), far(next));
        if here <= 0.0 {
            kept.push(corner);
        }
        if (here <= 0.0) != (there <= 0.0) {
            let share = here / (here - there);
            kept.push(at(
                corner.x + (next.x - corner.x) * share,
                corner.y + (next.y - corner.y) * share,
            ));
        }
    }
    kept
}

impl Slab {
    /// Its outline with round corners, drawn in towards the middle by a share.
    pub fn outline(&self, size: f32) -> Path {
        // Corners that nearly touch would leave no room for a curve.
        let mut corners: Vec<Point> = Vec::new();
        for corner in &self.corners {
            let is_new = corners
                .last()
                .is_none_or(|last| (last.x - corner.x).hypot(last.y - corner.y) > 24.0);
            if is_new {
                corners.push(*corner);
            }
        }
        let put = |corner: &Point| {
            (
                self.middle.x + (corner.x - self.middle.x) * size,
                self.middle.y + (corner.y - self.middle.y) * size,
                13.0 * size,
            )
        };
        rounded(&corners.iter().map(put).collect::<Vec<_>>())
    }

    /// Its outline on top of the block, when it is lifted off the ground by a share.
    pub fn top(&self, lifted: f32) -> Path {
        self.outline(1.0).moved(0.0, -LIFT * lifted)
    }

    /// Draws the slab as a block of rock. `picked` goes from 0 to 1, and lifts it off the ground.
    pub fn draw(&self, paint: &mut Painter, picked: f32) {
        const THICK: f32 = 7.0;
        let lift = LIFT * picked;
        let rock = rgb(0x24282a).mix(rgb(0x34393b), self.shade);
        let top = rock.mix(YELLOW, picked);
        if picked > 0.0 {
            let bounds = self.outline(1.0).bounds();
            let shade = Shadow {
                color: rgb(0x000000).alpha(0.65 * picked),
                drop: 14.0,
                blur: 26.0,
            };
            paint.shadow(bounds.grow(-20.0), 40.0, shade);
        }
        let outline = self.outline(1.0).moved(0.0, -lift);
        let side = top.mix(rgb(0x000000), 0.55 - 0.13 * picked);
        for step in (0..=(THICK + lift * 0.35) as usize).rev() {
            paint.fill(&outline.clone().moved(0.0, step as f32), side);
        }
        paint.fill(&outline, Fill::gradient(top.mix(WHITE, 0.055), top, 70.0));
        // Lines of equal depth, closer and closer to the shallow middle.
        for (step, size) in [0.84, 0.68, 0.52, 0.36, 0.21].into_iter().enumerate() {
            let line = self.outline(size).moved(0.0, -lift);
            let color = WHITE.mix(rgb(0x5a3d00), picked);
            paint.stroke(
                &line,
                1.0,
                color.alpha(0.065 + 0.235 * picked - step as f32 * 0.006),
            );
        }
        paint.stroke(&outline, 1.0, WHITE.alpha(0.07 + 0.48 * picked));
    }
}

/// A place on the plan with a ring around it.
pub fn pin(paint: &mut Painter, place: Point, color: Color) {
    paint.fill(
        &Path::rounded(around(place, 34.0, 34.0), [0.0; 4]),
        soft(color.alpha(0.35)),
    );
    paint.circle(place, 6.5, rgb(0x121415));
    paint.stroke(&Path::circle(place, 6.5), 1.5, color);
    paint.circle(place, 3.0, color);
}
