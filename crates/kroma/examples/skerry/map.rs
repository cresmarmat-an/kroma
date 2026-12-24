//! The map in the middle: what the mouse does on it, and how its parts come together.

use std::rc::Rc;

use kroma::{Area, Painter, Point, Role, Size, State, Ui};

use crate::app::{BETWEEN_FRAMES, Group, Picked, Skerry, Tool};
use crate::ink::{INK, LINE, MARGIN, MEDIUM, NORMAL, PAPER, QUIET, SMALL};
use crate::land::{Brush, HEIGHT, Land, WIDTH, is_on_sheet};
use crate::level::{Level, Scenery};
use crate::marks::Marks;
use crate::parts::{Side, Type, write};
use crate::route::{Course, distance};
use crate::sheet::{GRID, Sheet};

/// The margin around the sheet, where the grid is numbered.
const TOP: f32 = 20.0;
const LEFT: f32 = 26.0;
/// How far from the mouse's tag a number in the margin has to stay, from middle to middle.
const TAG_REACH: f32 = 20.0;
const REST: f32 = 6.0;

const ZOOMS: [f32; 9] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0];
/// How far the wheel turns for one step of the zoom, in pixels.
const WHEEL_STEP: f32 = 48.0;
/// How close the mouse has to be to something, in pixels.
const TOUCH: f32 = 9.0;
/// Metres that a brush raises the ground in one frame.
const BRUSH_STRENGTH: f32 = 0.5;
const SMOOTH_STRENGTH: f32 = 0.35;

/// The part of the land that shows.
pub struct View {
    pub center: Point,
    pub zoom: f32,
    /// How much of the land fits, in metres.
    pub shown: Size,
    /// What the wheel has turned towards the next step.
    turned: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            center: Point::new(574.0, 372.0),
            zoom: 1.0,
            shown: Size::default(),
            turned: 0.0,
        }
    }
}

/// What the mouse holds on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// A route that was only clicked.
    Still,
    Sheet,
    Thing(usize),
    Corner(usize),
    Brush(Brush),
}

impl View {
    /// The next larger or smaller zoom, if there is one.
    fn next_zoom(&self, larger: bool) -> Option<f32> {
        if larger {
            ZOOMS.into_iter().find(|zoom| *zoom > self.zoom)
        } else {
            ZOOMS.into_iter().rev().find(|zoom| *zoom < self.zoom)
        }
    }

    pub fn can_zoom(&self, larger: bool) -> bool {
        self.next_zoom(larger).is_some()
    }
}

impl Skerry {
    /// Goes to the next larger or smaller zoom, around a place that stays where it is.
    pub fn zoom(&mut self, larger: bool, around: Point) {
        if let Some(next) = self.view.next_zoom(larger) {
            let share = self.view.zoom / next;
            self.view.center.x = around.x + (self.view.center.x - around.x) * share;
            self.view.center.y = around.y + (self.view.center.y - around.y) * share;
            self.view.zoom = next;
            self.redraw();
        }
    }

    fn take_hold(&self, place: Point, courses: &[Course]) -> (Grip, Picked) {
        let reach = TOUCH / self.view.zoom;
        if let Tool::Land(brush) = self.tool {
            return (Grip::Brush(brush), self.picked);
        }
        if let Picked::Route(route) = self.picked {
            let points = &self.level.routes[route].points;
            let corner = points
                .iter()
                .position(|point| distance(*point, place) < reach);
            if let Some(corner) = corner {
                return (Grip::Corner(corner), self.picked);
            }
        }
        match self.under(place, courses) {
            Picked::Thing(thing) => (Grip::Thing(thing), Picked::Thing(thing)),
            Picked::Route(route) => (Grip::Still, Picked::Route(route)),
            Picked::Nothing => (Grip::Sheet, self.picked),
        }
    }

    /// The thing or the route at a place, if it isn't hidden.
    fn under(&self, place: Point, courses: &[Course]) -> Picked {
        let reach = TOUCH / self.view.zoom;
        let things = self.level.things.iter().enumerate();
        let nearest = things
            .filter(|(_, thing)| !self.is_hidden(Group::Things(thing.kind)))
            .map(|(index, thing)| (index, distance(thing.place, place)))
            .min_by(|one, other| one.1.total_cmp(&other.1));
        if let Some((index, _)) = nearest.filter(|(_, away)| *away < reach) {
            return Picked::Thing(index);
        }
        if self.is_hidden(Group::Routes) {
            return Picked::Nothing;
        }
        courses
            .iter()
            .position(|course| course.nearest(place).1 < reach * 0.7)
            .map_or(Picked::Nothing, Picked::Route)
    }

