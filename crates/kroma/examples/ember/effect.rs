//! The effect itself: soft circles that rise, sway, cool down and turn into smoke.

use std::f32::consts::{PI, TAU};

use kroma::{Area, Color, Fill, Painter, Point, rgb};

/// Everything the inspector can change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    /// From young to old: the core, the flame, its edge and the smoke.
    pub colors: [Color; 4],
    pub rate: f32,
    pub size: f32,
    pub rise: f32,
    pub sway: f32,
    pub parts: Parts<bool>,
}

/// Something about each part of the effect: whether it is on, or how strongly it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts<T> {
    pub flame: T,
    pub sparks: T,
    pub smoke: T,
    pub light: T,
}

pub struct Preset {
    pub name: &'static str,
    pub kind: &'static str,
    colors: [u32; 4],
    rate: f32,
    size: f32,
    rise: f32,
    sway: f32,
}

impl Preset {
    pub fn effect(&self) -> Effect {
        Effect {
            colors: self.colors.map(rgb),
            rate: self.rate,
            size: self.size,
            rise: self.rise,
            sway: self.sway,
            parts: Parts {
                flame: true,
                sparks: true,
                smoke: true,
                light: true,
            },
        }
    }
}

const fn preset(
    name: &'static str,
    kind: &'static str,
    colors: [u32; 4],
    [rate, size, rise, sway]: [f32; 4],
) -> Preset {
    Preset {
        name,
        kind,
        colors,
        rate,
        size,
        rise,
        sway,
    }
}

pub const PRESETS: [Preset; 14] = [
    preset(
        "Campfire",
        "Fire",
        [0xfff3c4, 0xffb02e, 0xf0501e, 0x5b3a34],
        [0.72, 0.62, 0.74, 0.42],
    ),
    preset(
        "Dragon breath",
        "Fire",
        [0xffffff, 0xffd84d, 0xff3d1f, 0x4a1420],
        [0.95, 0.8, 0.95, 0.3],
    ),
    preset(
        "Blue torch",
        "Fire",
        [0xf2fbff, 0x63c7ff, 0x2a5bff, 0x1c2b52],
        [0.6, 0.45, 0.9, 0.2],
    ),
    preset(
        "Poison cloud",
        "Magic",
        [0xf3ffc2, 0xa4e635, 0x2f9e44, 0x1f3d2b],
        [0.8, 0.95, 0.4, 0.75],
    ),
    preset(
        "Soul wisp",
        "Magic",
        [0xffffff, 0x9df5e4, 0x2bb3a3, 0x16323a],
        [0.4, 0.5, 0.65, 0.9],
    ),
    preset(
        "Rune spark",
        "Magic",
        [0xfff0fb, 0xff9ad5, 0xd13b8f, 0x3f1b3a],
        [0.55, 0.4, 0.8, 0.6],
    ),
    preset(
        "Portal edge",
        "Magic",
        [0xf6f0ff, 0xb79cff, 0x6741d9, 0x241c4a],
        [0.85, 0.6, 0.55, 1.0],
    ),
    preset(
        "Factory smoke",
        "Smoke",
        [0xe8e2d6, 0xb0a898, 0x6e675c, 0x35322d],
        [0.7, 1.0, 0.5, 0.35],
    ),
    preset(
        "Steam vent",
        "Smoke",
        [0xffffff, 0xdfe8ee, 0x9fb2bf, 0x44525c],
        [0.65, 0.7, 1.0, 0.25],
    ),
    preset(
        "Dust trail",
        "Smoke",
        [0xfff1d6, 0xd9b382, 0x94704a, 0x443526],
        [0.5, 0.85, 0.2, 0.55],
    ),
    preset(
        "Waterfall mist",
        "Water",
        [0xffffff, 0xc9f1ff, 0x64b8e0, 0x24485e],
        [0.9, 0.75, 0.3, 0.4],
    ),
    preset(
        "Bubble stream",
        "Water",
        [0xffffff, 0xa8e6ff, 0x3a9bdc, 0x183a5a],
        [0.35, 0.35, 0.85, 0.7],
    ),
    preset(
        "Lava spit",
        "Earth",
        [0xfff7d1, 0xff9f1c, 0xc1121f, 0x2b0f12],
        [0.6, 0.7, 0.45, 0.5],
    ),
    preset(
        "Pollen",
        "Earth",
        [0xfffbe0, 0xffe066, 0xb8a12f, 0x3d3a1c],
        [0.3, 0.25, 0.4, 1.0],
    ),
];

