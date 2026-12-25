//! The panels beside and below the big photo.

use std::rc::Rc;

use kroma::{Area, Color, Fill, Painter, Path, Point, Role, State, Ui, rgb};

use crate::art::brush::at;
use crate::art::icon::{self, Icon};
use crate::ink::{
    CARD, CLOUD, INK, LIGHT, MEDIUM, NORMAL, PANEL, SEMIBOLD, Side, WHITE, YELLOW, write,
};
use crate::layout::{GAP, LIP, ROUND, SMALL, TALL, UNIT, UNIT_RADIUS, WHITE as WHITE_CARD};
use crate::place::{Crops, PLACES};
use crate::sheet::{Going, Sheet, on, press, show};

/// Quiet words on the white card and on the yellow one.
const ON_WHITE: Color = rgb(0x5d6466);
const ON_YELLOW: Color = rgb(0x5b4500);

/// Adds the two small photos. Returns which of them was picked.
pub fn photos(ui: &mut Ui, sheet: &Rc<Sheet>) -> Option<usize> {
    let mut picked = None;
    for (slot, area) in [(1, TALL), (2, SMALL)] {
        let form = if slot == 1 {
            &sheet.panels.tall
        } else {
            &sheet.panels.small
        };
        let label = format!("Show {}", PLACES[sheet.order[slot]].name);
        let clicked = press(
            ui,
            sheet,
            &label,
            (area, form),
            move |paint, sheet, state| {
                photo(paint, sheet, slot, area, state);
            },
        );
        if clicked {
            picked = Some(slot);
        }
    }
    picked
}

fn photo(paint: &mut Painter, sheet: &Sheet, slot: usize, area: Area, state: &State) {
    let form = if slot == 1 {
        &sheet.panels.tall
    } else {
        &sheet.panels.small
    };
    let (now, before) = (sheet.order[slot], sheet.former[slot]);
    let near = 1.0 + 0.05 * state.hover_amount - 0.02 * state.press_amount;
    let mut layer = |place: usize, shown: f32| {
        let Crops { tall, small, .. } = PLACES[place].crops;
        let crop = if slot == 1 { tall } else { small };
        let crop = closer(crop, area.center(), near);
        paint.faded(shown, |paint| {
            paint.picture_over(form, &sheet.photos[place], crop)
        });
    };
    layer(now, 1.0);
    // The words go before the new ones come, so they never lie over each other.
    let (place, shown) = if now == before {
        (now, 1.0)
    } else {
        layer(before, 1.0 - sheet.change);
        if sheet.change < 0.5 {
            (before, 1.0 - sheet.change * 2.0)
        } else {
            (now, sheet.change * 2.0 - 1.0)
        }
    };
    caption(paint, form, area, (place, shown), state);
}

/// A photo that comes closer to the point it is looked at.
fn closer(area: Area, middle: Point, factor: f32) -> Area {
    let onto = |from: f32, place: f32| from + (place - from) * factor;
    let (left, top) = (onto(middle.x, area.x), onto(middle.y, area.y));
    Area::new(left, top, area.width * factor, area.height * factor)
}

/// The name of a place on the lower end of its photo, and who made it.
fn caption(
    paint: &mut Painter,
    form: &Path,
    area: Area,
    (place, shown): (usize, f32),
    state: &State,
) {
    let place = &PLACES[place];
    let shade = Area::new(area.x, area.bottom() - 132.0, area.width, 132.0);
    let dark = rgb(0x030b10);
    let fade = [
        (0.0, dark.alpha(0.0)),
        (0.45, dark.alpha(0.5)),
        (1.0, dark.alpha(0.88)),
    ];
    paint.fill(form, Fill::straight(90.0, fade).over(shade));
    let (left, bottom) = (area.x + 20.0, area.bottom());
    let color = WHITE.mix(YELLOW, state.hover_amount);
    paint.faded(shown, |paint| {
        write(
            paint,
            (left, bottom - 57.0),
            place.name,
            (19.0, NORMAL),
            color,
            Side::Left,
        );
        write(
            paint,
            (left, bottom - 37.0),
            place.facts,
            (11.5, NORMAL),
            WHITE.alpha(0.9),
            Side::Left,
        );
        write(
            paint,
            (left, bottom - 19.0),
            place.credit,
            (10.0, NORMAL),
            WHITE.alpha(0.72),
            Side::Left,
        );
    });
}

pub fn person(paint: &mut Painter, middle: Point, radius: f32, initials: &str) {
    let (back, words) = match initials {
        "IM" => (INK, YELLOW),
        "JO" => (rgb(0x1c4fb0), WHITE),
        "RT" => (rgb(0xb4492f), WHITE),
        _ => (rgb(0xcfd6d4), INK),
    };
    paint.circle(middle, radius, back);
    write(
        paint,
        (middle.x, middle.y),
        initials,
        (radius * 0.66, SEMIBOLD),
        words,
        Side::Middle,
    );
}

