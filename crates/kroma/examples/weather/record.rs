//! What the station measured: one reading for every hour, worked out instead of stored.

use std::f32::consts::TAU;
use std::fmt;
use std::rc::Rc;

pub const HOURS: usize = 100_000;
pub const DAY: usize = 24;
/// 1 January 2015, in days since 1 January 1970.
const FIRST_DAY: i64 = 16_436;
const YEAR: f32 = 365.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sky {
    Clear,
    Cloud,
    Fog,
    Rain,
    Snow,
}

impl Sky {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Cloud => "cloud",
            Self::Fog => "fog",
            Self::Rain => "rain",
            Self::Snow => "snow",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    /// Degrees Celsius.
    pub warmth: f32,
    /// Percent.
    pub damp: f32,
    /// Hectopascals.
    pub pressure: f32,
    /// Knots.
    pub wind: f32,
    /// Where the wind comes from.
    pub from: &'static str,
    /// Millimeters in the hour.
    pub rain: f32,
    pub sky: Sky,
}

/// The most of something that was ever read here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Most {
    Cold,
    Warm,
    Wind,
    Rain,
    Low,
}

impl Most {
    pub const ALL: [(Self, &str); 5] = [
        (Self::Cold, "Coldest"),
        (Self::Warm, "Warmest"),
        (Self::Wind, "Windiest"),
        (Self::Rain, "Wettest"),
        (Self::Low, "Deepest low"),
    ];

    fn of(self, reading: &Reading) -> f32 {
        match self {
            Self::Cold => -reading.warmth,
            Self::Warm => reading.warmth,
            Self::Wind => reading.wind,
            Self::Rain => reading.rain,
            Self::Low => -reading.pressure,
        }
    }
}

/// Every reading. A copy of it shares them, so drawings can keep one.
#[derive(Clone)]
pub struct Record(Rc<[Reading]>);

impl Record {
    pub fn new() -> Self {
        Self((0..HOURS).map(measure).collect())
    }

    pub fn at(&self, hour: usize) -> &Reading {
        &self.0[hour.min(HOURS - 1)]
    }

    pub fn hour_of(&self, most: Most) -> usize {
        let better = |best: usize, hour: usize| {
            if most.of(&self.0[hour]) > most.of(&self.0[best]) {
                hour
            } else {
                best
            }
        };
        (0..HOURS).fold(0, better)
    }
}

/// Weather that follows the seasons, the sun and the lows that pass over.
fn measure(hour: usize) -> Reading {
    let time = hour as f32;
    let (season, day) = (time / DAY as f32 / YEAR, time / DAY as f32);
    let summer = -((season - 0.055) * TAU).cos();
    let afternoon = -((day.fract() - 0.12) * TAU).cos();
    let storms = 1.0 - 0.45 * summer;
    let low = 0.72 * wave(time / 58.0, 1) + 0.28 * wave(time / 19.0, 2);
    let pressure = 1011.0 - 33.0 * low * storms + 0.8 * wave(time / 5.0, 3);

    let wet = (0.62 * low + 0.45 * wave(time / 6.0, 4) - 0.18).max(0.0);
    let clouds = 0.6 * low + 0.6 * wave(time / 11.0, 5);
    let sun = (1.0 - clouds.max(0.0)).clamp(0.2, 1.0);
    let warmth = 5.8
        + 7.2 * summer
        + (2.2 + 1.2 * summer) * afternoon * sun
        + 6.4 * wave(time / 97.0, 6)
        + 0.5 * wave(time / 2.0, 7);
    let damp = (79.0 - 11.0 * afternoon * sun + 36.0 * wet + 9.0 * wave(time / 13.0, 8))
        .clamp(34.0, 100.0);
    let wind = (9.0 + 26.0 * low * storms + 7.0 * wave(time / 4.0, 9)).max(0.0);
    let rain = if wet > 0.12 {
        ((wet - 0.1) * 9.0 * (1.0 + wave(time / 1.7, 10))).max(0.0)
    } else {
        0.0
    };
    let sky = match () {
        () if rain >= 0.1 && warmth < 0.8 => Sky::Snow,
        () if rain >= 0.1 => Sky::Rain,
        () if damp > 92.0 && wind < 7.0 => Sky::Fog,
        () if clouds > 0.0 => Sky::Cloud,
        () => Sky::Clear,
    };
    Reading {
        warmth: tenths(warmth),
        damp,
        pressure,
        wind,
        from: compass(230.0 + 130.0 * wave(time / 40.0, 11)),
        rain,
        sky,
    }
}

/// Rounds the way the log prints it, so that no line says "-0.0".
fn tenths(number: f32) -> f32 {
    (number * 10.0).round() / 10.0 + 0.0
}

fn compass(degrees: f32) -> &'static str {
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    NAMES[(degrees / 45.0).round().rem_euclid(8.0) as usize % NAMES.len()]
}

/// A line that wanders between -1 and 1 and is the same every time.
fn wave(time: f32, kind: u32) -> f32 {
    let (from, part) = (time.floor(), time.fract());
    let step = part * part * (3.0 - 2.0 * part);
    let place = |at: f32| {
        let mut mixed = (at as u32).wrapping_mul(0x9e37_79b9) ^ kind.wrapping_mul(0x85eb_ca6b);
        mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
        mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297a_2d39);
        (mixed ^ (mixed >> 15)) as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    place(from) + (place(from + 1.0) - place(from)) * step
}

/// A day of the calendar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Date {
    pub year: i64,
    /// From 1 to 12.
    pub month: usize,
    pub day: i64,
    /// From 0, a Monday.
    weekday: usize,
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

impl Date {
    pub fn of(hour: usize) -> Self {
        // Counts from 1 March of the year 0, so that a leap day comes last.
        let days = FIRST_DAY + (hour / DAY) as i64 + 719_468;
        let era = days.div_euclid(146_097);
        let of_era = days.rem_euclid(146_097);
        let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        Self {
            year: year + era * 400 + i64::from(month >= 10),
            month: ((month + 2) % 12 + 1) as usize,
            day: of_year - (153 * month + 2) / 5 + 1,
            weekday: (FIRST_DAY + (hour / DAY) as i64 + 3).rem_euclid(7) as usize,
        }
    }

    /// Reads "2019-02-14", and finds the hour at noon of that day.
    pub fn find(words: &str) -> Option<usize> {
        let mut parts = words.trim().splitn(3, '-').map(str::parse::<i64>);
        let mut next = || parts.next()?.ok();
        let (year, month, day) = (next()?, next()?, next()?);
        (0..HOURS).step_by(DAY).find_map(|hour| {
            let date = Self::of(hour);
            let found = (date.year, date.month as i64, date.day) == (year, month, day);
            found.then_some((hour + DAY / 2).min(HOURS - 1))
        })
    }

    pub fn weekday(self) -> &'static str {
        WEEKDAYS[self.weekday]
    }

    pub fn month(self) -> &'static str {
        MONTHS[self.month - 1]
    }
}

impl fmt::Display for Date {
    fn fmt(&self, words: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (day, month) = (self.day, self.month());
        write!(words, "{} {day} {month} {}", self.weekday(), self.year)
    }
}
