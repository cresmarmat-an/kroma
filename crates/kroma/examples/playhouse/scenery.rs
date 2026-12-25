//! The stage of tonight's play, built from flat painted pieces as in a real theater: a storm, a
//! ship in it, and an old man on a rock who made it.

use std::f32::consts::TAU;

use kroma::{Area, Color, Painter, rgb};

use crate::hall::{Chair, ROW_DEPTH};
use crate::ink::{MAROON, NIGHT, ORANGE, PAPER, RED};
use crate::view::{Eyes, Place};

const DARK: Color = rgb(0x2a0714);
const DEEP_RED: Color = rgb(0xb01c17);
const STAGE_SIDE: Color = rgb(0x0b1730);
const BOARDS: Color = rgb(0x3a2338);
const BOARD_EDGE: Color = rgb(0x2a1830);
const SKY: [Color; 3] = [rgb(0x24406e), rgb(0x1c335c), NIGHT];
const CLOUD: [Color; 2] = [rgb(0x8fa6bd), rgb(0xc9d3da)];
const SEA: [Color; 4] = [rgb(0x1b4f73), rgb(0x23708a), rgb(0x2f9196), rgb(0x63b7a8)];
const FOAM: Color = rgb(0xf3ebe0);
const WOOD: Color = rgb(0x7a3b22);

/// The opening of the stage: half its width, and its height.
const OPENING: (f32, f32) = (4.9, 5.9);
/// How high everything hangs that goes up into the dark, so nobody sees its end.
const LOFT: f32 = 26.0;
const WALL: f32 = LOFT + 4.0;
/// How far behind the edge the painted sky hangs.
const BACK: f32 = 9.0;

/// The next chair in a row, and how much lower than the eyes the middle of a head is, in meters.
const CHAIR_WIDTH: f32 = 0.62;
const LOWER: f32 = 0.34;

/// Draws the stage, and the heads in front as far as they are `shown`. `time` moves the sea.
pub fn draw(paint: &mut Painter, eyes: &Eyes, time: f32, heads: &[Place], shown: f32) {
    let mut shape =
        |corners: &[Place], color: Color| paint.fill(&eyes.shape(corners.iter().copied()), color);
    let (half, height) = OPENING;
    // The dark behind the opening.
    shape(&block(-half, half, 0.0, height, 0.0), STAGE_SIDE);
    sky(&mut shape);
    floor(&mut shape);
    cloud(&mut shape, [-2.6, 5.1, 7.6], 1.25, CLOUD[0]);
    wave(&mut shape, 0, time);
    sides(&mut shape, 6.6);
    wave(&mut shape, 1, time);
    ship(&mut shape, time);
    wave(&mut shape, 2, time);
    sides(&mut shape, 4.2);
    cloud(&mut shape, [2.9, 5.0, 4.4], 1.5, CLOUD[1]);
    wave(&mut shape, 3, time);
    sides(&mut shape, 1.8);
    old_man(&mut shape);
    front(&mut shape);
    paint.faded(shown, |paint| people(paint, eyes, heads));
}

type Shape<'a> = dyn FnMut(&[Place], Color) + 'a;

/// A flat piece that stands across the stage.
fn flat(points: impl IntoIterator<Item = (f32, f32)>, depth: f32) -> Vec<Place> {
    points.into_iter().map(|(x, y)| [x, y, depth]).collect()
}

fn block(left: f32, right: f32, bottom: f32, top: f32, depth: f32) -> Vec<Place> {
    flat(
        [(left, bottom), (right, bottom), (right, top), (left, top)],
        depth,
    )
}

fn disc((x, y): (f32, f32), radius: f32, depth: f32) -> Vec<Place> {
    const SIDES: usize = 40;
    let turn = |side: usize| side as f32 / SIDES as f32 * TAU;
    flat(
        (0..SIDES).map(|side| (x + turn(side).cos() * radius, y + turn(side).sin() * radius)),
        depth,
    )
}

fn sky(shape: &mut Shape) {
    shape(&block(-9.0, 9.0, 0.0, LOFT, BACK), SKY[2]);
    for (index, reach) in [2.9, 1.95].into_iter().enumerate() {
        shape(&disc((1.2, 4.0), reach, BACK), SKY[1 - index]);
    }
    shape(&disc((1.2, 4.0), 1.05, BACK), PAPER);
}