/// What has to be ready before everybody goes in.
const CHECKS: [&str; 4] = [
    "Torches, and a spare",
    "Air shared once, dry",
    "Up at 15:12, no later",
    "Boat cover knows",
];

/// The white card: when the water stands still and who goes, or the list for the briefing.
pub fn next_drop(ui: &mut Ui, sheet: &Rc<Sheet>, is_open: &mut bool, checked: &mut [bool; 4]) {
    let opened = *is_open;
    show(
        ui,
        sheet,
        (Role::Group, "Slack water"),
        WHITE_CARD,
        move |paint, sheet, _| {
            paint.fill(&sheet.panels.white, CARD);
            if !opened {
                slack(paint, sheet);
            }
        },
    );
    if opened {
        for (index, check) in CHECKS.into_iter().enumerate() {
            tick(ui, sheet, (index, check), &mut checked[index]);
        }
    }
    let go = Area::new(262.0, 740.0, 82.0, 128.0);
    // The corners of the card, less the space between.
    let form = cut(sheet, &Path::rounded(go, [ROUND - 16.0; 4]));
    let label = if opened {
        "Close the briefing"
    } else {
        "Briefing"
    };
    let shape = form.clone();
    let clicked = press(ui, sheet, label, (go, &form), move |paint, _, state| {
        paint.fill(
            &shape,
            INK.mix(rgb(0x33393b), state.hover_amount)
                .mix(PANEL, state.press_amount),
        );
        let middle = go.center().x;
        let (word, sign) = if opened {
            ("Done", Icon::Back)
        } else {
            ("Briefing", Icon::Along)
        };
        write(
            paint,
            (middle, 784.0),
            word,
            (12.5, MEDIUM),
            WHITE,
            Side::Middle,
        );
        let shift = 3.0 * state.hover_amount * if opened { -1.0 } else { 1.0 };
        icon::draw(paint, sign, at(middle + shift, 820.0), 22.0, YELLOW);
    });
    if clicked {
        *is_open = !opened;
    }
}

fn slack(paint: &mut Painter, sheet: &Sheet) {
    let (time, length) = sheet.place().slack;
    write(
        paint,
        (38.0, 752.0),
        "Slack water",
        (13.0, MEDIUM),
        ON_WHITE,
        Side::Left,
    );
    let width = write(paint, (35.0, 793.0), time, (52.0, LIGHT), INK, Side::Left);
    write(
        paint,
        (35.0 + width + 10.0, 803.0),
        length,
        (13.0, NORMAL),
        ON_WHITE,
        Side::Left,
    );
    for (index, initials) in ["IM", "JO", "RT", "KA"].into_iter().enumerate() {
        let middle = at(54.0 + index as f32 * 27.0, 851.0);
        paint.circle(middle, 18.0, CARD);
        person(paint, middle, 16.0, initials);
    }
    write(
        paint,
        (166.0, 851.0),
        "Imke leads",
        (12.0, NORMAL),
        ON_WHITE,
        Side::Left,
    );
}

