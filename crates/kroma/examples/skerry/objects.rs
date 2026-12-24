//! The list of everything on the map, by kind.

use std::rc::Rc;

use kroma::{Area, Length, Painter, Point, Role, State, Ui};

use crate::app::{Group, Picked, Skerry};
use crate::glyph::{self, Sign};
use crate::ink::{BODY, INK, LINE, MAGENTA, MEDIUM, NORMAL, PAPER, QUIET, SEMIBOLD, SMALL};
use crate::level::Kind;
use crate::parts::{Inside, Side, Type, field_style, wash, width_of, write, write_within};
use crate::route::Course;

const ROW: f32 = 21.0;
const EYE: f32 = 30.0;
/// The room that a title leaves for the scroll bar.
const SCROLL_BAR: f32 = 9.0;
const SEARCH: f32 = 42.0;

#[derive(Clone, Copy)]
enum Row {
    Title(Group, usize),
    One(Picked),
}

pub fn objects(ui: &mut Ui, skerry: &mut Skerry, courses: &Rc<[Course]>) {
    search(ui, skerry);
    let rows = rows(skerry);
    skerry.pointed_in_list = Picked::Nothing;
    if rows.is_empty() {
        ui.quiet_text(format!("Nothing is called \"{}\".", skerry.search))
            .style(kroma::Style::new().padding(14.0, 10.0));
        ui.spacer();
        return;
    }
    ui.list(rows.len(), ROW, |ui, index| match rows[index] {
        Row::Title(group, count) => title(ui, skerry, group, count),
        Row::One(who) => one(ui, skerry, courses, who),
    })
    .padding(0.0);
}

fn search(ui: &mut Ui, skerry: &mut Skerry) {
    let is_empty = skerry.search.is_empty();
    ui.row(|ui| {
        ui.text_field("Find by name", &mut skerry.search)
            .hint("Find by name")
            .style(field_style().padding(26.0, 4.0))
            .width(Length::Fill(1.0));
        ui.at(13.0, SEARCH / 2.0 - 9.0, |ui| {
            ui.custom(Role::Group, "")
                .size(0.0, 0.0)
                .draw(|paint: &mut Painter, sign: &State| {
                    Sign::Search.draw(paint, Point::new(sign.area.x, sign.area.y), QUIET);
                });
        });
        if !is_empty {
            let clear = ui.custom(Role::Button, "Show all").size(24.0, 24.0);
            if clear.clicked() {
                skerry.search.clear();
            }
            clear.draw(|paint: &mut Painter, button: &State| {
                paint.rounded(button.area, 2.0, wash(button));
                Sign::Clear.draw(paint, button.area.center(), INK);
            });
        }
    })
    .gap(4.0)
    .padding(9.0)
    .width(Length::Fill(1.0))
    .height(SEARCH);
}

/// The titles and names that fit the search. A title without a name under it is left out.
fn rows(skerry: &Skerry) -> Vec<Row> {
    let wanted = skerry.search.trim().to_lowercase();
    let fits = |name: &str| wanted.is_empty() || name.to_lowercase().contains(&wanted);
    let mut rows = Vec::new();
    let mut add = |group: Group, found: Vec<Picked>| {
        if !found.is_empty() {
            rows.push(Row::Title(group, found.len()));
            rows.extend(found.into_iter().map(Row::One));
        }
    };
    let routes = skerry.level.routes.iter().enumerate();
    let found = routes.filter(|(_, route)| fits(&route.name));
    add(
        Group::Routes,
        found.map(|(index, _)| Picked::Route(index)).collect(),
    );
    for kind in Kind::ALL {
        let things = skerry.level.things.iter().enumerate();
        let found = things.filter(|(_, thing)| thing.kind == kind && fits(thing.shown_name()));
        add(
            Group::Things(kind),
            found.map(|(index, _)| Picked::Thing(index)).collect(),
        );
    }
    rows
}

