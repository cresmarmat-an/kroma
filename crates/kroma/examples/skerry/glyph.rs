//! The small signs of the editor, drawn as lines so that they stay sharp at any size.

use kroma::{Area, Color, Painter, Path, Point, Stroke};

use crate::level::Kind;

/// Draws the sign for a kind of thing around a point.
pub fn kind(paint: &mut Painter, kind: Kind, at: Point, color: Color, behind: Color) {
    let place = |x: f32, y: f32| Point::new(at.x + x, at.y + y);
    match kind {
        Kind::Person => {
            paint.circle(at, 5.2, behind);
            paint.circle(at, 4.0, color);
        }
        Kind::Spawn => {
            let form = [place(0.0, -5.4), place(5.0, 3.6), place(-5.0, 3.6)];
            paint.fill(&Path::polygon(&form), behind);
            paint.stroke(&Path::polygon(&form), 1.6, color);
            paint.circle(place(0.0, 0.6), 1.1, color);
        }
        Kind::Trigger => {
            let ring = Path::circle(at, 4.4);
            paint.stroke(&ring, Stroke::new(1.4).dashed(2.6, 2.0), color);
            paint.circle(at, 1.2, color);
        }
        Kind::Pickup => {
            let form = [
                place(0.0, -4.4),
                place(4.4, 0.0),
                place(0.0, 4.4),
                place(-4.4, 0.0),
            ];
            paint.fill(&Path::polygon(&form), behind);
            paint.stroke(&Path::polygon(&form), 1.5, color);
        }
        Kind::Sound => {
            paint.circle(place(-3.0, 0.0), 1.9, color);
            for radius in [4.4, 7.6] {
                let wave = Path::arc(place(-3.0, 0.0), radius, -46.0, 46.0);
                paint.stroke(&wave, 1.4, color);
            }
        }
        Kind::Note => {
            let page = Path::new()
                .move_to(place(-3.6, -4.6))
                .line_to(place(1.4, -4.6))
                .line_to(place(3.8, -2.2))
                .line_to(place(3.8, 4.6))
                .line_to(place(-3.6, 4.6))
                .close();
            paint.fill(&page, behind);
            paint.stroke(&page, 1.4, color);
            for y in [-0.6, 2.0] {
                paint.line(place(-1.6, y), place(1.8, y), 1.0, color);
            }
        }
    }
}

