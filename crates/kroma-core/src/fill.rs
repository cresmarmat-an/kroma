//! What shapes, paths and letters are filled with: a color, or a gradient.

use std::borrow::Cow;
use std::rc::Rc;

use crate::color::{CLEAR, Color};
use crate::geometry::{Area, Point};

/// How a gradient runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Course {
    /// In a straight line. 0 degrees runs left to right and 90 runs top to bottom.
    Straight {
        /// Direction in degrees.
        angle: f32,
    },
    /// From a point outwards.
    Outward {
        /// The point, as shares of the width and height. The middle is (0.5, 0.5).
        center: Point,
        /// How far it reaches. 1 is just far enough to touch the edges from the middle.
        reach: f32,
    },
    /// Around the middle, clockwise.
    Around {
        /// Where it starts, in degrees. 0 is on the right and 90 at the bottom.
        start: f32,
    },
}

/// A color at a place in a gradient.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stop {
    /// From 0 at the start to 1 at the end.
    pub at: f32,
    /// The color there.
    pub color: Color,
}

/**
    What an area is filled with. Anything that takes one also takes a plain color, and a fill that
    is used more than once can be passed by reference.
*/
#[derive(Clone, Debug, PartialEq)]
pub struct Fill(Kind);

/// Nearly everything on screen has one or two colors, so those are kept small and close by.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// From one color to another in a straight line, or the same color twice.
    Plain {
        from: Color,
        to: Color,
        angle: f32,
    },
    Rich(Rc<Rich>),
}

#[derive(Clone, Debug, PartialEq)]
struct Rich {
    /// In order, and never empty.
    stops: Vec<Stop>,
    course: Course,
    frame: Option<Area>,
}

impl Fill {
    /// Runs from one color to another. 0 degrees is left to right and 90 is top to bottom.
    pub fn gradient(from: Color, to: Color, angle: f32) -> Self {
        Self(Kind::Plain { from, to, angle })
    }

    /// Runs through several colors in a straight line, each with its place from 0 to 1.
    pub fn straight(angle: f32, colors: impl IntoIterator<Item = (f32, Color)>) -> Self {
        Self::new(Course::Straight { angle }, colors)
    }

    /// Runs from the middle to the edges.
    pub fn outward(colors: impl IntoIterator<Item = (f32, Color)>) -> Self {
        let course = Course::Outward {
            center: Point::new(0.5, 0.5),
            reach: 1.0,
        };
        Self::new(course, colors)
    }

    /// Runs clockwise around the middle. `start` 0 is on the right and 90 is at the bottom.
    pub fn around(start: f32, colors: impl IntoIterator<Item = (f32, Color)>) -> Self {
        Self::new(Course::Around { start }, colors)
    }

    fn new(course: Course, colors: impl IntoIterator<Item = (f32, Color)>) -> Self {
        let mut furthest = 0.0_f32;
        let place = |(at, color): (f32, Color)| {
            // A place before the one it follows would turn the gradient around.
            furthest = at.max(furthest).min(1.0);
            Stop {
                at: furthest,
                color,
            }
        };
        let stops: Vec<Stop> = colors.into_iter().map(place).collect();
        match stops[..] {
            [] => CLEAR.into(),
            [only] => only.color.into(),
            _ => Self(Kind::Rich(Rc::new(Rich {
                stops,
                course,
                frame: None,
            }))),
        }
    }

    /// Moves the bright spot of an outward gradient, as for light from above. Shares of the area.
    pub fn centered(&self, x: f32, y: f32) -> Self {
        self.on_course(|course| match course {
            Course::Outward { reach, .. } => Course::Outward {
                center: Point::new(x, y),
                reach,
            },
            other => other,
        })
    }

    /// Makes an outward gradient reach further, or less far when below 1.
    pub fn reaching(&self, distance: f32) -> Self {
        self.on_course(|course| match course {
            Course::Outward { center, .. } => Course::Outward {
                center,
                reach: distance,
            },
            other => other,
        })
    }

    /// Stretches the gradient over another area than the thing it fills, so several can share it.
    pub fn over(&self, area: Area) -> Self {
        if self.solid().is_some() {
            return self.clone();
        }
        Self(Kind::Rich(Rc::new(Rich {
            stops: self.stops().to_vec(),
            course: self.course(),
            frame: Some(area),
        })))
    }

