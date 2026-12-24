//! What there is to say and to change about the thing that is picked.

use std::rc::Rc;

use kroma::{Area, Length, Painter, Role, State, Style, Ui};

use crate::app::{Picked, Skerry};
use crate::dial;
use crate::ink::{INK, LINE, MAGENTA, PAPER};
use crate::level::Kind;
use crate::parts::{Dragged, choice, fact, field_style, heading};
use crate::route::{Course, TOO_STEEP};

const SPEED: Dragged = Dragged {
    name: "Speed",
    unit: "m/s",
    range: (0.1, 12.0),
    pace: 0.02,
    decimals: 1,
};
const WAIT: Dragged = Dragged {
    name: "Waits",
    unit: "s at each end",
    range: (0.0, 600.0),
    pace: 0.5,
    decimals: 0,
};
const REACH: Dragged = Dragged {
    name: "Reaches",
    unit: "m",
    range: (4.0, 200.0),
    pace: 0.25,
    decimals: 0,
};

pub fn details(ui: &mut Ui, skerry: &mut Skerry, courses: &Rc<[Course]>) {
    ui.column(|ui| {
        ui.custom(Role::Group, "")
            .size(Length::Fill(1.0), 1.0)
            .draw(|paint: &mut Painter, line: &State| {
                let line = Area::new(line.area.x, line.area.y, line.area.width, 1.0);
                paint.rect(line, LINE);
            });
        match skerry.picked {
            Picked::Nothing => {
                heading(ui, "Nothing picked".to_owned(), String::new());
            }
            Picked::Route(index) => route(ui, skerry, index, &courses[index]),
            Picked::Thing(index) => thing(ui, skerry, index),
        }
    })
    .gap(0.0)
    .style(Style::new().fill(PAPER))
    .width(Length::Fill(1.0))
    .height(Length::Fill(1.0));
}

/// Returns whether the user is writing in the field, so a whole name is one step for Undo.
fn field(ui: &mut Ui, label: &str, hint: &str, words: &mut String) -> bool {
    let mut is_writing = false;
    ui.row(|ui| {
        is_writing = ui
            .text_field(label, words)
            .hint(hint)
            .style(field_style())
            .width(Length::Fill(1.0))
            .focused();
    })
    .style(Style::new().padding(12.0, 4.0))
    .width(Length::Fill(1.0));
    is_writing
}

fn route(ui: &mut Ui, skerry: &mut Skerry, index: usize, course: &Course) {
    let mut route = skerry.level.routes[index].clone();
    let before = (route.name.clone(), route.speed, route.wait, route.round);
    let corners = route.points.len();
    heading(ui, "Route".to_owned(), format!("{corners} corners"));
    skerry.busy |= field(ui, "Name of the route", "Name", &mut route.name);
    fact(ui, "Who", route.walker.clone(), INK);
    skerry.busy |= SPEED.show(ui, &mut route.speed);
    skerry.busy |= WAIT.show(ui, &mut route.wait);
    let ways = ["There and back", "Around"];
    route.round = choice(ui, "Goes", &ways, usize::from(route.round)) == 1;

    let walk = course.walk(&skerry.land);
    let seconds = route.seconds(course);
    let time = format!(
        "{:.0} min {:02.0} s",
        (seconds / 60.0).floor(),
        seconds % 60.0
    );
    fact(
        ui,
        "Length",
        format!("{:.0} m, {time}", course.length()),
        INK,
    );
    fact(
        ui,
        "Climbs",
        format!("{:.0} m up, {:.0} m down", walk.up, walk.down),
        INK,
    );
    let (degrees, along) = walk.steepest;
    let is_steep = degrees > TOO_STEEP;
    let mut words = format!("{degrees:.0}° at {along:.0} m");
    if is_steep {
        words += ", too steep to walk";
    }
    fact(ui, "Steepest", words, if is_steep { MAGENTA } else { INK });

    if before != (route.name.clone(), route.speed, route.wait, route.round) {
        skerry.level_mut().routes[index] = route;
    }
}

fn thing(ui: &mut Ui, skerry: &mut Skerry, index: usize) {
    let mut thing = skerry.level.things[index].clone();
    let before = (
        thing.name.clone(),
        thing.remark.clone(),
        thing.heading,
        thing.radius,
    );
    let place = format!("{:.0}, {:.0}", thing.place.x, thing.place.y);
    heading(ui, thing.kind.single().to_owned(), place);
    if thing.kind != Kind::Note {
        skerry.busy |= field(ui, "Name", "Name", &mut thing.name);
    }
    if thing.kind == Kind::Trigger {
        skerry.busy |= REACH.show(ui, &mut thing.radius);
    }
    let height = skerry.land.at(thing.place);
    let ground = if height < 0.0 {
        format!("{:.0} m of water", -height)
    } else {
        format!("{height:.0} m above the sea")
    };
    fact(ui, "Stands", ground, INK);
    if thing.kind.has_heading() {
        fact(ui, "Looks", towards(thing.heading), INK);
        ui.row(|ui| {
            skerry.busy |= dial::compass(ui, &mut thing.heading);
        })
        .style(Style::new().padding(90.0, 6.0));
    }
    skerry.busy |= field(ui, "Remark", "A remark for the others", &mut thing.remark);
    if before
        != (
            thing.name.clone(),
            thing.remark.clone(),
            thing.heading,
            thing.radius,
        )
    {
        skerry.level_mut().things[index] = thing;
    }
}

/// A direction as people say it, such as "south-west, 224°".
fn towards(heading: f32) -> String {
    const WINDS: [&str; 8] = [
        "north",
        "north-east",
        "east",
        "south-east",
        "south",
        "south-west",
        "west",
        "north-west",
    ];
    let index = (heading / 45.0).round() as usize % WINDS.len();
    format!("{}, {heading:.0}°", WINDS[index])
}