fn floor(shape: &mut Shape) {
    let strip = |left: f32, right: f32| {
        [
            [left, 0.0, 0.0],
            [right, 0.0, 0.0],
            [right, 0.0, BACK],
            [left, 0.0, BACK],
        ]
    };
    shape(&strip(-9.0, 9.0), BOARDS);
    for board in -8..=8 {
        let x = board as f32 * 0.75;
        shape(&strip(x - 0.025, x + 0.025), BOARD_EDGE);
    }
}

/// The dark cloths that hide what waits beside the stage.
fn sides(shape: &mut Shape, depth: f32) {
    shape(&block(-12.0, -5.6, 0.0, LOFT, depth), STAGE_SIDE);
    shape(&block(5.6, 12.0, 0.0, LOFT, depth), STAGE_SIDE);
}

/// A painted cloud on two ropes.
fn cloud(shape: &mut Shape, [x, y, depth]: Place, size: f32, color: Color) {
    for rope in [-0.55, 0.6] {
        let rope = x + rope * size;
        shape(&block(rope - 0.018, rope + 0.018, y, LOFT, depth), CLOUD[0]);
    }
    let puffs = [
        (-0.75, 0.05, 0.32),
        (-0.3, 0.26, 0.42),
        (0.25, 0.2, 0.46),
        (0.75, 0.03, 0.3),
    ];
    for (across, up, radius) in puffs {
        shape(
            &disc((x + across * size, y + up * size), radius * size, depth),
            color,
        );
    }
    shape(
        &block(
            x - size * 0.75,
            x + size * 0.75,
            y - size * 0.27,
            y + size * 0.1,
            depth,
        ),
        color,
    );
}

/// How far back each row of the sea stands, how high, and how it moves.
const WAVES: [(f32, f32, f32); 4] = [
    (7.0, 1.5, 0.9),
    (5.8, 1.2, 1.7),
    (4.6, 0.95, 2.6),
    (3.3, 0.62, 3.9),
];
const WAVE_LENGTH: f32 = 1.7;

fn sway(row: usize, time: f32) -> f32 {
    let (_, _, start) = WAVES[row];
    (time * 0.9 + start).sin() * 0.34
}

fn wave(shape: &mut Shape, row: usize, time: f32) {
    let (depth, height, start) = WAVES[row];
    let moved = sway(row, time) + start;
    let crest = |lift: f32| {
        const STEPS: usize = 128;
        let mut line = vec![(-8.0, 0.0)];
        line.extend((0..=STEPS).map(|step| {
            let x = -8.0 + step as f32 / 8.0;
            // Steep on one side and long on the other, like a wave cut with a saw.
            let turn = (x + moved) / WAVE_LENGTH * TAU;
            let top = (turn + 0.75 * turn.sin()).sin();
            (x, height + top * 0.2 + lift)
        }));
        line.push((8.0, 0.0));
        flat(line, depth)
    };
    shape(&crest(0.09), FOAM);
    shape(&crest(0.0), SEA[row]);
}

fn ship(shape: &mut Shape, time: f32) {
    const DEPTH: f32 = 5.2;
    let tilt = (time * 0.7 + 0.6).sin() * 0.09 - 0.07;
    let middle = (-1.95 + sway(1, time) * 0.6, 1.25 + (time * 0.8).sin() * 0.1);
    let (sin, cos) = tilt.sin_cos();
    let mut piece = |points: &[(f32, f32)], color: Color| {
        let placed = points
            .iter()
            .map(|&(x, y)| (middle.0 + x * cos - y * sin, middle.1 + x * sin + y * cos));
        shape(&flat(placed, DEPTH), color);
    };
    let sail = |left: f32, right: f32, bottom: f32, top: f32| -> Vec<(f32, f32)> {
        let belly = |share: f32| (share * std::f32::consts::PI).sin();
        let side = |x: f32, bulge: f32| {
            (0..=10).map(move |step| {
                let share = step as f32 / 10.0;
                (x + belly(share) * bulge, bottom + (top - bottom) * share)
            })
        };
        side(right, 0.3)
            .chain(side(left, 0.16).collect::<Vec<_>>().into_iter().rev())
            .collect()
    };
    for (mast, top) in [(-0.55, 2.35), (0.5, 2.9), (1.25, 1.9)] {
        piece(
            &[
                (mast - 0.035, 0.3),
                (mast + 0.035, 0.3),
                (mast + 0.035, top),
                (mast - 0.035, top),
            ],
            WOOD,
        );
    }
    piece(&[(0.53, 2.9), (0.53, 2.62), (-0.05, 2.76)], RED);
    piece(&sail(-0.95, -0.2, 0.75, 1.45), FOAM);
    piece(&sail(-0.88, -0.28, 1.52, 2.15), FOAM);
    piece(&sail(0.0, 0.95, 0.72, 1.6), PAPER);
    piece(&sail(0.1, 0.85, 1.68, 2.45), FOAM);
    piece(&sail(1.05, 1.5, 0.8, 1.6), PAPER);
    piece(
        &[
            (-1.35, 0.62),
            (-1.2, 0.45),
            (1.3, 0.45),
            (1.45, 0.85),
            (1.85, 0.9),
            (1.5, 0.1),
            (1.2, -0.5),
            (-0.9, -0.5),
            (-1.2, 0.0),
        ],
        WOOD,
    );
    piece(
        &[(-1.27, 0.32), (1.55, 0.36), (1.5, 0.24), (-1.25, 0.2)],
        ORANGE,
    );
}

