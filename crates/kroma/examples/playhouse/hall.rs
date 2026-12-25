//! The house: every chair, where it stands, and who has it.

use kroma::Point;

/// The middle of all rows, which bend around the stage.
pub const MIDDLE: Point = Point::new(490.0, 6.0);
/// The round picture of the stage that the first row bends around.
pub const GLASS: f32 = 268.0;
/// Half the width of the house on the plan.
const HALF_WIDTH: f32 = 464.0;
/// The widest any row reaches, in degrees to each side.
const WIDEST: f32 = 77.0;
/// From one row to the next, and from one chair to the next.
const ROW: f32 = 28.0;
const CHAIR: f32 = 25.5;
/// Half the width of an aisle.
const AISLE: f32 = 13.0;
/// Chairs further round than this see one side of the stage only.
const GOOD_VIEW: f32 = 50.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    Stalls,
    Circle,
    Gallery,
}

struct Floor {
    part: Part,
    /// How far its first row is from the middle on the plan.
    first: f32,
    rows: usize,
    /// Where its aisles are, in degrees from straight ahead, to both sides.
    aisles: &'static [f32],
    /// How high the eyes in its first row are above the stage, and how much each row adds.
    height: (f32, f32),
}

const FLOORS: [Floor; 3] = [
    Floor {
        part: Part::Stalls,
        first: 304.0,
        rows: 8,
        aisles: &[24.0],
        height: (0.9, 0.16),
    },
    Floor {
        part: Part::Circle,
        first: 554.0,
        rows: 4,
        aisles: &[17.0, 42.0],
        height: (4.4, 0.4),
    },
    Floor {
        part: Part::Gallery,
        first: 692.0,
        rows: 3,
        aisles: &[13.0, 28.0],
        height: (7.6, 0.5),
    },
];

/// What a chair costs, in pounds.
pub const PRICES: [u32; 3] = [42, 30, 18];

#[derive(Clone, Debug)]
pub struct Chair {
    pub part: Part,
    pub row: char,
    pub number: usize,
    /// Its middle on the plan, and which way it is turned.
    pub place: Point,
    pub turn: f32,
    pub price: u32,
    /// Its row on its floor, counted from the stage.
    pub row_index: usize,
    /// How much higher each row is than the one in front of it, in meters.
    pub climb: f32,
    /// Where its guest's eyes are in the house, in meters. See [`crate::view`].
    pub eyes: [f32; 3],
}

impl Chair {
    pub fn name(&self) -> String {
        let floor = match self.part {
            Part::Stalls => "Stalls",
            Part::Circle => "Circle",
            Part::Gallery => "Gallery",
        };
        format!("{floor} {}{}", self.row, self.number)
    }

    pub fn is_at_the_side(&self) -> bool {
        self.turn.abs() > GOOD_VIEW
    }
}

/// How many meters the first row is from the stage, and how many a row takes.
const TO_FIRST_ROW: f32 = 4.6;
pub const ROW_DEPTH: f32 = 0.95;

/// Where somebody sits who is `turn` degrees round the house, in meters from the stage's edge.
fn seat_in_the_house(on_plan: f32, turn: f32, height: f32) -> [f32; 3] {
    let far = TO_FIRST_ROW + (on_plan - FLOORS[0].first) / ROW * ROW_DEPTH;
    let turn = turn.to_radians();
    [turn.sin() * far, height, -turn.cos() * far]
}

pub fn chairs() -> Vec<Chair> {
    FLOORS.iter().flat_map(floor).collect()
}

fn floor(floor: &Floor) -> Vec<Chair> {
    let mut chairs = Vec::new();
    for row_index in 0..floor.rows {
        let far = floor.first + row_index as f32 * ROW;
        let end = (HALF_WIDTH / far).min(1.0).asin().to_degrees().min(WIDEST);
        let height = floor.height.0 + row_index as f32 * floor.height.1;
        let mut number = 0;
        for (from, to) in blocks(floor.aisles, end, far) {
            let length = (to - from).to_radians() * far;
            let count = (length / CHAIR).round().max(1.0);
            for seat in 0..count as usize {
                number += 1;
                let turn = from + (to - from) * (seat as f32 + 0.5) / count;
                let (sin, cos) = turn.to_radians().sin_cos();
                chairs.push(Chair {
                    part: floor.part,
                    row: (b'A' + row_index as u8) as char,
                    number,
                    place: Point::new(MIDDLE.x + sin * far, MIDDLE.y + cos * far),
                    turn,
                    price: price(floor.part, turn),
                    row_index,
                    climb: floor.height.1,
                    eyes: seat_in_the_house(far, turn, height),
                });
            }
        }
    }
    chairs
}

/// The stretches of a row between its aisles, in degrees.
fn blocks(aisles: &[f32], end: f32, far: f32) -> Vec<(f32, f32)> {
    let half = (AISLE / far).to_degrees();
    let mut edges: Vec<f32> = aisles.iter().copied().filter(|at| at + 6.0 < end).collect();
    let mirrored: Vec<f32> = edges.iter().rev().map(|at| -at).collect();
    edges.splice(0..0, mirrored);
    let starts = std::iter::once(-end).chain(edges.iter().map(|at| at + half));
    let ends = edges.iter().map(|at| at - half).chain([end]);
    starts.zip(ends).collect()
}

fn price(part: Part, turn: f32) -> u32 {
    let [best, middle, least] = PRICES;
    match part {
        Part::Stalls if turn.abs() <= GOOD_VIEW => best,
        Part::Circle => middle,
        Part::Stalls | Part::Gallery => least,
    }
}

/// How full the house is on a night, from 0 to 1.
pub type Demand = f32;

/// Whether somebody else has bought a chair. People come in twos and threes, and good chairs go
/// first.
pub fn is_taken(chair: &Chair, night: usize, demand: Demand) -> bool {
    let group = chair.number / 2 + (chair.number + chair.row_index) % 5 / 4;
    let seed = [night, chair.part as usize, chair.row_index, group]
        .into_iter()
        .fold(0x9e37_79b9_u32, |seed, part| {
            (seed ^ part as u32)
                .wrapping_mul(0x0100_0193)
                .rotate_left(13)
        });
    let chance = (seed ^ (seed >> 15)).wrapping_mul(0x2c1b_3c6d) >> 16;
    let wanted = match chair.price {
        42 => 1.15,
        30 => 0.95,
        _ => 0.6,
    } - chair.row_index as f32 * 0.03
        - chair.turn.abs() * 0.004;
    (chance as f32) < demand * wanted * 65_536.0
}
