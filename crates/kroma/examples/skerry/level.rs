//! Everything on the land, read from the level's own file.

use std::str::FromStr;

use kroma::Point;

use crate::route::Route;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Person,
    Spawn,
    Trigger,
    Pickup,
    Sound,
    Note,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Person,
        Self::Spawn,
        Self::Trigger,
        Self::Pickup,
        Self::Sound,
        Self::Note,
    ];

    /// The heading over all things of this kind.
    pub fn plural(self) -> &'static str {
        match self {
            Self::Person => "People",
            Self::Spawn => "Spawns",
            Self::Trigger => "Triggers",
            Self::Pickup => "Pickups",
            Self::Sound => "Sounds",
            Self::Note => "Notes",
        }
    }

    /// The heading over one of them.
    pub fn single(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Spawn => "Spawn",
            Self::Trigger => "Trigger",
            Self::Pickup => "Pickup",
            Self::Sound => "Sound",
            Self::Note => "Note",
        }
    }

    pub fn has_heading(self) -> bool {
        matches!(self, Self::Person | Self::Spawn)
    }

    fn named(word: &str) -> Option<Self> {
        Some(match word {
            "person" => Self::Person,
            "spawn" => Self::Spawn,
            "trigger" => Self::Trigger,
            "pickup" => Self::Pickup,
            "sound" => Self::Sound,
            "note" => Self::Note,
            _ => return None,
        })
    }
}

/// Something that stands in one place.
#[derive(Clone, Debug)]
pub struct Thing {
    pub kind: Kind,
    pub name: String,
    pub place: Point,
    /// Which way it looks, in degrees clockwise from north.
    pub heading: f32,
    /// How far a trigger reaches, in metres.
    pub radius: f32,
    pub remark: String,
}

impl Thing {
    /// Its name. A note has none, so there it is the text.
    pub fn shown_name(&self) -> &str {
        match self.kind {
            Kind::Note => &self.remark,
            _ => &self.name,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameKind {
    Hill,
    Sea,
    Water,
    Place,
    Island,
    Forest,
}

#[derive(Clone, Debug)]
pub struct Name {
    pub kind: NameKind,
    pub place: Point,
    pub words: String,
}

#[derive(Clone, Copy, Debug)]
pub struct House {
    pub middle: Point,
    pub width: f32,
    pub depth: f32,
    pub turn: f32,
}

/// What is printed on the sheet and never edited here.
#[derive(Clone, Debug, Default)]
pub struct Scenery {
    pub names: Vec<Name>,
    pub woods: Vec<Vec<Point>>,
    pub roads: Vec<Vec<Point>>,
    pub tracks: Vec<Vec<Point>>,
    pub piers: Vec<Vec<Point>>,
    pub houses: Vec<House>,
    pub springs: Vec<Point>,
    /// Lines down a slope on which the heights are written.
    pub ladders: Vec<(Point, Point)>,
}

#[derive(Clone, Debug, Default)]
pub struct Level {
    pub things: Vec<Thing>,
    pub routes: Vec<Route>,
}

/// Reads a level. An error names the line that it is in.
pub fn read(file: &str) -> Result<(Level, Scenery), String> {
    let mut level = Level::default();
    let mut scenery = Scenery::default();
    for (index, line) in file.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        read_line(line, &mut level, &mut scenery)
            .ok_or_else(|| format!("line {} of the level makes no sense: {line}", index + 1))?;
    }
    Ok((level, scenery))
}

fn read_line(line: &str, level: &mut Level, scenery: &mut Scenery) -> Option<()> {
    let (word, rest) = line.split_once(' ')?;
    if let Some(kind) = Kind::named(word) {
        level.things.push(thing(kind, rest)?);
        return Some(());
    }
    match word {
        "route" => level.routes.push(route(rest)?),
        "wood" => scenery.woods.push(points(rest)?),
        "road" => scenery.roads.push(points(rest)?),
        "track" => scenery.tracks.push(points(rest)?),
        "pier" => scenery.piers.push(points(rest)?),
        "spring" => scenery.springs.push(point(rest)?),
        "ladder" => {
            let (top, foot) = rest.split_once(' ')?;
            scenery.ladders.push((point(top)?, point(foot)?));
        }
        "house" => {
            let (place, size) = rest.split_once(' ')?;
            let [width, depth, turn] = numbers(size)?;
            scenery.houses.push(House {
                middle: point(place)?,
                width,
                depth,
                turn,
            });
        }
        _ => {
            let kind = match word {
                "hill" => NameKind::Hill,
                "sea" => NameKind::Sea,
                "water" => NameKind::Water,
                "place" => NameKind::Place,
                "island" => NameKind::Island,
                "forest" => NameKind::Forest,
                _ => return None,
            };
            let (place, words) = rest.split_once(' ')?;
            scenery.names.push(Name {
                kind,
                place: point(place)?,
                words: words.to_owned(),
            });
        }
    }
    Some(())
}

/// A note is nothing but its text. Everything else has a name first and a remark last.
fn thing(kind: Kind, text: &str) -> Option<Thing> {
    let (name, rest) = match kind {
        Kind::Note => ("", text),
        _ => text.split_once(' ')?,
    };
    let mut words = rest.splitn(3, ' ');
    let place = point(words.next()?)?;
    let number: f32 = words.next()?.parse().ok()?;
    let remark = words.next().unwrap_or_default().to_owned();
    let reaches = kind == Kind::Trigger;
    Some(Thing {
        kind,
        name: name.to_owned(),
        place,
        heading: if reaches { 0.0 } else { number },
        radius: if reaches { number } else { 0.0 },
        remark,
    })
}

fn route(text: &str) -> Option<Route> {
    let (about, course) = text.split_once(" : ")?;
    let mut words = about.split(' ');
    let name = words.next()?.to_owned();
    let round = match words.next()? {
        "round" => true,
        "back" => false,
        _ => return None,
    };
    Some(Route {
        name,
        round,
        speed: words.next()?.parse().ok()?,
        wait: words.next()?.parse().ok()?,
        walker: words.next()?.to_owned(),
        points: points(course).filter(|points| points.len() > 1)?,
    })
}

fn points(text: &str) -> Option<Vec<Point>> {
    text.split(' ').map(point).collect()
}

fn point(text: &str) -> Option<Point> {
    let (x, y) = text.split_once(',')?;
    Some(Point::new(x.parse().ok()?, y.parse().ok()?))
}

fn numbers<const COUNT: usize>(text: &str) -> Option<[f32; COUNT]> {
    let numbers: Option<Vec<f32>> = text
        .split(' ')
        .map(|word| f32::from_str(word).ok())
        .collect();
    numbers?.try_into().ok()
}
