//! What the designer adds, printed over the map in magenta: routes, people, triggers and notes.

use std::rc::Rc;

use kroma::{Area, Painter, Path, Point, Size, Stroke};

use crate::app::{Group, Picked, Skerry, Tool};
use crate::glyph;
use crate::ink::{INK, MAGENTA, MEDIUM, NORMAL, PAPER, SMALL};
use crate::land::Land;
use crate::level::{Kind, Level, Thing};
use crate::parts::{Side, Type, width_of, write};
use crate::route::{Course, Route};

/// What a guard sees: how far in metres, and how wide in degrees.
const SIGHT: f32 = 38.0;
const SIGHT_WIDTH: f32 = 64.0;

const TAG_TYPE: Type = Type::new(12.5, MEDIUM);
const TAG_HEIGHT: f32 = 19.0;

/// What there is to know for drawing the marks of one frame.
pub struct Marks {
    courses: Rc<[Course]>,
    picked: Picked,
    pointed: Picked,
    hidden: Vec<Group>,
    /// A place on the picked route, in metres from its start, and that route.
    mark: Option<(usize, f32)>,
    /// Where the brush is, and how far it reaches.
    brush: Option<(Point, f32)>,
    time: f32,
    zoom: f32,
}

impl Marks {
    pub fn new(skerry: &Skerry, courses: &Rc<[Course]>) -> Self {
        let has_brush = matches!(skerry.tool, Tool::Land(_));
        Self {
            courses: courses.clone(),
            picked: skerry.picked,
            pointed: skerry.pointed,
            hidden: skerry.hidden.clone(),
            mark: skerry.mark.map(|along| (skerry.route, along)),
            brush: skerry
                .mouse
                .filter(|_| has_brush)
                .map(|mouse| (mouse, skerry.reach)),
            time: skerry.time,
            zoom: skerry.view.zoom,
        }
    }

    fn shows(&self, group: Group) -> bool {
        !self.hidden.contains(&group)
    }

    pub fn draw(&self, paint: &mut Painter, land: &Land, level: &Level, origin: Point, view: Area) {
        let zoom = self.zoom;
        let at = |place: Point| Point::new(origin.x + place.x * zoom, origin.y + place.y * zoom);
        if self.shows(Group::Things(Kind::Trigger)) {
            for (index, thing) in level.things.iter().enumerate() {
                if thing.kind == Kind::Trigger {
                    self.draw_reach(paint, at(thing.place), thing, Picked::Thing(index));
                }
            }
        }
        if self.shows(Group::Routes) {
            for (index, course) in self.courses.iter().enumerate() {
                self.draw_route(paint, land, course, Picked::Route(index), at);
            }
            if let Picked::Route(route) = self.picked {
                draw_corners(paint, &level.routes[route].points, at);
            }
            for (route, course) in level.routes.iter().zip(self.courses.iter()) {
                let (place, heading) = route.at_time(course, self.time);
                self.draw_walker(paint, at(place), heading, &route.walker);
            }
        }
        for (index, thing) in level.things.iter().enumerate() {
            let is_walking = self.shows(Group::Routes)
                && level.routes.iter().any(|route| route.walker == thing.name);
            if self.shows(Group::Things(thing.kind)) && !is_walking {
                self.draw_thing(paint, at(thing.place), thing, Picked::Thing(index));
            }
        }
        if let (Picked::Route(route), true) = (self.picked, self.shows(Group::Routes)) {
            draw_corner_numbers(paint, &level.routes[route], at);
        }
        if let Some((place, reach)) = self.brush {
            let ring = Path::circle(at(place), reach * zoom);
            paint.stroke(&ring, 1.4, MAGENTA);
        }
        if let Some((route, along)) = self.mark {
            let place = at(self.courses[route].at(along).0);
            paint.stroke(&Path::circle(place, 7.0), 2.0, INK);
        }
        self.draw_tag(paint, level, view, at);
    }

    /// The area in which a trigger notices the player.
    fn draw_reach(&self, paint: &mut Painter, at: Point, thing: &Thing, who: Picked) {
        let ring = Path::circle(at, thing.radius * self.zoom);
        let is_picked = self.picked == who;
        let is_pointed = self.pointed == who;
        if is_picked || is_pointed {
            paint.fill(&ring, MAGENTA.alpha(0.10));
        }
        let width = if is_picked { 1.8 } else { 1.1 };
        let color = if is_picked || is_pointed {
            MAGENTA
        } else {
            MAGENTA.alpha(0.6)
        };
        paint.stroke(&ring, Stroke::new(width).dashed(4.0, 3.4), color);
    }

