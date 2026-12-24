//! Reads the path text that design tools export.

use std::fmt;

use super::Path;
use crate::geometry::Point;

/// Why path text could not be read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SvgPathError {
    /// The byte in the text where it stopped making sense.
    pub at: usize,
}

impl fmt::Display for SvgPathError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(
            formatter,
            "the path text makes no sense from byte {} on",
            self.at
        )
    }
}

impl std::error::Error for SvgPathError {}

impl Path {
    /**
        Reads the text of an SVG path, which is what stands in its `d`. Every drawing tool can
        export one, so any icon or shape can be brought in as it is.
    */
    pub fn svg(text: &str) -> Result<Self, SvgPathError> {
        Reader {
            text: text.as_bytes(),
            at: 0,
        }
        .read()
    }
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

/// Where the pen is, and what the short forms of a curve refer back to.
#[derive(Clone, Copy, Default)]
struct Pen {
    now: Point,
    start: Point,
    /// The last handle of a curve, with the letter it came from.
    handle: Option<(u8, Point)>,
}

impl Pen {
    /// Short forms leave a curve in a straight line from the one before, if there was one.
    fn mirrored(&self, letters: &[u8; 2]) -> Point {
        match self.handle {
            Some((letter, handle)) if letters.contains(&letter) => {
                Point::new(self.now.x * 2.0 - handle.x, self.now.y * 2.0 - handle.y)
            }
            _ => self.now,
        }
    }
}

impl Reader<'_> {
    fn read(mut self) -> Result<Path, SvgPathError> {
        let mut path = Path::new();
        let mut pen = Pen::default();
        let mut command = None;
        loop {
            self.skip_space();
            let Some(&next) = self.text.get(self.at) else {
                return Ok(path);
            };
            if next.is_ascii_alphabetic() {
                self.at += 1;
                command = Some(next);
            } else {
                // More numbers without a letter repeat the last command. After a move they draw.
                command = match command {
                    Some(b'M') => Some(b'L'),
                    Some(b'm') => Some(b'l'),
                    Some(b'Z' | b'z') | None => return Err(self.error()),
                    same => same,
                };
            }
            // Text has to begin by putting the pen down.
            if path.is_empty() && !matches!(command, Some(b'M' | b'm')) {
                return Err(self.error());
            }
            path = self.step(path, &mut pen, command.unwrap_or_default())?;
        }
    }

    fn step(&mut self, path: Path, pen: &mut Pen, command: u8) -> Result<Path, SvgPathError> {
        let origin = if command.is_ascii_lowercase() {
            pen.now
        } else {
            Point::default()
        };
        let letter = command.to_ascii_uppercase();
        let mut handle = None;
        let path = match letter {
            b'M' => {
                pen.now = self.point(origin)?;
                pen.start = pen.now;
                path.move_to(pen.now)
            }
            b'L' => {
                pen.now = self.point(origin)?;
                path.line_to(pen.now)
            }
            b'H' => {
                pen.now.x = self.number()? + origin.x;
                path.line_to(pen.now)
            }
            b'V' => {
                pen.now.y = self.number()? + origin.y;
                path.line_to(pen.now)
            }
            b'C' | b'S' => {
                let leave = if letter == b'C' {
                    self.point(origin)?
                } else {
                    pen.mirrored(b"CS")
                };
                let arrive = self.point(origin)?;
                pen.now = self.point(origin)?;
                handle = Some((letter, arrive));
                path.curve_to(leave, arrive, pen.now)
            }
            b'Q' | b'T' => {
                let towards = if letter == b'Q' {
                    self.point(origin)?
                } else {
                    pen.mirrored(b"QT")
                };
                pen.now = self.point(origin)?;
                handle = Some((letter, towards));
                path.bend_to(towards, pen.now)
            }
            b'A' => {
                let radii = Point::new(self.number()?, self.number()?);
                let tilt = self.number()?;
                let (large, clockwise) = (self.flag()?, self.flag()?);
                let from = pen.now;
                pen.now = self.point(origin)?;
                let ellipse = Ellipse {
                    radii,
                    tilt,
                    large,
                    clockwise,
                };
                ellipse.draw(path, from, pen.now)
            }
            b'Z' => {
                pen.now = pen.start;
                path.close()
            }
            _ => return Err(SvgPathError { at: self.at - 1 }),
        };
        pen.handle = handle;
        Ok(path)
    }

    fn error(&self) -> SvgPathError {
        SvgPathError { at: self.at }
    }