/// Prospero on his rock, with the staff that raised the storm.
fn old_man(shape: &mut Shape) {
    const DEPTH: f32 = 1.9;
    let at = |points: &[(f32, f32)]| flat(points.iter().map(|&(x, y)| (x + 2.75, y)), DEPTH);
    shape(
        &at(&[
            (-1.5, 0.0),
            (-1.15, 0.45),
            (-0.8, 0.5),
            (-0.55, 0.95),
            (0.35, 1.05),
            (0.75, 0.6),
            (1.2, 0.5),
            (1.6, 0.0),
        ]),
        STAGE_SIDE,
    );
    shape(
        &at(&[(-1.02, 0.96), (-0.96, 0.96), (-0.8, 3.15), (-0.86, 3.15)]),
        ORANGE,
    );
    // The cloak, blown to the right by his own wind.
    shape(
        &at(&[
            (-0.42, 0.95),
            (-0.3, 1.6),
            (-0.22, 2.0),
            (-0.88, 2.2),
            (-0.92, 2.36),
            (-0.16, 2.34),
            (0.12, 2.4),
            (0.3, 2.1),
            (0.62, 1.75),
            (1.15, 1.62),
            (0.85, 1.4),
            (1.0, 1.1),
            (0.55, 1.12),
            (0.3, 0.98),
        ]),
        RED,
    );
    // Hair and beard go with the wind too, behind the face and below it.
    shape(
        &at(&[
            (-0.16, 2.72),
            (0.0, 2.9),
            (0.2, 2.88),
            (0.42, 2.96),
            (0.38, 2.82),
            (0.68, 2.78),
            (0.4, 2.62),
            (0.56, 2.48),
            (0.24, 2.44),
            (0.0, 2.5),
        ]),
        FOAM,
    );
    shape(&flat(circle_points((2.75, 2.62), 0.19), DEPTH), PAPER);
    shape(
        &at(&[
            (-0.18, 2.53),
            (-0.04, 2.5),
            (0.1, 2.52),
            (0.2, 2.66),
            (0.24, 2.44),
            (0.42, 2.16),
            (0.2, 2.2),
            (0.12, 2.04),
            (-0.06, 2.22),
        ]),
        FOAM,
    );
}

fn circle_points((x, y): (f32, f32), radius: f32) -> impl Iterator<Item = (f32, f32)> {
    const SIDES: usize = 24;
    (0..SIDES).map(move |side| {
        let turn = side as f32 / SIDES as f32 * TAU;
        (x + turn.cos() * radius, y + turn.sin() * radius)
    })
}

