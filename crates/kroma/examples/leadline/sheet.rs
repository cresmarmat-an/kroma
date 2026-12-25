//! What all parts of the window share: the sheet they are drawn on, and what lies on top of it.

use std::rc::Rc;

use kroma::{Area, Painter, Path, Point, Role, State, Ui, rgb};

use crate::art::icon::{self, Icon};
use crate::buoy::Buoy;
use crate::ink::{GROUND, INK, SEMIBOLD, Side, WHITE, YELLOW, write};
use crate::layout::{BUTTON, GAP, LIP, Panels};
use crate::place::{PLACES, Photos, Place};

/// Which place is in the big panel, the tall one and the small one.
pub type Order = [usize; PLACES.len()];

/// The window at one moment.
pub struct Sheet {
    /// The top left corner of the sheet in the window.
    pub origin: Point,
    pub panels: Panels,
    /// The outline of the big button.
    pub buoy: Path,
    pub photos: Photos,
    pub order: Order,
    /// What was there before, and how much of it is gone, from 0 to 1.
    pub former: Order,
    pub change: f32,
    /// How deep the diver is, in meters, and what they do.
    pub dive: Dive,
    pub in_feet: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Going {
    Nowhere,
    Down,
    AtTheBottom,
    Up,
}

#[derive(Clone, Copy)]
pub struct Dive {
    /// How far along the course.
    pub way: f32,
    pub going: Going,
}

const FEET_IN_A_METER: f32 = 3.280_84;

impl Sheet {
    /// The place in the big panel.
    pub fn place(&self) -> &'static Place {
        &PLACES[self.order[0]]
    }

    pub fn is_diving(&self) -> bool {
        self.dive.going != Going::Nowhere
    }

    /// From 0 at the surface to 1 at the deepest point.
    pub fn sunk(&self) -> f32 {
        if !self.is_diving() {
            return 0.0;
        }
        let place = self.place();
        let (first, last) = (place.course[0].1, place.deepest().1);
        ((place.depth_at(self.dive.way) - first) / (last - first)).clamp(0.0, 1.0)
    }

    /// A depth in the unit that was chosen.
    pub fn depth(&self, meters: f32, digits: usize) -> String {
        if self.in_feet {
            format!("{:.0} ft", meters * FEET_IN_A_METER)
        } else {
            format!("{meters:.digits$} m")
        }
    }
}

/// Adds something to press. `form` is where it reacts, and `look` draws in units of the sheet.
pub fn press(
    ui: &mut Ui,
    sheet: &Rc<Sheet>,
    label: &str,
    (area, form): (Area, &Path),
    look: impl Fn(&mut Painter, &Sheet, &State) + 'static,
) -> bool {
    let mut clicked = false;
    ui.at(area.x, area.y, |ui| {
        clicked = ui
            .custom(Role::Button, label)
            .size(area.width, area.height)
            .draw(on(sheet, look))
            .form(form.clone().moved(-area.x, -area.y))
            .spill(SPILL)
            .clicked();
    });
    clicked
}

/// Adds something that only shows.
pub fn show(
    ui: &mut Ui,
    sheet: &Rc<Sheet>,
    (role, label): (Role, &str),
    area: Area,
    look: impl Fn(&mut Painter, &Sheet, &State) + 'static,
) {
    ui.at(area.x, area.y, |ui| {
        ui.custom(role, label)
            .size(area.width, area.height)
            .draw(on(sheet, look))
            .spill(SPILL);
    });
}

/// Shadows and labels reach this far out of what they belong to.
const SPILL: f32 = 60.0;

/// Makes a look count from the corner of the sheet.
pub fn on(
    sheet: &Rc<Sheet>,
    look: impl Fn(&mut Painter, &Sheet, &State) + 'static,
) -> impl Fn(&mut Painter, &State) + 'static {
    let sheet = sheet.clone();
    move |paint, state| {
        paint.moved(sheet.origin.x, sheet.origin.y, |paint| {
            look(paint, &sheet, state)
        });
    }
}

/**
    Lays the ground over everything that the button pushed away: words, signs and controls that lie
    on the cut part of a panel are cut with it.
*/
pub fn clear_around(paint: &mut Painter, whole: &Panels, cut: &Panels, buoy: &Buoy) {
    let (middle, radius) = (buoy.middle(), buoy.radius());
    let near = radius + GAP + LIP + 2.0;
    let area = Area::new(middle.x - near, middle.y - near, near * 2.0, near * 2.0);
    paint.clipped(area, 0.0, |paint| {
        for (whole, cut) in whole.all().into_iter().zip(cut.all()) {
            if whole != cut {
                // What is in one of the two and not in the other.
                paint.fill(&whole.clone().and(cut).even_odd(), GROUND);
            }
        }
        paint.circle(middle, radius + GAP, GROUND);
    });
}

/// The big button.
pub fn button(paint: &mut Painter, sheet: &Sheet, state: &State, buoy: &Buoy) {
    let (middle, radius) = (buoy.middle(), buoy.radius());
    let size = radius / BUTTON;
    let shade = rgb(0x000000).alpha(0.42 * buoy.lift());
    let drop = 7.0 * buoy.lift();
    // The shadow stays in the gap, as if the button were set into the sheet.
    paint.circle(
        (middle.x, middle.y + drop * 0.5),
        radius + drop * 0.45,
        shade,
    );
    let color = YELLOW.mix(WHITE, 0.18 * state.hover_amount * (1.0 - buoy.lift()));
    paint.circle(middle, radius, color);
    let (icon, word) = match sheet.dive.going {
        Going::Nowhere | Going::Up => (Icon::Down, "Dive"),
        Going::Down | Going::AtTheBottom => (Icon::Up, "Surface"),
    };
    icon::draw(
        paint,
        icon,
        Point::new(middle.x, middle.y - 8.0 * size),
        22.0 * size,
        INK,
    );
    write(
        paint,
        (middle.x, middle.y + 17.0 * size),
        word,
        (13.0 * size, SEMIBOLD),
        INK,
        Side::Middle,
    );
}