    fn skip_space(&mut self) {
        while self
            .text
            .get(self.at)
            .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b',')
        {
            self.at += 1;
        }
    }

    fn point(&mut self, origin: Point) -> Result<Point, SvgPathError> {
        Ok(Point::new(
            self.number()? + origin.x,
            self.number()? + origin.y,
        ))
    }

    /// A 0 or a 1, which tools like to write without any space around it.
    fn flag(&mut self) -> Result<bool, SvgPathError> {
        self.skip_space();
        let flag = match self.text.get(self.at) {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => return Err(self.error()),
        };
        self.at += 1;
        Ok(flag)
    }

    /// A number. The next one may follow directly, as in `1.5.5-2`.
    fn number(&mut self) -> Result<f32, SvgPathError> {
        self.skip_space();
        let start = self.at;
        self.skip_if(b"+-");
        let whole = self.skip_digits();
        let mut digits = whole;
        if self.skip_if(b".") {
            digits += self.skip_digits();
        }
        if digits == 0 {
            return Err(SvgPathError { at: start });
        }
        let before_power = self.at;
        if self.skip_if(b"eE") {
            self.skip_if(b"+-");
            if self.skip_digits() == 0 {
                self.at = before_power;
            }
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()
            .and_then(|number| number.parse().ok())
            .filter(|number: &f32| number.is_finite())
            .ok_or(SvgPathError { at: start })
    }

    fn skip_if(&mut self, wanted: &[u8]) -> bool {
        let found = self
            .text
            .get(self.at)
            .is_some_and(|byte| wanted.contains(byte));
        self.at += usize::from(found);
        found
    }

    fn skip_digits(&mut self) -> usize {
        let start = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        self.at - start
    }
}

/// A piece of a tilted ellipse, the way SVG describes one.
struct Ellipse {
    radii: Point,
    tilt: f32,
    large: bool,
    clockwise: bool,
}

impl Ellipse {
    /// Follows the SVG standard's own steps from two end points to a center and two angles.
    fn draw(&self, path: Path, from: Point, to: Point) -> Path {
        let (mut wide, mut tall) = (self.radii.x.abs(), self.radii.y.abs());
        if wide == 0.0 || tall == 0.0 || from == to {
            return path.line_to(to);
        }
        let (sin, cos) = self.tilt.to_radians().sin_cos();
        let half = Point::new((from.x - to.x) / 2.0, (from.y - to.y) / 2.0);
        // From here on in units of the radii, where the ellipse is a circle.
        let upright = Point::new(half.x * cos + half.y * sin, half.y * cos - half.x * sin);
        let stretch = (upright.x / wide).hypot(upright.y / tall);
        if stretch > 1.0 {
            // Too small to reach both ends, so it grows until it does.
            (wide, tall) = (wide * stretch, tall * stretch);
        }
        let near = Point::new(upright.x / wide, upright.y / tall);
        let distance = near.x.hypot(near.y).min(1.0);
        let side = if self.large == self.clockwise {
            -1.0
        } else {
            1.0
        };
        let away = side * (1.0 - distance * distance).max(0.0).sqrt() / distance;
        let center = Point::new(near.y * away, -near.x * away);
        let angle = |x: f32, y: f32| y.atan2(x).to_degrees();
        let first = angle(near.x - center.x, near.y - center.y);
        let mut turn = angle(-near.x - center.x, -near.y - center.y) - first;
        if self.clockwise && turn < 0.0 {
            turn += 360.0;
        } else if !self.clockwise && turn > 0.0 {
            turn -= 360.0;
        }

        let middle = Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
        let circle = Path::new()
            .arc_on(center, 1.0, first, first + turn)
            .map(|point| {
                let (x, y) = (point.x * wide, point.y * tall);
                Point::new(middle.x + x * cos - y * sin, middle.y + x * sin + y * cos)
            });
        path.and(&circle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Area;
    use crate::path::Step;

    fn steps(text: &str) -> Vec<Step> {
        Path::svg(text).expect("the text is fine").steps().to_vec()
    }

    #[test]
    fn numbers_may_run_into_each_other() {
        assert_eq!(steps("M1.5.5-2-3"), steps("M 1.5 0.5 L -2 -3"));
        assert_eq!(steps("m1e1,2l1 1 1 1"), steps("M10 2 L11 3 L12 4"));
    }

    #[test]
    fn short_curves_mirror_the_one_before() {
        assert_eq!(
            steps("M0 0C0 1 1 2 2 2S4 3 4 4"),
            steps("M0 0C0 1 1 2 2 2C3 2 4 3 4 4")
        );
        assert_eq!(steps("M0 0L2 2T4 4"), steps("M0 0L2 2Q2 2 4 4"));
    }

    #[test]
    fn a_circle_of_two_arcs_is_a_circle() {
        let circle = Path::svg("M0 10a10 10 0 1020 0a10 10 0 10-20 0z").expect("two half circles");
        let bounds = circle.bounds();
        let wanted = Area::new(0.0, 0.0, 20.0, 20.0);
        let off = [
            bounds.x - wanted.x,
            bounds.y - wanted.y,
            bounds.width - wanted.width,
            bounds.height - wanted.height,
        ];
        assert!(off.iter().all(|off| off.abs() < 0.1), "{bounds:?}");
    }

    #[test]
    fn closing_goes_back_to_the_start() {
        assert_eq!(steps("M5 5h2v2zl1 0"), steps("M5 5L7 5L7 7ZL6 5"));
    }

    #[test]
    fn nonsense_says_where_it_starts() {
        for (text, at) in [
            ("L1 1", 1),
            ("M1", 2),
            ("M0 0 X", 5),
            ("M0 0Z5", 5),
            ("M0 0a1 1 0 2 0 1 1", 11),
        ] {
            assert_eq!(Path::svg(text), Err(SvgPathError { at }), "{text}");
        }
        assert!(Path::svg("").is_ok_and(|path| path.is_empty()));
    }
}
