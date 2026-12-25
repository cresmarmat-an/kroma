//! The three places that have a photo.

use kroma::{Area, Image, ImageError, jpeg};

/// Something worth seeing, and where it is on the big photo.
#[derive(Clone, Copy)]
pub struct Sight {
    pub at: (f32, f32),
    pub meters: f32,
    pub name: &'static str,
}

/// How a photo lies behind the three panels it can be in, as if the whole of it were there.
#[derive(Clone, Copy)]
pub struct Crops {
    pub scene: Area,
    pub tall: Area,
    pub small: Area,
}

pub struct Place {
    /// Its slab on the ground plan.
    pub slab: usize,
    pub name: &'static str,
    /// The same on two lines.
    pub title: [&'static str; 2],
    pub date: &'static str,
    pub words: [&'static str; 3],
    pub facts: &'static str,
    pub credit: &'static str,
    pub sights: [Sight; 2],
    /// Slack water, and for how long.
    pub slack: (&'static str, &'static str),
    /// The way of the dive: how far along, from 0 to 1, and how deep, in meters.
    pub course: [(f32, f32); 12],
    pub crops: Crops,
    /// From where on down the big photo shows water, from 0 to 1.
    pub sea: f32,
    /// What moves by itself on the big photo: its middle, its reach and how strongly.
    pub beats: [[f32; 4]; 3],
}

pub const PLACES: [Place; 3] = [
    Place {
        slab: 5,
        name: "Lantern Bay",
        title: ["Lantern", "Bay"],
        date: "Dive 14 of 20, Saturday",
        words: [
            "The jellies come in with the afternoon tide.",
            "We wait at twelve meters with the lights off",
            "and let them drift past.",
        ],
        facts: "3 to 18 m, jellies till six",
        credit: "Photo: RaDu GaLaN, CC BY-SA 3.0",
        sights: [
            Sight {
                at: (700.0, 346.0),
                meters: 12.0,
                name: "Spotted jelly",
            },
            Sight {
                at: (640.0, 660.0),
                meters: 15.0,
                name: "The big one",
            },
        ],
        slack: ("14:20", "for 52 min"),
        course: [
            (0.0, 1.2),
            (0.08, 1.6),
            (0.16, 6.4),
            (0.25, 7.2),
            (0.33, 12.0),
            (0.41, 12.6),
            (0.51, 18.0),
            (0.59, 16.8),
            (0.68, 10.4),
            (0.77, 8.4),
            (0.88, 4.2),
            (1.0, 1.0),
        ],
        crops: Crops {
            scene: Area::new(-30.0, 16.0, 1296.0, 868.0),
            tall: Area::new(582.0, 417.0, 956.0, 640.0),
            small: Area::new(1045.0, 450.0, 520.0, 348.2),
        },
        sea: -1.0,
        beats: [
            [684.0, 364.0, 120.0, 0.055],
            [630.0, 672.0, 130.0, 0.05],
            [250.0, 400.0, 130.0, 0.04],
        ],
    },
    Place {
        slab: 9,
        name: "Cuttle Flats",
        title: ["Cuttle", "Flats"],
        date: "Dive 15 of 20, Sunday",
        words: [
            "Flat sand with a crease in it. Stay low, move",
            "slowly, and look for the one stone that looks",
            "back at you.",
        ],
        facts: "6 to 11 m, sand and eelgrass",
        credit: "Photo: Jim Coleman, CC BY-SA 2.0",
        sights: [
            Sight {
                at: (444.0, 572.0),
                meters: 9.0,
                name: "Its eye",
            },
            Sight {
                at: (744.0, 628.0),
                meters: 9.0,
                name: "Its fin never stops",
            },
        ],
        slack: ("09:05", "for 40 min"),
        course: [
            (0.0, 0.8),
            (0.1, 2.0),
            (0.2, 6.2),
            (0.3, 7.0),
            (0.4, 8.2),
            (0.5, 8.6),
            (0.6, 9.8),
            (0.68, 11.0),
            (0.76, 10.2),
            (0.84, 7.0),
            (0.93, 3.4),
            (1.0, 0.9),
        ],
        crops: Crops {
            scene: Area::new(-110.0, 16.0, 1543.0, 868.0),
            tall: Area::new(836.0, 466.0, 746.0, 419.6),
            small: Area::new(1110.0, 488.0, 400.0, 225.0),
        },
        sea: -1.0,
        beats: [
            [760.0, 420.0, 260.0, 0.022],
            [330.0, 700.0, 150.0, 0.03],
            [0.0, 0.0, 1.0, 0.0],
        ],
    },
    Place {
        slab: 6,
        name: "Red Islet",
        title: ["Red", "Islet"],
        date: "Dive 16 of 20, Monday",
        words: [
            "Down the north wall, around the point, and",
            "back over the boulders. The swell is never",
            "quite gone here, so mind your landing.",
        ],
        facts: "4 to 22 m, seals in May",
        credit: "Photo: sigisagi, CC BY-SA 4.0",
        sights: [
            Sight {
                at: (596.0, 512.0),
                meters: 0.0,
                name: "We tie up here",
            },
            Sight {
                at: (640.0, 740.0),
                meters: 7.0,
                name: "Boulders",
            },
        ],
        slack: ("11:40", "for 25 min"),
        course: [
            (0.0, 1.0),
            (0.07, 5.0),
            (0.14, 11.5),
            (0.22, 16.0),
            (0.31, 21.0),
            (0.38, 22.0),
            (0.48, 19.0),
            (0.57, 14.5),
            (0.67, 12.0),
            (0.78, 7.4),
            (0.9, 5.2),
            (1.0, 1.0),
        ],
        crops: Crops {
            scene: Area::new(-44.0, 16.0, 1064.0, 868.0),
            tall: Area::new(858.0, 474.0, 540.0, 440.5),
            small: Area::new(1148.0, 424.0, 345.0, 281.5),
        },
        sea: 0.485,
        beats: [[0.0, 0.0, 1.0, 0.0]; 3],
    },
];

impl Place {
    /// The deepest point of the dive: how far along it is, and how deep.
    pub fn deepest(&self) -> (f32, f32) {
        let deeper =
            |one: (f32, f32), other: &(f32, f32)| if other.1 > one.1 { *other } else { one };
        self.course.iter().fold((0.0, 0.0), deeper)
    }

    /// How deep the dive is at some part of the way.
    pub fn depth_at(&self, share: f32) -> f32 {
        let pairs = self.course.iter().zip(&self.course[1..]);
        for (from, to) in pairs {
            if share <= to.0 {
                let part = ((share - from.0) / (to.0 - from.0)).clamp(0.0, 1.0);
                // Eased, as the drawn line is.
                let eased = part * part * (3.0 - 2.0 * part);
                return from.1 + (to.1 - from.1) * eased;
            }
        }
        self.course[self.course.len() - 1].1
    }
}

/// The photos of all places, in the same order.
pub type Photos = [Image; PLACES.len()];

/// Who made the photos is in `photos/CREDITS.md`, and on the photos themselves.
pub fn photos() -> Result<Photos, ImageError> {
    Ok([
        jpeg(include_bytes!("photos/jellyfish.jpg"))?,
        jpeg(include_bytes!("photos/cuttlefish.jpg"))?,
        jpeg(include_bytes!("photos/islet.jpg"))?,
    ])
}