    fn draw_route(
        &self,
        paint: &mut Painter,
        land: &Land,
        course: &Course,
        who: Picked,
        at: impl Fn(Point) -> Point,
    ) {
        let stretch = |from: f32, to: f32| {
            let stops = course.stops.iter();
            let mut path = Path::new().move_to(at(course.at(from).0));
            for stop in stops.filter(|stop| stop.along > from && stop.along < to) {
                path = path.line_to(at(stop.place));
            }
            path.line_to(at(course.at(to).0))
        };
        let whole = stretch(0.0, course.length());
        if self.picked != who {
            let is_pointed = self.pointed == who;
            let width = if is_pointed { 2.4 } else { 1.3 };
            paint.stroke(&whole, width + 1.6, PAPER.alpha(0.7));
            paint.stroke(&whole, Stroke::new(width).dashed(7.0, 3.6), MAGENTA);
            return;
        }
        paint.stroke(&whole, 5.0, PAPER);
        // Too steep to walk: the way gets rungs like a ladder.
        for (from, to) in course.too_steep(land) {
            let count = ((to - from) * self.zoom / 5.0).ceil().max(1.0) as usize;
            for rung in 0..=count {
                let along = from + (to - from) * rung as f32 / count as f32;
                let (place, heading) = course.at(along);
                let place = at(place);
                let (sin, cos) = heading.to_radians().sin_cos();
                let end =
                    |side: f32| Point::new(place.x - sin * 5.0 * side, place.y + cos * 5.0 * side);
                paint.line(end(-1.0), end(1.0), 1.6, MAGENTA);
            }
        }
        paint.stroke(&whole, 2.4, MAGENTA);
    }

    /// Who is on a route right now. Boats, cameras and goats don't look out for anyone.
    fn draw_walker(&self, paint: &mut Painter, at: Point, heading: f32, name: &str) {
        if name.starts_with("guard") {
            let half = SIGHT_WIDTH / 2.0;
            let sight = Path::slice(at, 0.0, SIGHT * self.zoom, heading - half, heading + half);
            paint.fill(&sight, MAGENTA.alpha(0.17));
        }
        draw_person(paint, at, heading);
    }

    fn draw_thing(&self, paint: &mut Painter, at: Point, thing: &Thing, who: Picked) {
        if self.picked == who || self.pointed == who {
            paint.stroke(&Path::circle(at, 9.5), 1.8, MAGENTA);
        }
        match thing.kind {
            Kind::Person => draw_person(paint, at, thing.heading - 90.0),
            Kind::Note => {
                glyph::kind(paint, Kind::Note, at, MAGENTA, PAPER);
                let letters = Type::new(12.5, NORMAL).italic();
                let beside = Point::new(at.x + 9.0, at.y);
                let width = width_of(paint, &thing.remark, letters);
                let behind = Area::new(beside.x - 3.0, beside.y - 8.0, width + 6.0, 16.0);
                paint.rounded(behind, 2.0, PAPER.alpha(0.82));
                write(paint, beside, &thing.remark, letters, MAGENTA, Side::Left);
            }
            kind => glyph::kind(paint, kind, at, MAGENTA, PAPER),
        }
    }

    /// Names what the mouse is on. Without one, what is picked.
    fn draw_tag(
        &self,
        paint: &mut Painter,
        level: &Level,
        view: Area,
        at: impl Fn(Point) -> Point,
    ) {
        let who = if self.pointed == Picked::Nothing {
            self.picked
        } else {
            self.pointed
        };
        let (place, words) = match who {
            Picked::Nothing => return,
            Picked::Thing(index) => {
                let thing = &level.things[index];
                if thing.kind == Kind::Note || !self.shows(Group::Things(thing.kind)) {
                    return;
                }
                (thing.place, &thing.name)
            }
            Picked::Route(index) => {
                if !self.shows(Group::Routes) {
                    return;
                }
                let course = &self.courses[index];
                let route = &level.routes[index];
                let size = Size::new(width_of(paint, &route.name, TAG_TYPE) + 12.0, TAG_HEIGHT);
                let tag = route_tag(route, course, size, view, at);
                draw_name(paint, tag, &route.name);
                return;
            }
        };
        let width = width_of(paint, words, TAG_TYPE) + 12.0;
        let place = at(place);
        let left = (place.x + 13.0).min(view.right() - width - 4.0);
        draw_name(
            paint,
            Area::new(left, place.y - 27.0, width, TAG_HEIGHT),
            words,
        );
    }
}