const MOST_CIRCLES: usize = 170;
const MOST_SPARKS: usize = 34;
/// Seconds that one circle lives.
const LIFE: f32 = 1.6;
/// From this age on, a circle leaves smoke.
const SMOKE: f32 = 0.55;
/// Steps by the golden ratio never line up, so the circles look random and yet even.
const GOLDEN: f32 = 0.618_034;

/// A number between 0 and 1 that is always the same for the same circle.
fn chance(index: usize, salt: f32) -> f32 {
    ((index as f32 * 12.9898 + salt * 78.233).sin() * 43_758.547).rem_euclid(1.0)
}

impl Effect {
    /// The color at an age from 0 to 1.
    pub fn color_at(&self, age: f32) -> Color {
        let place = age.clamp(0.0, 1.0) * (self.colors.len() - 1) as f32;
        let from = (place as usize).min(self.colors.len() - 2);
        self.colors[from].mix(self.colors[from + 1], place - from as f32)
    }

    /// The colors from young to old, for a strip that shows them all.
    pub fn strip(&self) -> Fill {
        let last = (self.colors.len() - 1) as f32;
        let stops = self.colors.iter().enumerate();
        Fill::straight(
            0.0,
            stops.map(|(place, color)| (place as f32 / last, *color)),
        )
    }

    /// How large a circle is at an age from 0 to 1, as a share of its largest size.
    pub fn size_at(&self, age: f32) -> f32 {
        (PI * age.clamp(0.0, 1.0).powf(0.62)).sin().max(0.0)
    }

    /// Draws one moment of the effect, with each of its parts as strong as it is then.
    pub fn draw(&self, paint: &mut Painter, area: Area, time: f32, strength: Parts<f32>) {
        let stage = Stage {
            ground: Point::new(area.center().x, area.bottom() - area.height * 0.12),
            width: area.width,
            height: area.height,
            time,
        };
        paint.faded(strength.light, |paint| self.draw_light(paint, &stage));
        // The oldest circles are the smoke at the back, and the youngest are the bright core.
        let count = (MOST_CIRCLES as f32 * self.rate) as usize;
        let mut circles: Vec<(f32, usize)> = (0..count)
            .map(|index| ((index as f32 * GOLDEN + time / LIFE).fract(), index))
            .collect();
        circles.sort_by(|a, b| b.0.total_cmp(&a.0));
        paint.faded(strength.smoke, |paint| {
            for &(age, index) in circles.iter().filter(|(age, _)| *age > SMOKE) {
                self.draw_puff(paint, &stage, age, index);
            }
        });
        paint.faded(strength.flame, |paint| {
            for &(age, index) in &circles {
                self.draw_tongue(paint, &stage, age, index);
            }
        });
        paint.faded(strength.sparks, |paint| {
            for index in 0..(MOST_SPARKS as f32 * self.rate) as usize {
                self.draw_spark(paint, &stage, index);
            }
        });
    }

    fn draw_light(&self, paint: &mut Painter, stage: &Stage) {
        let flicker = 0.9 + 0.1 * (stage.time * TAU * 2.0).sin();
        let light = |opacity: f32| self.colors[1].alpha(opacity * flicker);
        let halo = Fill::outward([(0.0, light(0.32)), (0.45, light(0.10)), (1.0, light(0.0))]);
        let center = Point::new(stage.ground.x, stage.ground.y - stage.height * 0.22);
        paint.circle(center, stage.width * 0.78, halo);
    }

