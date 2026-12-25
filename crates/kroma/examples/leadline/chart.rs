//! The ground plan: all places from above, three of which can be picked.

use std::rc::Rc;

use kroma::{Area, Fill, Painter, Path, Point, Role, Shadow, Ui, rgb};

use crate::art::brush::at;
use crate::art::plan::{self, Slab};
use crate::ink::{
    CARD, CLOUD, GROUND, INK, MEDIUM, NORMAL, PANEL, QUIET, SEMIBOLD, Side, WHITE, YELLOW, write,
};
use crate::layout::{GAP, PLAN};
use crate::place::PLACES;
use crate::sheet::{Sheet, press, show};

/// Where the slabs lie, as shares of a box somewhat larger than the panel.
const SEEDS: [(f32, f32); 19] = [
    (0.1, 0.12),
    (0.34, 0.02),
    (0.68, 0.1),
    (0.95, 0.06),
    (0.22, 0.31),
    (0.53, 0.29),
    (0.82, 0.24),
    (1.02, 0.3),
    (0.05, 0.52),
    (0.4, 0.56),
    (0.66, 0.53),
    (0.93, 0.5),
    (0.2, 0.7),
    (0.5, 0.82),
    (0.75, 0.71),
    (0.98, 0.78),
    (0.31, 0.97),
    (0.67, 1.0),
    (0.87, 0.93),
];
const BOX: Area = Area::new(938.0, 72.0, 500.0, 440.0);
/// Places without a photo.
const OTHERS: [(usize, &str); 5] = [
    (0, "Sill"),
    (4, "The Kitchen"),
    (12, "Long Gully"),
    (13, "Cold Door"),
    (14, "Organ Pipes"),
];

pub fn slabs() -> Rc<[Slab]> {
    plan::slabs(BOX, &SEEDS, 9.0).into()
}

/// Adds the plan, and returns which place was picked, if any.
pub fn add(ui: &mut Ui, sheet: &Rc<Sheet>, slabs: &Rc<[Slab]>) -> Option<usize> {
    let all = slabs.clone();
    show(
        ui,
        sheet,
        (Role::Image, "Ground plan of 19 places"),
        PLAN,
        move |paint, sheet, _| {
            draw(paint, sheet, &all);
        },
    );
    let mut picked = None;
    for (index, place) in PLACES.iter().enumerate() {
        let lifted = lifted(sheet, index);
        if index == sheet.order[0] {
            continue;
        }
        let slab = slabs[place.slab].clone();
        let top = slab.top(lifted);
        let form = on_plan(sheet, &top);
        let label = format!("Go to {}", place.name);
        let was_picked = press(
            ui,
            sheet,
            &label,
            (PLAN, &form),
            move |paint, sheet, state| {
                let glow = state.hover_amount * 0.1 + state.press_amount * 0.08;
                within(paint, sheet, |paint| {
                    paint.fill(&top, WHITE.alpha(glow));
                    paint.stroke(&top, 1.5, YELLOW.alpha(state.hover_amount * 0.9));
                });
            },
        );
        if was_picked {
            picked = Some(index);
        }
    }
    // The note lies on top of the slabs, also on the one that is pointed at.
    let bay = slabs[PLACES[0].slab].middle;
    let corner = at(bay.x + 12.0, bay.y + 27.0);
    show(
        ui,
        sheet,
        (
            Role::Image,
            "Jo: current turns at 15:12, we should be up by then",
        ),
        PLAN,
        move |paint, sheet, _| {
            paint.faded(lifted(sheet, 0), |paint| note(paint, corner));
        },
    );
    picked
}

/// How far the slab of a place is out of the ground, from 0 to 1.
fn lifted(sheet: &Sheet, place: usize) -> f32 {
    let is_now = place == sheet.order[0];
    let was_before = place == sheet.former[0];
    let eased = sheet.change * sheet.change * (3.0 - 2.0 * sheet.change);
    match (is_now, was_before) {
        (true, true) => 1.0,
        (true, false) => eased,
        (false, true) => 1.0 - eased,
        (false, false) => 0.0,
    }
}

/// Something on the plan only reacts where the plan is, below its heading.
fn on_plan(sheet: &Sheet, form: &Path) -> Path {
    let heading = 84.0;
    let is_there = |point: Point| point.y > heading && sheet.panels.plan.contains(point);
    if form
        .outline(1.0)
        .parts()
        .iter()
        .flat_map(|part| &part.points)
        .all(|point| is_there(*point))
    {
        return form.clone();
    }
    // The slab sticks out, so its points are drawn in to where the plan ends.
    let middle = form.bounds().center();
    form.clone().map(|point| {
        let mut point = point;
        for _ in 0..24 {
            if is_there(point) {
                break;
            }
            point = at(
                point.x + (middle.x - point.x) * 0.06,
                point.y + (middle.y - point.y) * 0.06,
            );
        }
        point
    })
}

