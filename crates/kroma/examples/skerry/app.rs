//! What the editor knows, and where its panels are.

use std::rc::Rc;
use std::time::{Duration, Instant};

use kroma::{Length, Point, Size, Ui};

use crate::land::{Brush, Land};
use crate::level::{self, Kind, Level, Scenery};
use crate::map::{Grip, View};
use crate::route::Course;
use crate::sheet::Sheet;
use crate::{bar, details, map, objects, profile, tools};

pub const SIZE: Size = Size::new(1360.0, 860.0);

pub const BAR: f32 = 40.0;
pub const STATUS: f32 = 26.0;
pub const TOOLS: f32 = 44.0;
const SIDE: f32 = 292.0;
const DETAILS: f32 = 316.0;
pub const PROFILE: f32 = 156.0;
/// Below this width there is only room for the map and what is picked on it.
const NARROW: f32 = 760.0;
const DETAILS_BELOW: f32 = 250.0;

/// How many seconds pass in the level in one second of play.
pub const PACE: f32 = 20.0;
/// Sixty pictures a second while something moves by itself, and none otherwise.
pub const BETWEEN_FRAMES: Duration = Duration::from_millis(16);
const MOST_SAVED: usize = 200;

const LAND: &[u8] = include_bytes!("level/north_shore.land");
const LEVEL: &str = include_str!("level/north_shore.map");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tool {
    Pick,
    Land(Brush),
    Corner,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Picked {
    #[default]
    Nothing,
    Route(usize),
    Thing(usize),
}

/// What can be shown and hidden together.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Routes,
    Things(Kind),
}

/// Everything that undo brings back.
#[derive(Clone)]
struct Saved {
    land: Rc<Land>,
    level: Rc<Level>,
}

impl Saved {
    fn is(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.land, &other.land) && Rc::ptr_eq(&self.level, &other.level)
    }
}

pub struct Skerry {
    pub land: Rc<Land>,
    pub level: Rc<Level>,
    pub scenery: Rc<Scenery>,
    pub sheet: Rc<Sheet>,
    pub view: View,
    pub tool: Tool,
    /// How far a brush reaches, in metres.
    pub reach: f32,
    pub picked: Picked,
    /// The route in the cross-section, also while a thing is picked.
    pub route: usize,
    /// What the mouse is on, on the map or in the list.
    pub pointed: Picked,
    /// What the mouse was on in the list when it was last described.
    pub pointed_in_list: Picked,
    /// A place on the route that the mouse is on, in metres from its start.
    pub mark: Option<f32>,
    /// Where the mouse is on the land.
    pub mouse: Option<Point>,
    pub search: String,
    pub hidden: Vec<Group>,
    pub grip: Option<Grip>,
    /// Whether something is being dragged, so that undo waits for the end of it.
    pub busy: bool,
    /// Seconds since the level began.
    pub time: f32,
    playing: Option<Instant>,
    past: Vec<Saved>,
    future: Vec<Saved>,
    settled: Saved,
}