/// The name of a group, how many are in it, and an eye that shows or hides them on the map.
fn title(ui: &mut Ui, skerry: &mut Skerry, group: Group, count: usize) {
    let is_hidden = skerry.is_hidden(group);
    let name = match group {
        Group::Routes => "Routes",
        Group::Things(kind) => kind.plural(),
    };
    ui.custom(Role::Heading, name)
        .size(Length::Fill(1.0), ROW)
        .draw(move |paint: &mut Painter, row: &State| {
            let line = Area::new(row.area.x + 14.0, row.area.y, row.area.width + EYE, 1.0);
            paint.rect(line, LINE);
            let at = Point::new(row.area.x + 14.0, row.area.center().y + 1.0);
            let color = if is_hidden { QUIET } else { INK };
            let width = write(
                paint,
                at,
                name,
                Type::new(BODY, SEMIBOLD),
                color,
                Side::Left,
            );
            let beside = Point::new(at.x + width + 6.0, at.y + 0.5);
            let letters = Type::new(SMALL, NORMAL);
            write(
                paint,
                beside,
                &count.to_string(),
                letters,
                QUIET,
                Side::Left,
            );
        });
    let label = if is_hidden {
        format!("Show {name}")
    } else {
        format!("Hide {name}")
    };
    let eye = ui.custom(Role::Button, label).size(EYE, ROW);
    if eye.clicked() {
        skerry.show_or_hide(group);
    }
    eye.draw(Inside(move |paint: &mut Painter, eye: &State| {
        paint.rounded(eye.area.grow(-2.0), 2.0, wash(eye));
        let sign = if is_hidden { Sign::Hidden } else { Sign::Shown };
        let color = if is_hidden {
            MAGENTA
        } else {
            QUIET.mix(INK, eye.hover_amount)
        };
        let middle = eye.area.center();
        sign.draw(paint, Point::new(middle.x, middle.y + 1.0), color);
    }));
    ui.row(|_| {}).width(SCROLL_BAR);
}

fn one(ui: &mut Ui, skerry: &mut Skerry, courses: &Rc<[Course]>, who: Picked) {
    let (name, aside, group) = match who {
        Picked::Nothing => return,
        Picked::Route(index) => {
            let length = courses[index].length();
            (
                skerry.level.routes[index].name.clone(),
                format!("{length:.0} m"),
                Group::Routes,
            )
        }
        Picked::Thing(index) => {
            let thing = &skerry.level.things[index];
            (
                thing.shown_name().to_owned(),
                format!("{:.0}, {:.0}", thing.place.x, thing.place.y),
                Group::Things(thing.kind),
            )
        }
    };
    let is_picked = skerry.picked == who;
    let is_hidden = skerry.is_hidden(group);
    let is_pointed = skerry.pointed == who;
    let button = ui.custom(Role::Button, &name).size(Length::Fill(1.0), ROW);
    if button.clicked() {
        skerry.pick(who);
        skerry.go_to(who, courses);
    }
    let mut row = button.draw(Inside(move |paint: &mut Painter, row: &State| {
        let (mut color, mut quiet, mut behind) = (INK, QUIET, MAGENTA);
        if is_picked {
            paint.rect(row.area, MAGENTA);
            (color, quiet, behind) = (PAPER, PAPER, PAPER);
        } else {
            paint.rect(row.area, wash(row));
            if is_pointed {
                paint.rect(row.area, MAGENTA.alpha(0.10));
            }
        }
        if is_hidden && !is_picked {
            (color, behind) = (QUIET, QUIET);
        }
        let middle = row.area.center().y;
        let sign = Point::new(row.area.x + 23.0, middle);
        let ground = if is_picked { MAGENTA } else { PAPER };
        match group {
            Group::Routes => glyph::route(paint, sign, behind),
            Group::Things(kind) => glyph::kind(paint, kind, sign, behind, ground),
        }
        let small = Type::new(SMALL, NORMAL);
        let right = Point::new(row.area.right() - 17.0, middle);
        let taken = width_of(paint, &aside, small);
        write(paint, right, &aside, small, quiet, Side::Right);
        let left = row.area.x + 38.0;
        let room = Area::new(
            left,
            row.area.y,
            right.x - taken - 10.0 - left,
            row.area.height,
        );
        let weight = if is_picked { MEDIUM } else { NORMAL };
        write_within(paint, room, &name, Type::new(BODY, weight), color);
    }));
    if row.hovered() {
        skerry.pointed_in_list = who;
    }
}
