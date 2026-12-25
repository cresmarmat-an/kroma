//! What the app remembers, and how all of it moves on.

use std::rc::Rc;

use kroma::{Path, Point, Role, Style, Ui};

use crate::art::plan::Slab;
use crate::buoy::Buoy;
use crate::layout::{GAP, HEIGHT, Panels, SCENE_AREA, WIDTH};
use crate::place::{PLACES, Photos, photos};
use crate::scene::{self, Surface, Touched};
use crate::sheet::{Dive, Going, Order, Sheet, button, clear_around, on};
use crate::signs::{self, Signs};
use crate::water::{Disc, Water};
use crate::{cards, chart};

/// How long it takes to go down, and to come up again, in seconds.
const WAY_DOWN: f32 = 9.0;
const WAY_UP: f32 = 5.0;
/// How long one photo takes to become another.
const CHANGE: f32 = 0.9;
/// How long the long waves take to rise and to rest.
const SWELLS: f32 = 1.4;
/// A window smaller than this part of the sheet shows only a part of it.
const SMALLEST: f32 = 0.3;

pub struct Planner {
    photos: Photos,
    slabs: Rc<[Slab]>,
    /// The panels before the button pushes anything away.
    whole: Rc<Panels>,
    buoy: Buoy,
    /// Where the water saw the button last.
    felt: Point,
    is_held: bool,
    water: Water,
    order: Order,
    former: Order,
    change: f32,
    dive: Dive,
    waves: Option<bool>,
    swell: f32,
    time: f32,
    torch: bool,
    /// Where the mouse was on the photo last.
    pointer: Option<Point>,
    lit: Point,
    shows_credits: bool,
    is_briefing: bool,
    checked: [bool; 4],
    in_feet: bool,
    probe: Option<f32>,
}

impl Planner {
    pub fn new() -> Result<Self, kroma::ImageError> {
        let whole = Panels::new();
        Ok(Self {
            photos: photos()?,
            slabs: chart::slabs(),
            water: Water::new(SCENE_AREA, &whole.scene),
            whole: Rc::new(whole),
            buoy: Buoy::new(),
            felt: Buoy::new().middle(),
            is_held: false,
            order: [0, 1, 2],
            former: [0, 1, 2],
            change: 1.0,
            dive: Dive {
                way: 0.0,
                going: Going::Nowhere,
            },
            waves: None,
            swell: 1.0,
            time: 0.0,
            torch: false,
            pointer: None,
            lit: Point::new(690.0, 400.0),
            shows_credits: false,
            is_briefing: false,
            checked: [true, false, false, false],
            in_feet: false,
            probe: None,
        })
    }

    pub fn show(&mut self, ui: &mut Ui) {
        // Long waves never rest, so somebody who wants a calm screen gets them only when asked for.
        let calm = ui.wants_calm();
        let waves = *self.waves.get_or_insert(!calm);
        let seconds = if self.is_busy(waves) {
            ui.animate()
        } else {
            0.0
        };
        self.go_on(seconds, waves, calm);

        let window = ui.window_size();
        let zoom = (window.width / WIDTH)
            .min(window.height / HEIGHT)
            .max(SMALLEST);
        let origin = Point::new((window.width - WIDTH) / 2.0, (window.height - HEIGHT) / 2.0);
        let sheet = Rc::new(self.sheet(origin));
        ui.at(origin.x, origin.y, |ui| self.fill(ui, &sheet, seconds))
            .width(WIDTH)
            .height(HEIGHT)
            .style(Style::new().scale(zoom));
    }

    /// Whether anything still moves, so the next frame should follow at once.
    fn is_busy(&self, waves: bool) -> bool {
        waves
            || self.swell > 0.0
            || self.is_held
            || self.buoy.is_moving()
            || self.change < 1.0
            || matches!(self.dive.going, Going::Down | Going::Up)
            || !self.water.is_flat()
    }

    fn go_on(&mut self, seconds: f32, waves: bool, calm: bool) {
        if calm {
            self.buoy.arrive(self.is_held);
        } else {
            self.buoy.run(seconds, self.is_held);
        }
        let now = self.buoy.middle();
        let disc = Disc {
            middle: now,
            radius: self.buoy.radius() + GAP,
        };
        self.water
            .push(disc, Point::new(now.x - self.felt.x, now.y - self.felt.y));
        self.felt = now;
        self.water.run(seconds);

        let toward = if waves { 1.0 } else { -1.0 };
        self.swell = (self.swell + toward * seconds / SWELLS).clamp(0.0, 1.0);
        self.time += seconds * self.swell.max(0.25);
        self.change = if calm {
            1.0
        } else {
            (self.change + seconds / CHANGE).min(1.0)
        };
        if self.change == 1.0 {
            self.former = self.order;
        }
        let share = (seconds * 14.0).min(1.0);
        if let Some(pointer) = self.pointer {
            self.lit.x += (pointer.x - self.lit.x) * share;
            self.lit.y += (pointer.y - self.lit.y) * share;
        }
        self.sink(seconds);
    }