impl Skerry {
    /// Opens the level that comes with the editor.
    pub fn open() -> Result<Self, String> {
        let land = Rc::new(Land::read(LAND)?);
        let (level, scenery) = level::read(LEVEL)?;
        let level = Rc::new(level);
        let view = View::default();
        Ok(Self {
            sheet: Rc::new(Sheet::new(&land, &scenery, view.zoom)),
            settled: Saved {
                land: land.clone(),
                level: level.clone(),
            },
            land,
            level,
            scenery: Rc::new(scenery),
            view,
            tool: Tool::Pick,
            reach: 40.0,
            picked: Picked::Route(0),
            route: 0,
            pointed: Picked::Nothing,
            pointed_in_list: Picked::Nothing,
            mark: None,
            mouse: None,
            search: String::new(),
            hidden: Vec::new(),
            grip: None,
            busy: false,
            time: 742.0,
            playing: None,
            past: Vec::new(),
            future: Vec::new(),
        })
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.play_on(ui);
        self.busy = false;
        let courses: Rc<[Course]> = self
            .level
            .routes
            .iter()
            .map(|route| route.course())
            .collect();
        let pointed = (self.pointed_in_list, self.mark);
        let (level, changes) = (self.level.clone(), self.past.len());
        let window = ui.window_size();
        let is_narrow = window.width < NARROW;
        let (side, below) = if is_narrow {
            (0.0, DETAILS_BELOW)
        } else {
            (SIDE, PROFILE)
        };
        let size = Size::new(
            (window.width - TOOLS - side).max(1.0),
            (window.height - BAR - STATUS - below).max(1.0),
        );
        ui.column(|ui| {
            bar::bar(ui, self, is_narrow);
            ui.row(|ui| {
                ui.column(|ui| {
                    ui.row(|ui| {
                        tools::strip(ui, self, size.height);
                        map::map(ui, self, &courses, size);
                    })
                    .gap(0.0);
                    if is_narrow {
                        ui.scroll(|ui| details::details(ui, self, &courses))
                            .padding(0.0)
                            .height(below);
                    } else {
                        profile::profile(ui, self, &courses, Size::new(TOOLS + size.width, below));
                    }
                })
                .gap(0.0)
                .width(TOOLS + size.width);
                if !is_narrow {
                    ui.column(|ui| {
                        objects::objects(ui, self, &courses);
                        ui.scroll(|ui| details::details(ui, self, &courses))
                            .gap(0.0)
                            .padding(0.0)
                            .height(DETAILS);
                    })
                    .gap(0.0)
                    .width(SIDE)
                    .height(Length::Fill(1.0));
                }
            })
            .gap(0.0)
            .height(Length::Fill(1.0));
            bar::status(ui, self, is_narrow);
        })
        .gap(0.0)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
        self.keep_history();
        /*
            What stands further up is already drawn, and learns of this in the next frame: the map
            of what the list points to, and the lines of a level or a history that just changed.
        */
        let is_changed = !Rc::ptr_eq(&level, &self.level) || changes != self.past.len();
        if is_changed || pointed != (self.pointed_in_list, self.mark) {
            ui.wake_after(Duration::ZERO);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    pub fn play_or_stop(&mut self) {
        self.playing = match self.playing {
            Some(_) => None,
            None => Some(Instant::now()),
        };
    }

    fn play_on(&mut self, ui: &mut Ui) {
        if let Some(last) = &mut self.playing {
            let now = Instant::now();
            self.time += (now - *last).as_secs_f32() * PACE;
            *last = now;
            ui.wake_after(BETWEEN_FRAMES);
        }
    }

    pub fn pick(&mut self, picked: Picked) {
        self.picked = picked;
        if let Picked::Route(route) = picked {
            self.route = route;
        }
    }

    /// Moves the sheet so that something shows, unless it does already.
    pub fn go_to(&mut self, who: Picked, courses: &[Course]) {
        let place = match who {
            Picked::Nothing => return,
            Picked::Thing(index) => self.level.things[index].place,
            Picked::Route(index) => {
                let course = &courses[index];
                course.at(course.length() / 2.0).0
            }
        };
        let center = self.view.center;
        let (across, down) = (self.view.shown.width * 0.42, self.view.shown.height * 0.42);
        if (place.x - center.x).abs() > across || (place.y - center.y).abs() > down {
            self.view.center = place;
        }
    }

    pub fn is_hidden(&self, group: Group) -> bool {
        self.hidden.contains(&group)
    }

    pub fn show_or_hide(&mut self, group: Group) {
        if self.is_hidden(group) {
            self.hidden.retain(|hidden| *hidden != group);
        } else {
            self.hidden.push(group);
        }
    }

    /// Changes the level. Undo takes it back.
    pub fn level_mut(&mut self) -> &mut Level {
        Rc::make_mut(&mut self.level)
    }

    /// Works on the ground with a brush and draws again what that changed.
    pub fn brush(&mut self, brush: Brush, place: Point, strength: f32) {
        let touched = Rc::make_mut(&mut self.land).brush(brush, place, self.reach, strength);
        let zoom = self.sheet.zoom;
        match Rc::get_mut(&mut self.sheet) {
            Some(sheet) => sheet.redo(&self.land, &self.scenery, touched),
            // The last picture still holds on to the old sheet, so it can't be changed.
            None => self.sheet = Rc::new(Sheet::new(&self.land, &self.scenery, zoom)),
        }
    }

    /// Makes the sheet fit another zoom or other land.
    pub fn redraw(&mut self) {
        self.sheet = Rc::new(Sheet::new(&self.land, &self.scenery, self.view.zoom));
    }

    pub fn changes(&self) -> usize {
        self.past.len()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(saved) = self.past.pop() {
            let now = self.bring_back(saved);
            self.future.push(now);
        }
    }

    pub fn redo(&mut self) {
        if let Some(saved) = self.future.pop() {
            let now = self.bring_back(saved);
            self.past.push(now);
        }
    }

    /// Goes to another state and returns the present one.
    fn bring_back(&mut self, saved: Saved) -> Saved {
        let now = std::mem::replace(&mut self.settled, saved);
        let is_same_land = Rc::ptr_eq(&self.land, &self.settled.land);
        self.land = self.settled.land.clone();
        self.level = self.settled.level.clone();
        if !is_same_land {
            self.redraw();
        }
        now
    }

    /// Once a change is finished, notes what was there before it.
    fn keep_history(&mut self) {
        let now = Saved {
            land: self.land.clone(),
            level: self.level.clone(),
        };
        if self.busy || now.is(&self.settled) {
            return;
        }
        self.past.push(std::mem::replace(&mut self.settled, now));
        if self.past.len() > MOST_SAVED {
            self.past.remove(0);
        }
        self.future.clear();
    }
}