/// Draws the sign for a route around a point.
pub fn route(paint: &mut Painter, at: Point, color: Color) {
    let place = |x: f32, y: f32| Point::new(at.x + x, at.y + y);
    let way = Path::new().move_to(place(-4.6, 3.4)).curve_to(
        place(-1.6, -7.0),
        place(1.6, 7.6),
        place(4.6, -3.0),
    );
    paint.stroke(&way, 1.5, color);
    paint.circle(place(-4.6, 3.4), 1.9, color);
    paint.circle(place(4.6, -3.0), 1.9, color);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sign {
    Arrow,
    Raise,
    Lower,
    Smooth,
    Corner,
    Undo,
    Redo,
    Play,
    Stop,
    Shown,
    Hidden,
    Search,
    Clear,
    Plus,
    Minus,
}

impl Sign {
    /// Draws the sign in a box of 18 by 18 around a point.
    pub fn draw(self, paint: &mut Painter, at: Point, color: Color) {
        let place = |x: f32, y: f32| Point::new(at.x + x, at.y + y);
        let line = Stroke::new(1.6);
        match self {
            Self::Arrow => {
                let form = [
                    (-4.6, -7.0),
                    (-4.6, 5.4),
                    (-1.5, 2.6),
                    (0.6, 7.2),
                    (3.0, 6.1),
                    (0.9, 1.7),
                    (5.0, 1.5),
                ];
                paint.fill(&Path::polygon(&form.map(|(x, y)| place(x, y))), color);
            }
            Self::Raise | Self::Lower => {
                let up = if self == Self::Raise { 1.0 } else { -1.0 };
                let ground = Path::new()
                    .move_to(place(-8.0, 5.6))
                    .line_to(place(-5.4, 5.6))
                    .curve_to(
                        place(-2.0, 5.6),
                        place(-2.6, 5.6 - up * 5.6),
                        place(0.0, 5.6 - up * 5.6),
                    )
                    .curve_to(place(2.6, 5.6 - up * 5.6), place(2.0, 5.6), place(5.4, 5.6))
                    .line_to(place(8.0, 5.6));
                let lift = if self == Self::Raise { 0.0 } else { -4.6 };
                paint.stroke(&ground.moved(0.0, lift), line, color);
                let (tip, end) = if self == Self::Raise {
                    (-7.4, -2.6)
                } else {
                    (-2.2, -7.4)
                };
                let arrow = Path::new()
                    .move_to(place(-2.4, tip + up * 2.4))
                    .line_to(place(0.0, tip))
                    .line_to(place(2.4, tip + up * 2.4))
                    .move_to(place(0.0, tip))
                    .line_to(place(0.0, end));
                paint.stroke(&arrow, line, color);
            }
            Self::Smooth => {
                let rough = [
                    (-8.0, -1.4),
                    (-5.4, -6.0),
                    (-3.0, -2.6),
                    (-0.4, -6.6),
                    (2.4, -2.4),
                ];
                let mut path = Path::new().move_to(place(rough[0].0, rough[0].1));
                for (x, y) in &rough[1..] {
                    path = path.line_to(place(*x, *y));
                }
                paint.stroke(&path.line_to(place(8.0, -4.4)), 1.2, color.alpha(0.55));
                let calm = Path::new().move_to(place(-8.0, 5.0)).curve_to(
                    place(-3.0, 1.0),
                    place(3.0, 1.0),
                    place(8.0, 5.0),
                );
                paint.stroke(&calm, line, color);
            }
            Self::Corner => {
                let way = Path::new()
                    .move_to(place(-7.6, 5.6))
                    .line_to(place(-1.0, -3.4))
                    .line_to(place(7.6, 1.6));
                paint.stroke(&way, line, color);
                let corner = Area::new(at.x - 4.0, at.y - 6.4, 6.0, 6.0);
                paint.rounded(corner, 1.0, color);
            }
            Self::Undo | Self::Redo => {
                let side = if self == Self::Undo { 1.0 } else { -1.0 };
                let back = Path::new()
                    .move_to(place(side * -2.4, -6.0))
                    .line_to(place(side * -5.8, -2.6))
                    .line_to(place(side * -2.4, 0.8))
                    .move_to(place(side * -5.8, -2.6))
                    .line_to(place(side * 1.8, -2.6))
                    .curve_to(
                        place(side * 7.0, -2.6),
                        place(side * 7.0, 5.0),
                        place(side * 1.8, 5.0),
                    )
                    .line_to(place(side * -1.6, 5.0));
                paint.stroke(&back, line, color);
            }
            Self::Play => {
                let form = [place(-3.6, -5.0), place(5.0, 0.0), place(-3.6, 5.0)];
                paint.fill(&Path::polygon(&form), color);
            }
            Self::Stop => {
                paint.rect(Area::new(at.x - 4.0, at.y - 4.0, 8.0, 8.0), color);
            }
            Self::Shown | Self::Hidden => {
                let lid = Path::new()
                    .move_to(place(-6.6, 0.0))
                    .bend_to(place(0.0, -7.2), place(6.6, 0.0))
                    .bend_to(place(0.0, 7.2), place(-6.6, 0.0))
                    .close();
                paint.stroke(&lid, 1.3, color);
                paint.circle(at, 1.9, color);
                if self == Self::Hidden {
                    paint.line(place(-5.4, 5.4), place(5.4, -5.4), 1.4, color);
                }
            }
            Self::Search => {
                paint.stroke(&Path::circle(place(-1.2, -1.2), 4.0), 1.5, color);
                paint.line(place(1.9, 1.9), place(5.0, 5.0), 1.6, color);
            }
            Self::Clear => {
                paint.line(place(-3.2, -3.2), place(3.2, 3.2), 1.4, color);
                paint.line(place(-3.2, 3.2), place(3.2, -3.2), 1.4, color);
            }
            Self::Plus | Self::Minus => {
                paint.line(place(-4.0, 0.0), place(4.0, 0.0), 1.5, color);
                if self == Self::Plus {
                    paint.line(place(0.0, -4.0), place(0.0, 4.0), 1.5, color);
                }
            }
        }
    }
}
