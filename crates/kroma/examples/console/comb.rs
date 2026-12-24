//! Switches shaped like the cells of a honeycomb.

use kroma::{Fill, Painter, Path, Point, Role, State, Ui};

use crate::{INK, NIGHT, SUN, WHITE, rgb};

const RADIUS: f32 = 38.0;
/// A pointed cell is this much narrower than it is tall.
const NARROW: f32 = 0.866;
const SPACE: f32 = 6.0;

/// The name of each cell, with its column in halves of a cell and its row.
const CELLS: [(&str, f32, f32); 7] = [
    ("1", 1.0, 0.0),
    ("2", 3.0, 0.0),
    ("3", 0.0, 1.0),
    ("4", 2.0, 1.0),
    ("5", 4.0, 1.0),
    ("6", 1.0, 2.0),
    ("7", 3.0, 2.0),
];

pub fn comb(ui: &mut Ui, cells: &mut [bool; CELLS.len()]) {
    let size = RADIUS * 2.0;
    let across = (size * NARROW + SPACE) / 2.0;
    let down = RADIUS * 1.5 + SPACE * NARROW;
    for ((name, column, row), on) in CELLS.into_iter().zip(cells) {
        ui.at(column * across, row * down, |ui| {
            let cell = Path::regular((RADIUS, RADIUS), RADIUS, 6);
            ui.custom(Role::Switch, format!("Slot {name}"))
                .size(size, size)
                .toggles(on)
                .draw(move |paint: &mut Painter, slot: &State| draw_cell(paint, slot, name))
                .form(cell);
        });
    }
}

fn draw_cell(paint: &mut Painter, slot: &State, name: &str) {
    let center = slot.area.center();
    let grown = RADIUS + 2.0 * slot.hover_amount - 3.0 * slot.press_amount;
    let cell = Path::regular(center, grown, 6);
    let honey = Fill::outward([(0.0, rgb(0xffe08a)), (0.6, SUN), (1.0, rgb(0xff7a3d))])
        .centered(0.5, 0.25)
        .reaching(1.3);
    paint.fill(&cell, INK);
    paint.fill(&cell, honey.fade(slot.on_amount));
    paint.stroke(&cell, 1.5, SUN.alpha(0.35 + 0.5 * slot.hover_amount));
    let inside = Path::regular(center, grown - 9.0, 6);
    let line = WHITE.alpha(0.18).mix(NIGHT.alpha(0.35), slot.on_amount);
    paint.stroke(&inside, kroma::Stroke::new(1.5).dashed(4.0, 5.0), line);
    let ink = WHITE.alpha(0.6).mix(NIGHT, slot.on_amount);
    paint.lettered(18.0, 700.0, |paint| {
        paint.text(slot.area, name, ink);
    });
    if slot.on {
        paint.circle(Point::new(center.x, center.y + 17.0), 2.0, NIGHT);
    }
}