    /// Goes down to the deepest point, and up again: on along the course, or back from halfway.
    fn sink(&mut self, seconds: f32) {
        let bottom = PLACES[self.order[0]].deepest().0;
        let way = &mut self.dive.way;
        let toward = |way: f32, aim: f32, far: f32| way + (aim - way).clamp(-far, far);
        match self.dive.going {
            Going::Down => {
                *way = toward(*way, bottom, bottom * seconds / WAY_DOWN);
                if *way == bottom {
                    self.dive.going = Going::AtTheBottom;
                }
            }
            Going::Up => {
                let aim = if *way < bottom { 0.0 } else { 1.0 };
                *way = toward(*way, aim, (1.0 - bottom) * seconds / WAY_UP);
                if *way == aim {
                    self.dive = Dive {
                        way: 0.0,
                        going: Going::Nowhere,
                    };
                }
            }
            Going::Nowhere | Going::AtTheBottom => {}
        }
    }

    fn sheet(&self, origin: Point) -> Sheet {
        let (middle, radius) = (self.buoy.middle(), self.buoy.radius());
        Sheet {
            origin,
            panels: self.whole.around(middle, radius),
            buoy: Path::circle(middle, radius),
            photos: self.photos.clone(),
            order: self.order,
            former: self.former,
            change: self.change,
            dive: self.dive,
            in_feet: self.in_feet,
        }
    }

    fn fill(&mut self, ui: &mut Ui, sheet: &Rc<Sheet>, seconds: f32) {
        let surface = Surface {
            shader: scene::shader(),
            waves: self.water.grid(),
            time: self.time,
            swell: self.swell,
            torch: self.torch.then_some(self.lit),
            shows_credits: self.shows_credits,
        };
        let touched = scene::add(ui, sheet, surface);
        self.stir(touched);
        if let Some(place) = chart::add(ui, sheet, &self.slabs) {
            let slot = self.order.iter().position(|other| *other == place);
            self.swap(slot.unwrap_or(0));
        }
        if let Some(slot) = cards::photos(ui, sheet) {
            self.swap(slot);
        }
        cards::next_drop(ui, sheet, &mut self.is_briefing, &mut self.checked);
        cards::deepest(ui, sheet, &mut self.probe);
        cards::unit(ui, sheet, &mut self.in_feet);
        let mut waves = self.waves.unwrap_or(true);
        let called = signs::add(
            ui,
            sheet,
            Signs {
                waves: &mut waves,
                torch: &mut self.torch,
                credits: &mut self.shows_credits,
                is_away: !self.buoy.is_home(),
            },
        );
        self.waves = Some(waves);
        if called {
            self.buoy.go_home();
        }
        self.add_button(ui, sheet, seconds);
    }

    /// Waves that follow the mouse, and a large one where the water is pressed.
    fn stir(&mut self, touched: Touched) {
        if let (Some(before), Some(now)) = (self.pointer, touched.at) {
            let far = (now.x - before.x).hypot(now.y - before.y);
            let steps = (far / 12.0).ceil();
            for step in 0..steps as u32 {
                let share = (step + 1) as f32 / steps;
                let place = Point::new(
                    before.x + (now.x - before.x) * share,
                    before.y + (now.y - before.y) * share,
                );
                self.water.touch(place, 24.0, -0.07 * (far / steps / 12.0));
            }
        }
        if let Some(place) = touched.at.or(self.pointer).filter(|_| touched.splashed) {
            self.water.touch(place, 40.0, -2.2);
        }
        self.pointer = touched.at;
    }

    /// Shows another place in the big panel. The one that was there takes its panel.
    fn swap(&mut self, slot: usize) {
        if slot == 0 || slot >= self.order.len() {
            return;
        }
        self.former = self.order;
        self.order.swap(0, slot);
        self.change = 0.0;
        self.dive = Dive {
            way: 0.0,
            going: Going::Nowhere,
        };
        self.water.touch(
            Point::new(SCENE_AREA.right() - 120.0, SCENE_AREA.center().y),
            90.0,
            -1.8,
        );
    }

    fn add_button(&mut self, ui: &mut Ui, sheet: &Rc<Sheet>, seconds: f32) {
        let (buoy, whole) = (self.buoy, self.whole.clone());
        let label = match sheet.dive.going {
            Going::Nowhere | Going::Up => "Dive",
            Going::Down | Going::AtTheBottom => "Surface",
        };
        let (middle, radius) = (buoy.middle(), buoy.radius());
        let was_held = self.is_held;
        let mut moved = Point::default();
        ui.at(middle.x - radius, middle.y - radius, |ui| {
            let mut control = ui
                .custom(Role::Button, label)
                .size(radius * 2.0, radius * 2.0)
                .movable();
            moved = control.moved();
            self.is_held = control.held_at().is_some();
            if control.sent_home() {
                self.buoy.go_home();
            }
            let clicked = control
                .draw(on(sheet, move |paint, sheet, state| {
                    clear_around(paint, &whole, &sheet.panels, &buoy);
                    button(paint, sheet, state, &buoy);
                }))
                .form(Path::circle((radius, radius), radius))
                .spill(40.0)
                .clicked();
            if clicked {
                self.dive.going = match self.dive.going {
                    Going::Nowhere | Going::Up => Going::Down,
                    Going::Down | Going::AtTheBottom => Going::Up,
                };
            }
        });
        match (was_held, self.is_held) {
            // A hand that rests loses its speed, so following it counts even then.
            (_, true) => self.buoy.follow(moved, seconds),
            (true, false) => {
                self.buoy.follow(moved, seconds);
                self.buoy.release(!ui.wants_calm());
            }
            (false, false) => self.buoy.nudge(moved),
        }
    }
}