    fn on_course(&self, change: impl FnOnce(Course) -> Course) -> Self {
        match &self.0 {
            Kind::Plain { .. } => self.clone(),
            Kind::Rich(rich) => Self(Kind::Rich(Rc::new(Rich {
                course: change(rich.course),
                ..Rich::clone(rich)
            }))),
        }
    }

    /// The colors in order.
    pub fn stops(&self) -> Cow<'_, [Stop]> {
        match &self.0 {
            Kind::Plain { from, to, .. } => {
                let stop = |at: f32, color: &Color| Stop { at, color: *color };
                Cow::Owned(vec![stop(0.0, from), stop(1.0, to)])
            }
            Kind::Rich(rich) => Cow::Borrowed(&rich.stops),
        }
    }

    /// The two colors, if there are no more and they lie at the ends.
    pub fn ends(&self) -> Option<(Color, Color)> {
        match &self.0 {
            Kind::Plain { from, to, .. } => Some((*from, *to)),
            Kind::Rich(rich) => match rich.stops[..] {
                [first, last] if first.at == 0.0 && last.at == 1.0 => {
                    Some((first.color, last.color))
                }
                _ => None,
            },
        }
    }

    /// How the gradient runs.
    pub fn course(&self) -> Course {
        match &self.0 {
            Kind::Plain { angle, .. } => Course::Straight { angle: *angle },
            Kind::Rich(rich) => rich.course,
        }
    }

    /// The area the gradient is stretched over, if it isn't the filled one.
    pub fn frame(&self) -> Option<Area> {
        match &self.0 {
            Kind::Plain { .. } => None,
            Kind::Rich(rich) => rich.frame,
        }
    }

    /// The color, if there is only one.
    pub fn solid(&self) -> Option<Color> {
        match &self.0 {
            Kind::Plain { from, to, .. } => (from == to).then_some(*from),
            Kind::Rich(rich) => {
                let first = rich.stops[0].color;
                rich.stops
                    .iter()
                    .all(|stop| stop.color == first)
                    .then_some(first)
            }
        }
    }

    /// Whether nothing would show.
    pub fn is_invisible(&self) -> bool {
        match &self.0 {
            Kind::Plain { from, to, .. } => from.opacity <= 0.0 && to.opacity <= 0.0,
            Kind::Rich(rich) => rich.stops.iter().all(|stop| stop.color.opacity <= 0.0),
        }
    }

    /// The color at a place from 0 to 1.
    pub fn color_at(&self, at: f32) -> Color {
        color_at(&self.stops(), at)
    }

    /// The same fill with every color changed.
    pub fn map(&self, change: impl Fn(Color) -> Color) -> Self {
        Self(match &self.0 {
            Kind::Plain { from, to, angle } => Kind::Plain {
                from: change(*from),
                to: change(*to),
                angle: *angle,
            },
            Kind::Rich(rich) => {
                let recolor = |stop: &Stop| Stop {
                    color: change(stop.color),
                    ..*stop
                };
                Kind::Rich(Rc::new(Rich {
                    stops: rich.stops.iter().map(recolor).collect(),
                    ..**rich
                }))
            }
        })
    }

    /// The same fill with every color this much more see-through.
    pub fn fade(&self, opacity: f32) -> Self {
        if opacity == 1.0 {
            return self.clone();
        }
        self.map(|color| color.alpha(color.opacity * opacity))
    }

    pub(crate) fn mix(&self, other: &Self, amount: f32) -> Self {
        // A solid color has no direction, so it takes over the one it blends with.
        let guide = if self.solid().is_some() { other } else { self };
        let course = mix_courses(guide.course(), other.course(), amount);
        if let (Kind::Plain { from, to, .. }, Kind::Plain { from: a, to: b, .. }) =
            (&self.0, &other.0)
            && let Course::Straight { angle } = course
        {
            return Self::gradient(from.mix(*a, amount), to.mix(*b, amount), angle);
        }
        let (own, others) = (self.stops(), other.stops());
        let blend = |from: Stop, to: Stop| Stop {
            at: from.at + (to.at - from.at) * amount,
            color: from.color.mix(to.color, amount),
        };
        let stops = if own.len() == others.len() {
            own.iter()
                .zip(others.iter())
                .map(|(from, to)| blend(*from, *to))
                .collect()
        } else {
            // The one with more colors decides where they are, so none of them gets lost.
            let places = if own.len() > others.len() {
                &own
            } else {
                &others
            };
            let seen_at = |stops: &[Stop], at: f32| Stop {
                at,
                color: color_at(stops, at),
            };
            places
                .iter()
                .map(|place| blend(seen_at(&own, place.at), seen_at(&others, place.at)))
                .collect()
        };
        Self(Kind::Rich(Rc::new(Rich {
            stops,
            course,
            frame: guide.frame(),
        })))
    }
}