/// One line of the list, which can be ticked off.
fn tick(ui: &mut Ui, sheet: &Rc<Sheet>, (index, words): (usize, &'static str), on_it: &mut bool) {
    let row = Area::new(30.0, 738.0 + index as f32 * 34.0, 222.0, 30.0);
    let form = cut(sheet, &Path::rounded(row, [8.0; 4]));
    let shape = form.clone();
    ui.at(row.x, row.y, |ui| {
        ui.custom(Role::Switch, words)
            .size(row.width, row.height)
            .toggles(on_it)
            .draw(on(sheet, move |paint, _, state| {
                paint.fill(
                    &shape,
                    INK.alpha(0.06 * state.hover_amount + 0.05 * state.press_amount),
                );
                let middle = at(row.x + 17.0, row.y + 15.0);
                paint.circle(middle, 9.0, INK.alpha(state.on_amount));
                paint.stroke(
                    &Path::circle(middle, 8.25),
                    1.5,
                    INK.alpha(0.55).mix(INK, state.on_amount),
                );
                paint.faded(state.on_amount, |paint| {
                    icon::draw(paint, Icon::Tick, middle, 12.0, YELLOW)
                });
                let color = INK.mix(ON_WHITE, state.on_amount);
                write(
                    paint,
                    (row.x + 36.0, middle.y),
                    words,
                    (13.0, MEDIUM),
                    color,
                    Side::Left,
                );
            }))
            .form(form.moved(-row.x, -row.y));
    });
}

/// A shape after making way for the big button.
fn cut(sheet: &Sheet, form: &Path) -> Path {
    form.cut(&sheet.buoy, GAP, LIP)
}

/// The course on the yellow card, between these heights.
const SURFACE: f32 = 822.0;
const BOTTOM: f32 = 871.0;
const YELLOW_CARD: Area = Area::new(1196.0, 712.0, 228.0, 172.0);

/// The yellow card: how deep the dive goes, with its course. `probe` is where the user points.
pub fn deepest(ui: &mut Ui, sheet: &Rc<Sheet>, probe: &mut Option<f32>) {
    let area = YELLOW_CARD;
    let place = sheet.place();
    let mut share = probe.unwrap_or(place.deepest().0);
    let before = share;
    ui.at(area.x, area.y, |ui| {
        let mut course = ui
            .custom(Role::Slider, "Somewhere along the dive")
            .size(area.width, area.height)
            .value(&mut share, 0.0..=1.0);
        if let Some(point) = course.held_at().or(course.hovered_at()) {
            *probe = Some((point.x / area.width).clamp(0.0, 1.0));
        } else if share != before {
            *probe = Some(share);
        }
        let shown = *probe;
        let response = course.draw(on(sheet, move |paint, sheet, _| {
            draw_deepest(paint, sheet, shown)
        }));
        let mut response = response.form(sheet.panels.yellow.clone().moved(-area.x, -area.y));
        if !response.hovered() && !response.focused() {
            *probe = None;
        }
    });
}

fn draw_deepest(paint: &mut Painter, sheet: &Sheet, probe: Option<f32>) {
    let (area, form, place) = (YELLOW_CARD, &sheet.panels.yellow, sheet.place());
    paint.fill(form, YELLOW);
    let (deepest, most) = place.deepest();
    let (share, words) = match (probe, sheet.dive.going) {
        (Some(share), _) => (share, format!("{:.0}% of the way", share * 100.0)),
        (None, Going::Nowhere) => (deepest, "Deepest point".to_owned()),
        (None, Going::Down) => (sheet.dive.way, "Going down".to_owned()),
        (None, Going::AtTheBottom) => (sheet.dive.way, "At the bottom".to_owned()),
        (None, Going::Up) => (sheet.dive.way, "Coming up".to_owned()),
    };
    let depth = place.depth_at(share);
    write(
        paint,
        (1218.0, 740.0),
        &words,
        (13.0, MEDIUM),
        ON_YELLOW,
        Side::Left,
    );
    write(
        paint,
        (1215.0, 782.0),
        &sheet.depth(depth, 0),
        (52.0, LIGHT),
        INK,
        Side::Left,
    );

    let spot = |share: f32| {
        let down = place.depth_at(share) / most;
        at(
            area.x + area.width * share,
            SURFACE + (BOTTOM - SURFACE) * down,
        )
    };
    const POINTS: usize = 57;
    let points: Vec<Point> = (0..POINTS)
        .map(|index| spot(index as f32 / (POINTS - 1) as f32))
        .collect();
    // The line runs on past both ends, so its own ends never show.
    let first = at(area.x - 6.0, points[0].y);
    let last = at(area.right() + 6.0, points[POINTS - 1].y);
    let course: Vec<Point> = [first].into_iter().chain(points).chain([last]).collect();
    let line = Path::smooth(&course);
    let low = area.bottom() + 6.0;
    let below = line
        .clone()
        .line_to((last.x, low))
        .line_to((first.x, low))
        .close();
    inside(paint, sheet, |paint| {
        paint.fill(&below, INK.alpha(0.12));
        paint.stroke(&line, 2.0, INK);
        let here = spot(share);
        if probe.is_some() || sheet.is_diving() {
            paint.line(
                (here.x, SURFACE - 4.0),
                (here.x, here.y),
                1.0,
                INK.alpha(0.5),
            );
        }
        paint.circle(here, 5.0, INK);
    });
}

/// Cuts off what sticks out of the yellow card.
fn inside(paint: &mut Painter, sheet: &Sheet, draw: impl FnOnce(&mut Painter)) {
    paint.clipped(YELLOW_CARD, 0.0, |paint| {
        draw(paint);
        let beyond = Path::rounded(YELLOW_CARD.grow(GAP), [0.0; 4]);
        paint.fill(
            &beyond.and(&sheet.panels.yellow).even_odd(),
            crate::ink::GROUND,
        );
    });
}

/// The small round button that changes between meters and feet.
pub fn unit(ui: &mut Ui, sheet: &Rc<Sheet>, in_feet: &mut bool) {
    let area = Area::new(
        UNIT.x - UNIT_RADIUS,
        UNIT.y - UNIT_RADIUS,
        UNIT_RADIUS * 2.0,
        UNIT_RADIUS * 2.0,
    );
    let form = sheet.panels.unit.bounds();
    let label = if *in_feet { "Show meters" } else { "Show feet" };
    let clicked = press(
        ui,
        sheet,
        label,
        (area, &sheet.panels.unit),
        move |paint, sheet, state| {
            let color = PANEL
                .mix(rgb(0x3a4144), state.hover_amount)
                .mix(INK, state.press_amount);
            paint.fill(&sheet.panels.unit, color);
            let word = if sheet.in_feet { "m" } else { "ft" };
            let (middle, size) = (form.center(), form.width / (UNIT_RADIUS * 2.0));
            if size > 0.0 {
                write(
                    paint,
                    (middle.x, middle.y - 0.5),
                    word,
                    (16.0 * size, MEDIUM),
                    CLOUD,
                    Side::Middle,
                );
            }
        },
    );
    if clicked {
        *in_feet = !*in_feet;
    }
}