fn within(paint: &mut Painter, sheet: &Sheet, draw: impl FnOnce(&mut Painter)) {
    draw(paint);
    // The slabs are cut off at the edge of the plan by laying the ground over what sticks out.
    let form = &sheet.panels.plan;
    paint.clipped(PLAN.grow(GAP / 2.0), 0.0, |paint| {
        let beyond = Path::rounded(PLAN.grow(GAP), [0.0; 4]);
        paint.fill(&beyond.and(form).even_odd(), GROUND);
    });
}

fn draw(paint: &mut Painter, sheet: &Sheet, slabs: &[Slab]) {
    paint.fill(&sheet.panels.plan, PANEL);
    let lift = |index: usize| {
        let place = PLACES.iter().position(|place| place.slab == index);
        place.map_or(0.0, |place| lifted(sheet, place))
    };
    within(paint, sheet, |paint| {
        paint.clipped(PLAN, 0.0, |paint| {
            for (index, slab) in slabs.iter().enumerate() {
                if lift(index) == 0.0 {
                    slab.draw(paint, 0.0);
                }
            }
            let top = Area::new(PLAN.x, PLAN.y, PLAN.width, 124.0);
            let fade = Fill::straight(90.0, [(0.0, PANEL), (0.46, PANEL), (1.0, PANEL.alpha(0.0))]);
            paint.fill(&Path::rounded(top, [0.0; 4]), fade);
            for (index, slab) in slabs.iter().enumerate() {
                if lift(index) > 0.0 {
                    slab.draw(paint, lift(index));
                }
            }
        });
        names(paint, sheet, slabs);
    });
    write(
        paint,
        (984.0, 48.0),
        "Ground plan",
        (21.0, NORMAL),
        WHITE,
        Side::Left,
    );
    write(
        paint,
        (1396.0, 48.0),
        "19 places, 11 dived",
        (12.0, NORMAL),
        QUIET,
        Side::Right,
    );
}

fn names(paint: &mut Painter, sheet: &Sheet, slabs: &[Slab]) {
    for (index, name) in OTHERS {
        let middle = slabs[index].middle;
        write(
            paint,
            (middle.x, middle.y),
            name,
            (11.5, NORMAL),
            QUIET,
            Side::Middle,
        );
    }
    for (index, place) in PLACES.iter().enumerate() {
        let (middle, lifted) = (slabs[place.slab].middle, lifted(sheet, index));
        let y = middle.y - 14.0 * lifted;
        paint.faded(1.0 - lifted, |paint| {
            plan::pin(paint, at(middle.x, middle.y - 14.0), YELLOW);
            write(
                paint,
                (middle.x, middle.y + 6.0),
                place.name,
                (12.0, MEDIUM),
                CLOUD,
                Side::Middle,
            );
        });
        paint.faded(lifted, |paint| {
            write(
                paint,
                (middle.x, y - 8.0),
                place.title[0],
                (13.0, SEMIBOLD),
                INK,
                Side::Middle,
            );
            write(
                paint,
                (middle.x, y + 7.0),
                place.title[1],
                (13.0, SEMIBOLD),
                INK,
                Side::Middle,
            );
        });
    }
}

/// A remark that hangs on a place, with who wrote it.
fn note(paint: &mut Painter, corner: Point) {
    const FACE: f32 = 17.0;
    let half = FACE + GAP;
    let bubble = Area::new(corner.x, corner.y, 204.0, half * 2.0);
    paint.shadow(
        bubble,
        half,
        Shadow {
            color: rgb(0x000000).alpha(0.5),
            drop: 8.0,
            blur: 18.0,
        },
    );
    paint.fill(&Path::rounded(bubble, [4.0, half, half, half]), CARD);
    crate::cards::person(paint, at(corner.x + half, corner.y + half), FACE, "JO");
    for (row, words) in ["Current turns at 15:12,", "we should be up by then."]
        .into_iter()
        .enumerate()
    {
        let place = (corner.x + 56.0, corner.y + 21.0 + row as f32 * 16.0);
        write(paint, place, words, (11.5, MEDIUM), INK, Side::Left);
    }
}
