//! The cross-section below the map: the ground along the picked route, as if cut with a knife.

use std::rc::Rc;

use kroma::{Area, Color, Painter, Path, Point, Role, Size, State, Ui};

use crate::app::{Picked, Skerry};
use crate::ink::{
    COAST, CONTOUR_DARK, EARTH, INK, LINE, MAGENTA, MEDIUM, NORMAL, PAPER, QUIET, SEMIBOLD, SHELF,
    SMALL,
};
use crate::land::Land;
use crate::level::Level;
use crate::parts::{Side, Type, width_of, write};
use crate::route::{Course, TOO_STEEP};

const LEFT: f32 = 70.0;
const RIGHT: f32 = 22.0;
const TOP: f32 = 34.0;
const BOTTOM: f32 = 20.0;

pub fn profile(ui: &mut Ui, skerry: &mut Skerry, courses: &Rc<[Course]>, size: Size) {
    let mut panel = ui
        .custom(Role::Image, "The ground along the route")
        .size(size.width, size.height);
    let length = courses[skerry.route].length();
    let width = (size.width - LEFT - RIGHT).max(1.0);
    skerry.mark = panel
        .hovered_at()
        .filter(|point| point.x >= LEFT && point.x <= LEFT + width)
        .map(|point| (point.x - LEFT) / width * length);
    let section = Section {
        land: skerry.land.clone(),
        level: skerry.level.clone(),
        courses: courses.clone(),
        route: skerry.route,
        is_picked: skerry.picked == Picked::Route(skerry.route),
        time: skerry.time,
        mark: skerry.mark,
    };
    panel.draw(move |paint: &mut Painter, panel: &State| section.draw(paint, panel.area));
}

struct Section {
    land: Rc<Land>,
    level: Rc<Level>,
    courses: Rc<[Course]>,
    route: usize,
    is_picked: bool,
    time: f32,
    mark: Option<f32>,
}

/// Where lengths and heights go in the panel.
struct Scale {
    area: Area,
    length: f32,
    lowest: f32,
    highest: f32,
}

impl Scale {
    fn at(&self, along: f32, height: f32) -> Point {
        let share = (height - self.lowest) / (self.highest - self.lowest);
        Point::new(
            self.area.x + along / self.length * self.area.width,
            self.area.bottom() - share * self.area.height,
        )
    }
}

impl Section {
    fn draw(&self, paint: &mut Painter, area: Area) {
        paint.rect(area, PAPER);
        paint.rect(Area::new(area.x, area.y, area.width, 1.0), LINE);
        let course = &self.courses[self.route];
        let heights: Vec<(f32, f32)> = course
            .stops
            .iter()
            .map(|stop| (stop.along, self.land.at(stop.place)))
            .collect();
        let low = heights
            .iter()
            .map(|(_, height)| *height)
            .fold(0.0, f32::min);
        let high = heights
            .iter()
            .map(|(_, height)| *height)
            .fold(0.0, f32::max);
        let scale = Scale {
            area: Area::new(
                area.x + LEFT,
                area.y + TOP,
                area.width - LEFT - RIGHT,
                area.height - TOP - BOTTOM,
            ),
            length: course.length().max(1.0),
            lowest: (low / 10.0).floor() * 10.0,
            // A flat route stays flat, and doesn't fill the panel with its smallest bumps.
            highest: ((high + 6.0) / 10.0).ceil().max(3.0) * 10.0,
        };
        self.draw_title(paint, area, course);
        self.draw_axis(paint, &scale);
        self.draw_ground(paint, &scale, &heights);
        self.draw_steep(paint, &scale, course);
        self.draw_corners(paint, &scale, course);
        self.draw_walker(paint, &scale, course);
        self.draw_mark(paint, &scale, course);
    }

    fn draw_title(&self, paint: &mut Painter, area: Area, course: &Course) {
        let at = Point::new(area.x + 14.0, area.y + 18.0);
        let letters = Type::new(14.0, SEMIBOLD);
        let color = if self.is_picked { MAGENTA } else { INK };
        let name = &self.level.routes[self.route].name;
        let width = write(paint, at, name, letters, color, Side::Left);
        let walk = course.walk(&self.land);
        let words = format!(
            "{:.0} m long, {:.0} m up and {:.0} m down",
            course.length(),
            walk.up,
            walk.down
        );
        let beside = Point::new(at.x + width + 10.0, at.y + 0.5);
        write(
            paint,
            beside,
            &words,
            Type::new(SMALL, NORMAL),
            QUIET,
            Side::Left,
        );
    }

    fn draw_axis(&self, paint: &mut Painter, scale: &Scale) {
        let small = Type::new(SMALL, NORMAL);
        let range = scale.highest - scale.lowest;
        let step = if range > 90.0 { 50.0 } else { 20.0 };
        let mut height = (scale.lowest / step).ceil() * step;
        while height <= scale.highest {
            let at = scale.at(0.0, height);
            paint.rect(
                Area::new(at.x, at.y, scale.area.width, 1.0),
                LINE.alpha(0.6),
            );
            let words = if height == 0.0 {
                "sea".to_owned()
            } else {
                format!("{height:.0} m")
            };
            write(
                paint,
                Point::new(at.x - 8.0, at.y),
                &words,
                small,
                QUIET,
                Side::Right,
            );
            height += step;
        }
        let every = if scale.length > 700.0 { 200.0 } else { 100.0 };
        for number in 0..=(scale.length / every) as usize {
            let along = number as f32 * every;
            let at = scale.at(along, scale.lowest);
            paint.rect(Area::new(at.x, at.y, 1.0, 4.0), QUIET);
            let below = Point::new(at.x, at.y + 11.0);
            let words = format!("{along:.0}");
            write(paint, below, &words, small, QUIET, Side::Middle);
        }
    }

