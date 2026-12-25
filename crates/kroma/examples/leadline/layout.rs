//! Where everything is, in the units of the sheet: the window at its first size.

use kroma::{Area, Path, Point};

use crate::art::panel::{Corner, outline, turn};

pub const WIDTH: f32 = 1440.0;
pub const HEIGHT: f32 = 900.0;

/// The space between any two neighbors.
pub const GAP: f32 = 12.0;
/// How softly a cut meets the side of a panel.
pub const LIP: f32 = 18.0;
/// Outward corners, and inward ones, which keep the same distance all the way around them.
pub const ROUND: f32 = 26.0;
const HOLLOW: f32 = ROUND + GAP;
/// Where a tab is as high as two corners, its line bends without a straight part.
const TAB: f32 = 25.0;

/// Where the big button belongs, and its radius.
pub const HOME: Point = Point::new(950.0, 494.0);
pub const BUTTON: f32 = 44.0;
/// The small button on the yellow card.
pub const UNIT: Point = Point::new(1399.0, 737.0);
pub const UNIT_RADIUS: f32 = 25.0;

/// The big photo gives way to the name, the signs and the white card.
const SCENE: [Corner; 10] = [
    turn(196.0, 16.0, TAB),
    turn(724.0, 16.0, TAB),
    turn(724.0, 66.0, TAB),
    turn(944.0, 66.0, ROUND),
    turn(944.0, 884.0, ROUND),
    turn(372.0, 884.0, ROUND),
    turn(372.0, 712.0, HOLLOW),
    turn(16.0, 712.0, ROUND),
    turn(16.0, 66.0, ROUND),
    turn(196.0, 66.0, TAB),
];
const YELLOW: [Corner; 4] = [
    turn(1196.0, 712.0, ROUND),
    Corner::Bay {
        x: 1424.0,
        y: 712.0,
        middle: (UNIT.x, UNIT.y),
        radius: UNIT_RADIUS + GAP,
        lip: LIP,
    },
    turn(1424.0, 884.0, ROUND),
    turn(1196.0, 884.0, ROUND),
];

pub const PLAN: Area = Area::new(956.0, 16.0, 468.0, 472.0);
pub const TALL: Area = Area::new(956.0, 500.0, 228.0, 384.0);
pub const SMALL: Area = Area::new(1196.0, 500.0, 228.0, 200.0);
pub const WHITE: Area = Area::new(16.0, 724.0, 344.0, 160.0);
/// What the big photo is measured from. Its panel fills all of it but three corners.
pub const SCENE_AREA: Area = Area::new(16.0, 16.0, 928.0, 868.0);

/// The outlines of all panels before anything is cut from them.
#[derive(Clone)]
pub struct Panels {
    pub scene: Path,
    pub plan: Path,
    pub tall: Path,
    pub small: Path,
    pub white: Path,
    pub yellow: Path,
    pub unit: Path,
}

impl Panels {
    pub fn new() -> Self {
        let rounded = |area: Area| Path::rounded(area, [ROUND; 4]);
        Self {
            scene: outline(&SCENE),
            plan: rounded(PLAN),
            tall: rounded(TALL),
            small: rounded(SMALL),
            white: rounded(WHITE),
            yellow: outline(&YELLOW),
            unit: Path::circle(UNIT, UNIT_RADIUS),
        }
    }

    /// The same panels after making way for a round button.
    pub fn around(&self, middle: Point, radius: f32) -> Self {
        let button = Path::circle(middle, radius);
        let cut = |panel: &Path| panel.cut(&button, GAP, LIP);
        Self {
            scene: cut(&self.scene),
            plan: cut(&self.plan),
            tall: cut(&self.tall),
            small: cut(&self.small),
            white: cut(&self.white),
            yellow: cut(&self.yellow),
            unit: {
                let (middle, radius) = squeezed_unit(middle, radius);
                Path::circle(middle, radius)
            },
        }
    }

    pub fn all(&self) -> [&Path; 7] {
        [
            &self.scene,
            &self.plan,
            &self.tall,
            &self.small,
            &self.white,
            &self.yellow,
            &self.unit,
        ]
    }
}

/**
    The small button beside a big one: the largest circle that still fits between it and the far
    side of its own place. A shape cut out of something this small would not look like a button.
*/
fn squeezed_unit(middle: Point, radius: f32) -> (Point, f32) {
    let (x, y) = (UNIT.x - middle.x, UNIT.y - middle.y);
    let far = x.hypot(y);
    let free = (far - radius - GAP).min(UNIT_RADIUS);
    let half = ((free + UNIT_RADIUS) / 2.0).max(0.0);
    let away = (UNIT_RADIUS - half) / far.max(1.0);
    (Point::new(UNIT.x + x * away, UNIT.y + y * away), half)
}