    /// Puts a new corner into the picked route, on the leg that is closest.
    fn add_corner(&mut self, place: Point, courses: &[Course]) -> Grip {
        let Picked::Route(route) = self.picked else {
            return Grip::Sheet;
        };
        let course = &courses[route];
        let along = course.nearest(place).0;
        let before = course.marks.iter().filter(|mark| **mark <= along).count();
        let points = &mut self.level_mut().routes[route].points;
        let index = before.clamp(1, points.len());
        points.insert(index, place);
        Grip::Corner(index)
    }

    fn move_held(&mut self, place: Point, dragged: Point) {
        let zoom = self.view.zoom;
        let (across, down) = (dragged.x / zoom, dragged.y / zoom);
        let on_land =
            |point: Point| Point::new(point.x.clamp(0.0, WIDTH), point.y.clamp(0.0, HEIGHT));
        let Some(grip) = self.grip else {
            return;
        };
        if let Grip::Brush(brush) = grip {
            let strength = if brush == Brush::Smooth {
                SMOOTH_STRENGTH
            } else {
                BRUSH_STRENGTH
            };
            self.brush(brush, place, strength);
            return;
        }
        if dragged == Point::default() {
            return;
        }
        match grip {
            Grip::Still | Grip::Brush(_) => {}
            Grip::Sheet => {
                let center = self.view.center;
                self.view.center = on_land(Point::new(center.x - across, center.y - down));
            }
            Grip::Thing(index) => {
                let thing = &mut self.level_mut().things[index];
                thing.place = on_land(Point::new(thing.place.x + across, thing.place.y + down));
            }
            Grip::Corner(corner) => {
                if let Picked::Route(route) = self.picked {
                    let point = &mut self.level_mut().routes[route].points[corner];
                    *point = on_land(Point::new(point.x + across, point.y + down));
                }
            }
        }
    }
}

/// The sheet inside its margins.
fn inside(area: Area) -> Area {
    Area::new(
        area.x + LEFT,
        area.y + TOP,
        (area.width - LEFT - REST).max(1.0),
        (area.height - TOP - REST).max(1.0),
    )
}

pub fn map(ui: &mut Ui, skerry: &mut Skerry, courses: &Rc<[Course]>, size: Size) {
    let mut map = ui
        .custom(Role::Image, "The map")
        .size(size.width, size.height)
        .draggable();
    let sheet = inside(Area::new(0.0, 0.0, size.width, size.height));
    let held = map.held_at();
    let over = map.hovered_at().filter(|point| sheet.contains(*point));
    let dragged = Point::new(map.dragged_across(), -map.dragged_up());
    let wheel = map.scrolled();

    let middle = sheet.center();
    let on_land = |view: &View, point: Point| {
        Point::new(
            view.center.x + (point.x - middle.x) / view.zoom,
            view.center.y + (point.y - middle.y) / view.zoom,
        )
    };
    skerry.mouse = over.map(|point| on_land(&skerry.view, point));
    if let Some(mouse) = skerry.mouse {
        skerry.view.turned += wheel;
        while skerry.view.turned.abs() >= WHEEL_STEP {
            let towards = skerry.view.turned.signum();
            skerry.view.turned -= towards * WHEEL_STEP;
            skerry.zoom(towards < 0.0, mouse);
        }
    }
    match held.map(|point| on_land(&skerry.view, point)) {
        Some(place) if skerry.grip.is_none() => {
            let (mut grip, mut picked) = skerry.take_hold(place, courses);
            if skerry.tool == Tool::Corner && !matches!(grip, Grip::Corner(_)) {
                (grip, picked) = (skerry.add_corner(place, courses), skerry.picked);
            }
            skerry.grip = Some(grip);
            skerry.pick(picked);
            skerry.busy = true;
        }
        Some(place) => {
            skerry.move_held(place, dragged);
            skerry.busy = true;
        }
        None => skerry.grip = None,
    }
    skerry.pointed = match skerry.mouse.filter(|_| held.is_none()) {
        Some(mouse) if skerry.tool == Tool::Pick => skerry.under(mouse, courses),
        _ => skerry.pointed_in_list,
    };
    let zoom = skerry.view.zoom;
    skerry.view.shown = Size::new(sheet.width / zoom, sheet.height / zoom);

    let picture = Picture {
        land: skerry.land.clone(),
        level: skerry.level.clone(),
        scenery: skerry.scenery.clone(),
        sheet: skerry.sheet.clone(),
        marks: Marks::new(skerry, courses),
        center: skerry.view.center,
        mouse: skerry.mouse.filter(|mouse| is_on_sheet(*mouse)),
    };
    map.draw(move |paint: &mut Painter, map: &State| picture.draw(paint, map.area));
    // A brush goes on for as long as it is held, even in one place.
    if matches!(skerry.grip, Some(Grip::Brush(_))) {
        ui.wake_after(BETWEEN_FRAMES);
    }
}