/// The middle of the number of a corner that is drawn at a place.
fn number_place(route: &Route, corner: usize, at: Point) -> Point {
    const AWAY: f32 = 14.0;
    let side = route.free_side(corner);
    Point::new(at.x + side.x * AWAY, at.y + side.y * AWAY)
}

fn draw_name(paint: &mut Painter, tag: Area, name: &str) {
    paint.rounded(tag, 2.0, MAGENTA);
    write(paint, tag.center(), name, TAG_TYPE, PAPER, Side::Middle);
}

/// Finds room for a route's name beside one of its legs, off its line and its numbers. Long legs
/// come first.
fn route_tag(
    route: &Route,
    course: &Course,
    size: Size,
    view: Area,
    at: impl Fn(Point) -> Point,
) -> Area {
    let beside = |along: f32, side: f32| {
        let (place, heading) = course.at(along);
        let place = at(place);
        let (sin, cos) = heading.to_radians().sin_cos();
        // Far enough along the line's side for the whole tag to be clear of it.
        let away = side * (sin.abs() * size.width / 2.0 + cos.abs() * size.height / 2.0 + 7.0);
        let middle = Point::new(place.x + sin * away, place.y - cos * away);
        Area::new(
            middle.x - size.width / 2.0,
            middle.y - size.height / 2.0,
            size.width,
            size.height,
        )
    };
    let is_free = |tag: &Area| {
        let (near_corner, near_number) = (tag.grow(7.0), tag.grow(9.0));
        let mut corners = route.points.iter().enumerate().map(|(index, point)| {
            let place = at(*point);
            (place, number_place(route, index, place))
        });
        let mut stops = course.stops.iter().map(|stop| at(stop.place));
        view.grow(-4.0).contains(Point::new(tag.x, tag.y))
            && view
                .grow(-4.0)
                .contains(Point::new(tag.right(), tag.bottom()))
            && !corners.any(|(corner, number)| {
                near_corner.contains(corner) || near_number.contains(number)
            })
            && !stops.any(|stop| tag.grow(3.0).contains(stop))
    };
    let mut legs: Vec<(f32, f32)> = course
        .marks
        .windows(2)
        .map(|leg| (leg[0], leg[1]))
        .collect();
    legs.sort_by(|one, other| (other.1 - other.0).total_cmp(&(one.1 - one.0)));
    let mut places = legs.iter().flat_map(|&(from, to)| {
        let along = move |share: f32| from + (to - from) * share;
        [0.5, 0.35, 0.65]
            .into_iter()
            .flat_map(move |share| [(along(share), 1.0), (along(share), -1.0)])
    });
    places
        .clone()
        .map(|(along, side)| beside(along, side))
        .find(is_free)
        .or_else(|| places.next().map(|(along, side)| beside(along, side)))
        .unwrap_or_default()
}

fn draw_corners(paint: &mut Painter, points: &[Point], at: impl Fn(Point) -> Point) {
    for point in points {
        let place = at(*point);
        let corner = Area::new(place.x - 4.0, place.y - 4.0, 8.0, 8.0);
        paint.rect(corner, PAPER);
        paint.outline(corner, 0.0, 2.0, MAGENTA);
    }
}

/// Numbers the corners, each on the side that the route bends away from.
fn draw_corner_numbers(paint: &mut Painter, route: &Route, at: impl Fn(Point) -> Point) {
    let letters = Type::new(SMALL, MEDIUM);
    for (index, point) in route.points.iter().enumerate() {
        let middle = number_place(route, index, at(*point));
        let words = (index + 1).to_string();
        let width = width_of(paint, &words, letters) + 4.0;
        let behind = Area::new(middle.x - width / 2.0, middle.y - 6.5, width, 13.0);
        paint.rounded(behind, 2.0, PAPER.alpha(0.8));
        write(paint, middle, &words, letters, MAGENTA, Side::Middle);
    }
}

/// A dot with a nose on the side that it looks to. 0 degrees is to the right.
fn draw_person(paint: &mut Painter, at: Point, heading: f32) {
    let (sin, cos) = heading.to_radians().sin_cos();
    let nose = Point::new(at.x + cos * 8.5, at.y + sin * 8.5);
    paint.line(at, nose, 4.0, PAPER);
    paint.line(at, nose, 2.0, MAGENTA);
    glyph::kind(paint, Kind::Person, at, MAGENTA, PAPER);
}