    fn draw_ground(&self, paint: &mut Painter, scale: &Scale, heights: &[(f32, f32)]) {
        if scale.lowest < 0.0 {
            let (from, to) = (scale.at(0.0, 0.0), scale.at(scale.length, scale.lowest));
            paint.rect(
                Area::new(from.x, from.y, to.x - from.x, to.y - from.y),
                SHELF,
            );
            paint.rect(Area::new(from.x, from.y, to.x - from.x, 1.0), COAST);
        }
        let mut line = Path::new();
        for (index, (along, height)) in heights.iter().enumerate() {
            let at = scale.at(*along, *height);
            line = if index == 0 {
                line.move_to(at)
            } else {
                line.line_to(at)
            };
        }
        let inside = line
            .clone()
            .line_to(scale.at(scale.length, scale.lowest))
            .line_to(scale.at(0.0, scale.lowest))
            .close();
        paint.fill(&inside, EARTH);
        paint.stroke(&line, 1.6, CONTOUR_DARK);
    }

    fn draw_steep(&self, paint: &mut Painter, scale: &Scale, course: &Course) {
        let height = |along: f32| self.land.at(course.at(along).0);
        let mut free_from = f32::MIN;
        for (from, to) in course.too_steep(&self.land) {
            let mut line = Path::new().move_to(scale.at(from, height(from)));
            let mut worst = (0.0, from);
            let stops = course.stops.iter().map(|stop| stop.along);
            for along in stops.filter(|along| *along >= from && *along <= to) {
                line = line.line_to(scale.at(along, height(along)));
                let steepness = course.steepness(&self.land, along);
                if steepness > worst.0 {
                    worst = (steepness, along);
                }
            }
            paint.stroke(&line, 4.0, MAGENTA);
            let words = format!("{:.0}°", worst.0.max(TOO_STEEP));
            let mut at = scale.at(worst.1, height(from).max(height(to)));
            at.x = at.x.max(scale.area.x + 12.0);
            let letters = Type::new(SMALL, MEDIUM);
            // Two steep places next to each other share the number of the first.
            if at.x > free_from {
                let above = Point::new(at.x, at.y - 10.0);
                write(paint, above, &words, letters, MAGENTA, Side::Middle);
                free_from = at.x + width_of(paint, &words, letters) + 6.0;
            }
        }
    }

    fn draw_corners(&self, paint: &mut Painter, scale: &Scale, course: &Course) {
        let letters = Type::new(SMALL, MEDIUM);
        for (index, along) in course.marks.iter().enumerate() {
            let on_ground = scale.at(*along, self.land.at(course.at(*along).0));
            let foot = scale.at(*along, scale.lowest);
            let line = Area::new(on_ground.x, on_ground.y, 1.0, foot.y - on_ground.y);
            paint.rect(line, CONTOUR_DARK.alpha(0.35));
            // The start of a round comes back at its end.
            let number = index % self.level.routes[self.route].points.len() + 1;
            let words = number.to_string();
            // The last one has more room on its left.
            let (beside, side) = if index + 1 == course.marks.len() {
                (-3.0, Side::Right)
            } else {
                (4.0, Side::Left)
            };
            // Low ground has no room inside, so the number stands on it, left of the next one.
            let has_room = foot.y - on_ground.y > 14.0;
            let (y, beside, side) = if has_room {
                (foot.y - 8.0, beside, side)
            } else {
                (on_ground.y - 10.0, 4.0, Side::Right)
            };
            let at = Point::new(on_ground.x + beside, y);
            write(paint, at, &words, letters, CONTOUR_DARK, side);
        }
    }

    fn draw_walker(&self, paint: &mut Painter, scale: &Scale, course: &Course) {
        let (place, _) = self.level.routes[self.route].at_time(course, self.time);
        let (along, _) = course.nearest(place);
        let at = scale.at(along, self.land.at(place).max(0.0));
        let above = Point::new(at.x, at.y - 4.0);
        paint.circle(above, 5.4, PAPER);
        paint.circle(above, 4.2, MAGENTA);
    }

    fn draw_mark(&self, paint: &mut Painter, scale: &Scale, course: &Course) {
        let Some(along) = self.mark else {
            return;
        };
        let height = self.land.at(course.at(along).0);
        let at = scale.at(along, height);
        let line = Area::new(at.x, scale.area.y, 1.0, scale.area.height);
        paint.rect(line, INK);
        paint.circle(at, 3.0, INK);
        let steepness = course.steepness(&self.land, along);
        let words = format!("{height:.0} m, {steepness:.0}°");
        let letters = Type::new(SMALL, MEDIUM);
        let width = width_of(paint, &words, letters) + 12.0;
        let left = (at.x + 6.0).min(scale.area.right() - width);
        let tag = Area::new(left, scale.area.y - 8.0, width, 18.0);
        let color: Color = INK;
        paint.rounded(tag, 2.0, color);
        write(paint, tag.center(), &words, letters, PAPER, Side::Middle);
    }
}