/// Everything that one frame of the map needs.
struct Picture {
    land: Rc<Land>,
    level: Rc<Level>,
    scenery: Rc<Scenery>,
    sheet: Rc<Sheet>,
    marks: Marks,
    center: Point,
    mouse: Option<Point>,
}

impl Picture {
    fn draw(&self, paint: &mut Painter, area: Area) {
        let view = inside(area);
        let zoom = self.sheet.zoom;
        let middle = view.center();
        // On whole pixels, so tiles meet without a gap.
        let whole = |length: f32, pixel: f32| (length / pixel).round() * pixel;
        let pixel = paint.pixel();
        let origin = Point::new(
            whole(middle.x - self.center.x * zoom, pixel),
            whole(middle.y - self.center.y * zoom, pixel),
        );
        paint.rect(area, MARGIN);
        paint.clipped(view, 0.0, |paint| {
            self.sheet
                .draw(paint, &self.land, &self.scenery, origin, view);
            self.marks
                .draw(paint, &self.land, &self.level, origin, view);
        });
        paint.outline(view.grow(1.0), 0.0, 1.0, INK);
        paint.outline(view.grow(3.5), 0.0, 1.0, LINE);
        self.draw_numbers(paint, area, view, origin);
    }

    /// Numbers the grid in the margin, and shows there where the mouse is.
    fn draw_numbers(&self, paint: &mut Painter, area: Area, view: Area, origin: Point) {
        let zoom = self.sheet.zoom;
        let letters = Type::new(SMALL, MEDIUM);
        let hundreds = |length: f32| (length / GRID) as usize;
        let mouse = self.mouse.map(|mouse| {
            let at = Point::new(origin.x + mouse.x * zoom, origin.y + mouse.y * zoom);
            (mouse, at)
        });
        let (across, down) = mouse.map_or((None, None), |(_, at)| (Some(at.x), Some(at.y)));
        // A number that the mouse's own tag would cover in part is left out.
        let is_covered =
            |tag: Option<f32>, number: f32| tag.is_some_and(|tag| (tag - number).abs() < TAG_REACH);
        for number in 0..=hundreds(WIDTH) {
            let x = origin.x + number as f32 * GRID * zoom;
            if x > view.x + 8.0 && x < view.right() - 8.0 && !is_covered(across, x) {
                let place = Point::new(x, area.y + TOP / 2.0 - 1.0);
                write(
                    paint,
                    place,
                    &number.to_string(),
                    letters,
                    QUIET,
                    Side::Middle,
                );
            }
        }
        for number in 0..=hundreds(HEIGHT) {
            let y = origin.y + number as f32 * GRID * zoom;
            if y > view.y + 8.0 && y < view.bottom() - 8.0 && !is_covered(down, y) {
                let place = Point::new(area.x + LEFT / 2.0 - 1.0, y);
                write(
                    paint,
                    place,
                    &number.to_string(),
                    letters,
                    QUIET,
                    Side::Middle,
                );
            }
        }
        if let Some((mouse, at)) = mouse {
            let small = Type::new(SMALL, NORMAL);
            let across = Area::new(at.x - 15.0, area.y + 1.0, 30.0, TOP - 5.0);
            let down = Area::new(area.x + 1.0, at.y - 8.0, LEFT - 6.0, 16.0);
            for (tag, value) in [(across, mouse.x), (down, mouse.y)] {
                paint.rounded(tag, 2.0, INK);
                write(
                    paint,
                    tag.center(),
                    &format!("{value:.0}"),
                    small,
                    PAPER,
                    Side::Middle,
                );
            }
        }
    }
}