fn color_at(stops: &[Stop], at: f32) -> Color {
    let after = stops.partition_point(|stop| stop.at <= at);
    let before = after.checked_sub(1).map(|index| stops[index]);
    match (before, stops.get(after)) {
        (Some(before), Some(next)) => {
            let amount = (at - before.at) / (next.at - before.at);
            before.color.mix(next.color, amount)
        }
        (Some(last), None) => last.color,
        (None, Some(first)) => first.color,
        (None, None) => CLEAR,
    }
}

fn mix_courses(from: Course, to: Course, amount: f32) -> Course {
    let blend = |from: f32, to: f32| from + (to - from) * amount;
    match (from, to) {
        (Course::Straight { angle: a }, Course::Straight { angle: b }) => {
            Course::Straight { angle: blend(a, b) }
        }
        (
            Course::Outward {
                center: a,
                reach: near,
            },
            Course::Outward {
                center: b,
                reach: far,
            },
        ) => Course::Outward {
            center: Point::new(blend(a.x, b.x), blend(a.y, b.y)),
            reach: blend(near, far),
        },
        (Course::Around { start: a }, Course::Around { start: b }) => {
            Course::Around { start: blend(a, b) }
        }
        // Nothing lies halfway between two kinds.
        _ if amount < 0.5 => from,
        _ => to,
    }
}

impl From<Color> for Fill {
    fn from(color: Color) -> Self {
        Self::gradient(color, color, 0.0)
    }
}

impl From<&Fill> for Fill {
    fn from(fill: &Fill) -> Self {
        fill.clone()
    }
}

impl Default for Fill {
    fn default() -> Self {
        CLEAR.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{BLACK, WHITE, rgb};

    #[test]
    fn colors_between_stops_are_blended() {
        let fill = Fill::straight(0.0, [(0.0, BLACK), (0.5, WHITE), (1.0, BLACK)]);
        assert_eq!(fill.color_at(-1.0), BLACK);
        assert_eq!(fill.color_at(0.5), WHITE);
        assert!((fill.color_at(0.25).red - 0.5).abs() < 0.001);
        assert_eq!(fill.color_at(2.0), BLACK);
    }

    #[test]
    fn two_colors_at_one_place_make_a_hard_edge() {
        let red = rgb(0xff0000);
        let fill = Fill::straight(0.0, [(0.0, BLACK), (0.5, BLACK), (0.5, red), (1.0, red)]);
        assert_eq!(fill.color_at(0.499), BLACK);
        assert_eq!(fill.color_at(0.5), red);
    }

    #[test]
    fn places_out_of_order_are_pushed_on() {
        let fill = Fill::outward([(0.6, BLACK), (0.2, WHITE), (7.0, BLACK)]);
        let places: Vec<f32> = fill.stops().iter().map(|stop| stop.at).collect();
        assert_eq!(places, [0.6, 0.6, 1.0]);
    }

    #[test]
    fn a_solid_color_blends_into_a_gradient_without_losing_colors() {
        let gradient = Fill::outward([(0.0, BLACK), (0.5, WHITE), (1.0, BLACK)]);
        let half = Fill::from(WHITE).mix(&gradient, 0.5);
        assert_eq!(half.stops().len(), 3);
        assert_eq!(half.course(), gradient.course());
        assert!((half.stops()[0].color.red - 0.5).abs() < 0.001);
    }
}