    /// How far everything has swayed to the side at an age.
    fn sway_at(&self, stage: &Stage, age: f32) -> f32 {
        let slow = (age * 4.2 - stage.time * TAU / LIFE).sin();
        let fast = (age * 9.5 - stage.time * TAU / LIFE * 2.0).sin();
        (slow + 0.35 * fast) * age * self.sway * stage.width * 0.13
    }

    /// One soft circle of the flame. Together they are narrow at the foot and end in a tip.
    fn draw_tongue(&self, paint: &mut Painter, stage: &Stage, age: f32, index: usize) {
        let belly = (age / 0.24).min(1.0).powf(0.7) * (1.0 - age).powf(0.75);
        let aside = chance(index, 1.0) + chance(index, 2.0) - 1.0;
        let spread = stage.width * 0.22 * (0.35 + self.size);
        let rise = stage.height * (0.34 + 0.42 * self.rise);
        let center = Point::new(
            stage.ground.x + aside * spread * belly + self.sway_at(stage, age),
            stage.ground.y - rise * age.powf(0.9),
        );
        let radius = stage.width * 0.15 * (0.35 + self.size) * (0.30 + 0.85 * belly);
        // The rim of a flame is cooler than its heart.
        let color = self.color_at(age * 0.62 + aside.abs() * 0.34);
        let opacity = (age / 0.08).min(1.0) * (1.0 - age).powf(0.6) * 0.5;
        paint.circle(center, radius, soft(color, opacity));
    }

    fn draw_puff(&self, paint: &mut Painter, stage: &Stage, age: f32, index: usize) {
        let since = (age - SMOKE) / (1.0 - SMOKE);
        let aside = (chance(index, 3.0) - 0.5) * stage.width * (0.12 + 0.34 * since);
        let height = stage.height * (0.40 + 0.40 * self.rise) * (0.72 + 0.36 * since);
        let center = Point::new(
            stage.ground.x + aside + self.sway_at(stage, 0.9 + 0.2 * since),
            stage.ground.y - height,
        );
        let radius = stage.width * (0.10 + 0.13 * since) * (0.5 + self.size * 0.8);
        let opacity = 0.34 * (since / 0.2).min(1.0) * (1.0 - since);
        paint.circle(center, radius, soft(self.colors[3], opacity));
    }

    fn draw_spark(&self, paint: &mut Painter, stage: &Stage, index: usize) {
        let age = (chance(index, 5.0) + stage.time / (LIFE * 1.25)).fract();
        let aside = (chance(index, 6.0) - 0.5) * stage.width * (0.18 + 0.72 * age);
        let sway = (age * 9.0 + chance(index, 7.0) * TAU).sin() * stage.width * 0.05 * self.sway;
        let height = stage.height * (0.25 + 0.6 * chance(index, 8.0)) * age;
        let center = Point::new(stage.ground.x + aside + sway, stage.ground.y - height);
        let radius = 0.8 + 1.4 * chance(index, 9.0) * (1.0 - age);
        let light = 1.0 - age * age;
        let color = self.color_at(age * 0.45);
        paint.circle(center, radius * 3.2, color.alpha(0.18 * light));
        paint.circle(center, radius, color.alpha(light));
    }
}

/// Where the effect plays, and which moment of it.
struct Stage {
    ground: Point,
    width: f32,
    height: f32,
    time: f32,
}

/// A color that is strongest in the middle and gone at the edge.
fn soft(color: Color, opacity: f32) -> Fill {
    Fill::outward([
        (0.0, color.alpha(opacity)),
        (0.5, color.alpha(opacity * 0.55)),
        (1.0, color.alpha(0.0)),
    ])
}
