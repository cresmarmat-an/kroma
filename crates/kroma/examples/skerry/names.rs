//! The names on the map, each kind in letters of its own, as mapmakers do it.

use kroma::{Color, Painter, Point};

use crate::ink::{CONTOUR_DARK, INK, MEDIUM, NORMAL, SEMIBOLD, WATER_TEXT, WOOD_INK};
use crate::land::{Land, STEP};
use crate::level::{Name, NameKind};
use crate::parts::{Side, Type, width_of, write};

/// How a kind of name is set, and the room between its letters.
struct Hand {
    letters: Type,
    color: Color,
    spread: f32,
}

impl NameKind {
    fn hand(self) -> Hand {
        let (letters, color, spread) = match self {
            Self::Hill => (Type::new(13.0, MEDIUM), INK, 0.0),
            Self::Sea => (Type::new(21.0, NORMAL).italic(), WATER_TEXT, 7.0),
            Self::Water => (Type::new(12.5, NORMAL).italic(), WATER_TEXT, 0.4),
            Self::Place => (Type::new(14.0, SEMIBOLD), INK, 0.0),
            Self::Island => (Type::new(17.0, SEMIBOLD), INK, 5.0),
            Self::Forest => (Type::new(13.0, NORMAL).italic(), WOOD_INK, 1.0),
        };
        Hand {
            letters,
            color,
            spread,
        }
    }
}

/// A turned box on the map that lines keep out of, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub middle: Point,
    pub half_width: f32,
    pub half_height: f32,
    pub turn: f32,
}

impl Gap {
    pub fn contains(&self, place: Point) -> bool {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let (x, y) = (place.x - self.middle.x, place.y - self.middle.y);
        let (along, across) = (x * cos + y * sin, y * cos - x * sin);
        along.abs() < self.half_width && across.abs() < self.half_height
    }
}

impl Name {
    /// The room the name takes, at a zoom. A letter is about 0.45 times as wide as its size.
    pub fn gap(&self, zoom: f32) -> Gap {
        const LETTER: f32 = 0.45;
        let hand = self.kind.hand();
        let count = self.words.chars().count() as f32;
        let width = count * (hand.letters.size * LETTER + hand.spread) / zoom;
        let mut middle = self.place;
        let mut half_width = width / 2.0 + 2.0 / zoom;
        if self.kind == NameKind::Hill {
            // The dot, the name and the height behind it.
            half_width += 14.0 / zoom;
            middle.x += half_width - 2.0 / zoom;
        }
        Gap {
            middle,
            half_width,
            half_height: hand.letters.size * 0.55 / zoom,
            turn: 0.0,
        }
    }

    pub fn draw(&self, paint: &mut Painter, land: &Land, at: Point) {
        let Hand {
            letters,
            color,
            spread,
        } = self.kind.hand();
        if self.kind == NameKind::Hill {
            paint.circle(at, 1.6, INK);
            let start = Point::new(at.x + 6.0, at.y);
            let width = write(paint, start, &self.words, letters, color, Side::Left);
            let height = format!("{:.0}", summit(land, self.place));
            let behind = Point::new(start.x + width + 5.0, at.y);
            let small = Type::new(12.0, NORMAL);
            write(paint, behind, &height, small, CONTOUR_DARK, Side::Left);
            return;
        }
        if spread == 0.0 {
            write(paint, at, &self.words, letters, color, Side::Middle);
            return;
        }
        write_spread(paint, at, &self.words, letters, color, spread);
    }
}

/// Writes words with extra room between the letters, around a middle.
fn write_spread(
    paint: &mut Painter,
    at: Point,
    words: &str,
    letters: Type,
    color: Color,
    spread: f32,
) {
    // Words are measured whole, because letters stand closer together than one by one.
    let mut ends = vec![0.0];
    for (start, letter) in words.char_indices() {
        let so_far = &words[..start + letter.len_utf8()];
        ends.push(width_of(paint, so_far, letters));
    }
    let last = ends.len() - 1;
    let whole = ends[last] + spread * (last as f32 - 1.0);
    let mut buffer = [0; 4];
    for (index, letter) in words.chars().enumerate() {
        let x = at.x - whole / 2.0 + ends[index] + spread * index as f32;
        let letter = letter.encode_utf8(&mut buffer);
        write(
            paint,
            Point::new(x, at.y),
            letter,
            letters,
            color,
            Side::Left,
        );
    }
}

/// The highest ground close to a place.
fn summit(land: &Land, place: Point) -> f32 {
    const REACH: i32 = 4;
    let steps = || (-REACH..=REACH).map(|step| step as f32 * STEP);
    steps()
        .flat_map(|x| steps().map(move |y| Point::new(place.x + x, place.y + y)))
        .map(|near| land.at(near))
        .fold(f32::MIN, f32::max)
}

/// A height written on its own line, readable from below or from the right.
#[derive(Clone, Copy, Debug)]
pub struct HeightLabel {
    pub place: Point,
    pub height: i32,
    pub turn: f32,
}

impl HeightLabel {
    pub fn gap(&self, zoom: f32) -> Gap {
        let width = if self.height >= 100 { 11.0 } else { 8.0 };
        Gap {
            middle: self.place,
            half_width: width / zoom,
            half_height: 5.0 / zoom,
            turn: self.turn,
        }
    }

    pub fn draw(&self, paint: &mut Painter, at: Point) {
        paint.turned(self.turn, at, |paint| {
            let letters = Type::new(10.5, MEDIUM);
            let words = self.height.to_string();
            write(paint, at, &words, letters, CONTOUR_DARK, Side::Middle);
        });
    }
}