/// The curtains and the wall around the stage.
fn front(shape: &mut Shape) {
    let (half, height) = OPENING;
    for side in [-1.0, 1.0] {
        // Each fold is a strip from the rail down to the tie and out again.
        const FOLDS: usize = 7;
        let edge = |fold: usize, y: f32| {
            let share = fold as f32 / FOLDS as f32;
            let gathered = ((y - 2.0) / 4.4).clamp(-0.45, 1.0);
            let width = 0.75 + gathered * gathered * 1.75;
            side * (half + 0.3 - share * width)
        };
        for fold in 0..FOLDS {
            const STEPS: usize = 28;
            let line = |fold: usize| {
                (0..=STEPS).map(move |step| {
                    let y = height + 0.9 - step as f32 / STEPS as f32 * (height + 0.9);
                    (edge(fold, y), y)
                })
            };
            let strip = line(fold).chain(line(fold + 1).collect::<Vec<_>>().into_iter().rev());
            shape(
                &flat(strip, 0.5),
                if fold % 2 == 0 { DEEP_RED } else { RED },
            );
        }
        let tie = [
            (edge(0, 2.0), 2.12),
            (edge(FOLDS, 2.0) - side * 0.05, 2.06),
            (edge(FOLDS, 2.0) - side * 0.05, 1.86),
            (edge(0, 2.0), 1.9),
        ];
        shape(&flat(tie, 0.45), ORANGE);
    }
    scallops(shape, 0.42, 0.62, ORANGE);
    scallops(shape, 0.4, 0.5, RED);

    let wall = |points: &[(f32, f32)]| flat(points.iter().copied(), 0.0);
    shape(
        &wall(&[(-20.0, -4.0), (-half, -4.0), (-half, WALL), (-20.0, WALL)]),
        MAROON,
    );
    shape(
        &wall(&[(half, -4.0), (20.0, -4.0), (20.0, WALL), (half, WALL)]),
        MAROON,
    );
    shape(
        &wall(&[
            (-half - 0.1, height),
            (half + 0.1, height),
            (half + 0.1, WALL),
            (-half - 0.1, WALL),
        ]),
        MAROON,
    );
    let band = |from: f32, to: f32, color: Color, shape: &mut Shape| {
        shape(
            &block(-half - to, -half - from, -0.02, height + to, -0.02),
            color,
        );
        shape(
            &block(half + from, half + to, -0.02, height + to, -0.02),
            color,
        );
        shape(
            &block(-half - to, half + to, height + from, height + to, -0.02),
            color,
        );
    };
    band(0.0, 0.34, ORANGE, shape);
    band(0.12, 0.2, MAROON, shape);
    shape(&block(-20.0, 20.0, -4.0, 0.0, -0.04), DARK);
    shape(&block(-20.0, 20.0, -0.16, 0.0, -0.05), ORANGE);
    // Footlights, each in its own tin shell.
    for light in -6..=6 {
        let x = light as f32 * 0.72;
        let shell = (0..=12).map(|step| {
            let turn = step as f32 / 12.0 * TAU / 2.0;
            (x + turn.cos() * 0.17, turn.sin() * 0.2)
        });
        shape(&flat(shell, -0.06), PAPER);
    }
}

/// The short curtain along the top.
fn scallops(shape: &mut Shape, depth: f32, drop: f32, color: Color) {
    let (half, height) = OPENING;
    const BOWS: usize = 9;
    const STEPS: usize = 10;
    let width = (half + 0.3) * 2.0 / BOWS as f32;
    let hem = (0..=BOWS * STEPS).map(|step| {
        let share = step as f32 / STEPS as f32;
        let bow = (share.fract() * TAU / 2.0).sin();
        (-half - 0.3 + share * width, height - 0.25 - bow * drop)
    });
    let top = [(half + 0.3, height + 1.5), (-half - 0.3, height + 1.5)];
    shape(&flat(hem.chain(top), depth), color);
}

/// The people in the rows in front.
fn people(paint: &mut Painter, eyes: &Eyes, heads: &[Place]) {
    for &[x, y, z] in heads {
        let Some((middle, meter)) = eyes.spot([x, y, z]) else {
            continue;
        };
        let head = meter * 0.125;
        let back = Area::new(
            middle.x - meter * 0.3,
            middle.y + head * 1.35,
            meter * 0.6,
            meter * 1.4,
        );
        paint.rounded(back, meter * 0.16, DARK);
        paint.circle(middle, head, DARK);
    }
}

/// The heads in up to three rows ahead of a chair.
pub fn heads_ahead(chair: &Chair) -> Vec<Place> {
    const ROWS: usize = 3;
    let [x, height, z] = chair.eyes;
    let far = x.hypot(z);
    let mut heads = Vec::new();
    for back in (1..=chair.row_index.min(ROWS)).rev() {
        let far = far - back as f32 * ROW_DEPTH;
        let height = height - back as f32 * chair.climb - LOWER;
        for side in -5..=5 {
            // Every other row sits between the heads of the one before it, and a few are late.
            if (side * 7 + back as i32 * 5).rem_euclid(9) == 4 {
                continue;
            }
            let beside = side as f32 + if back % 2 == 1 { 0.5 } else { 0.0 };
            let turn = chair.turn.to_radians() + beside * CHAIR_WIDTH / far;
            heads.push([turn.sin() * far, height, -turn.cos() * far]);
        }
    }
    heads
}
