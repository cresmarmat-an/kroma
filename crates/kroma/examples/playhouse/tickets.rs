//! The right side: the play, its nights, and the tickets on the counter.

use kroma::{Area, Painter, Path, Point, Role, State, Stroke, Ui};

use crate::ink::{BLACK, BOLD, CARD, MAROON, MEDIUM, NIGHT, POSTER, RED, Side, write};
use crate::office::{MOST, NIGHTS, Office};

const LEFT: f32 = 984.0;
const WIDE: f32 = 272.0;
const NIGHTS_TOP: f32 = 240.0;
const LEAF: (f32, f32) = (50.0, 62.0);
const TICKETS_TOP: f32 = 320.0;
const TICKET: f32 = 56.0;
const NEXT_TICKET: f32 = 61.0;
const COUNTER: f32 = 716.0;
/// Where the stub would be torn off, and the size of the bites there.
const TEAR: f32 = 200.0;
const BITE: f32 = 6.0;

pub fn show(ui: &mut Ui, office: &mut Office) {
    poster(ui);
    nights(ui, office);
    if office.chosen.is_empty() {
        nothing_yet(ui);
        return;
    }
    let mut given_back = None;
    for slot in 0..office.chosen.len() {
        if ticket(ui, office, slot) {
            given_back = Some(slot);
        }
    }
    if let Some(slot) = given_back {
        office.chosen.remove(slot);
    }
    if !office.chosen.is_empty() {
        counter(ui, office);
    }
}

fn poster(ui: &mut Ui) {
    let label = "The Tempest, by William Shakespeare, at the Pier Street Playhouse";
    ui.at(LEFT, 24.0, |ui| {
        ui.custom(Role::Text, label).size(WIDE, 204.0).draw(
            |paint: &mut Painter, poster: &State| {
                let Area { x, y, .. } = poster.area;
                write(
                    paint,
                    (x, y + 8.0),
                    "Pier Street Playhouse",
                    (17.0, BOLD),
                    MAROON,
                    Side::Left,
                );
                paint.font(POSTER, |paint| {
                    // The longer word fills the column.
                    const TRY: f32 = 100.0;
                    let mut width = 1.0;
                    paint.lettered(TRY, BLACK, |paint| width = paint.text_size("TEMPEST").width);
                    let size = TRY * WIDE / width;
                    write(
                        paint,
                        (x, y + 18.0 + size * 0.42),
                        "THE",
                        (size, BLACK),
                        RED,
                        Side::Left,
                    );
                    write(
                        paint,
                        (x, y + 18.0 + size * 1.16),
                        "TEMPEST",
                        (size, BLACK),
                        RED,
                        Side::Left,
                    );
                });
                let line = "William Shakespeare. 2 hours 20, with a break";
                write(
                    paint,
                    (x, y + 189.0),
                    line,
                    (15.0, MEDIUM),
                    MAROON,
                    Side::Left,
                );
            },
        );
    });
}

fn nights(ui: &mut Ui, office: &mut Office) {
    let mut picked = None;
    let step = (WIDE - LEAF.0) / (NIGHTS.len() - 1) as f32;
    for (index, night) in NIGHTS.iter().enumerate() {
        let label = format!("{} {} January, {}", night.day, night.date, night.time);
        let is_shown = office.night == index;
        ui.at(LEFT + index as f32 * step, NIGHTS_TOP, |ui| {
            let leaf = ui.custom(Role::Button, label).size(LEAF.0, LEAF.1).draw(
                move |paint: &mut Painter, state: &State| {
                    let area = state
                        .area
                        .down(-3.0 * state.hover_amount + 2.0 * state.press_amount);
                    let (paper, words) = if is_shown {
                        (NIGHT, CARD)
                    } else {
                        (CARD, MAROON)
                    };
                    paint.rounded(area, 5.0, paper);
                    let x = area.center().x;
                    write(
                        paint,
                        (x, area.y + 12.0),
                        night.day,
                        (14.0, MEDIUM),
                        words,
                        Side::Middle,
                    );
                    paint.font(POSTER, |paint| {
                        write(
                            paint,
                            (x, area.y + 31.0),
                            &night.date.to_string(),
                            (29.0, BLACK),
                            words,
                            Side::Middle,
                        );
                    });
                    write(
                        paint,
                        (x, area.y + 51.0),
                        night.time,
                        (13.0, MEDIUM),
                        words,
                        Side::Middle,
                    );
                },
            );
            if leaf.clicked() {
                picked = Some(index);
            }
        });
    }
    if let Some(index) = picked.filter(|&index| index != office.night) {
        office.show_night(index);
    }
}

fn nothing_yet(ui: &mut Ui) {
    let words = [
        "Move over the chairs to see the stage",
        "from each of them. Press one to take it.",
    ];
    ui.at(LEFT, TICKETS_TOP, |ui| {
        ui.custom(Role::Text, words.join(" "))
            .size(WIDE, TICKET + 16.0)
            .draw(move |paint: &mut Painter, empty: &State| {
                let line = Stroke::new(1.5).dashed(5.0, 5.0);
                paint.stroke(&paper(empty.area.shrink(1.0)), line, MAROON.alpha(0.55));
                for (index, words) in words.into_iter().enumerate() {
                    let y = empty.area.y + 26.0 + index as f32 * 20.0;
                    write(
                        paint,
                        (empty.area.x + 16.0, y),
                        words,
                        (15.0, MEDIUM),
                        MAROON,
                        Side::Left,
                    );
                }
            });
    });
}

/// One ticket, which goes back when it is pressed. Returns whether it was.
fn ticket(ui: &mut Ui, office: &Office, slot: usize) -> bool {
    let chair = office.chair(office.chosen[slot]);
    let night = &NIGHTS[office.night];
    let when = format!("{} {} January, {}", night.day, night.date, night.time);
    let (name, price, stamp) = (chair.name(), chair.price, office.stamp);
    let label = format!("Give back {name}");
    let mut clicked = false;
    ui.key(office.chosen[slot])
        .at(LEFT, TICKETS_TOP + slot as f32 * NEXT_TICKET, |ui| {
            let ticket = ui.custom(Role::Button, label).size(WIDE, TICKET).draw(
                move |paint: &mut Painter, state: &State| {
                    let area = state.area;
                    let paper = paper(area);
                    paint.fill(&paper, CARD);
                    let tear = Path::new()
                        .move_to((area.x + TEAR, area.y + BITE + 5.0))
                        .line_to((area.x + TEAR, area.bottom() - BITE - 3.0));
                    paint.stroke(&tear, Stroke::new(1.5).dashed(3.0, 4.0), MAROON.alpha(0.5));
                    paint.font(POSTER, |paint| {
                        write(
                            paint,
                            (area.x + 14.0, area.y + 21.0),
                            &name,
                            (27.0, BLACK),
                            MAROON,
                            Side::Left,
                        );
                    });
                    write(
                        paint,
                        (area.x + 14.0, area.y + 42.0),
                        &when,
                        (14.0, MEDIUM),
                        MAROON,
                        Side::Left,
                    );
                    let stub = area.x + (TEAR + WIDE) / 2.0;
                    let shown = if stamp.is_none() {
                        state.hover_amount
                    } else {
                        0.0
                    };
                    let color = RED.alpha(1.0 - shown);
                    paint.font(POSTER, |paint| {
                        write(
                            paint,
                            (stub, area.center().y),
                            &format!("£{price}"),
                            (27.0, BLACK),
                            color,
                            Side::Middle,
                        );
                    });
                    cross(paint, Point::new(stub, area.center().y), 7.0, shown);
                    if let Some(down) = stamp {
                        stamped(
                            paint,
                            Point::new(area.x + 158.0, area.center().y),
                            slot,
                            down,
                        );
                    }
                },
            );
            clicked = ticket.clicked() && stamp.is_none();
        });
    clicked
}

fn cross(paint: &mut Painter, middle: Point, size: f32, shown: f32) {
    let sign = Path::new()
        .move_to((middle.x - size, middle.y - size))
        .line_to((middle.x + size, middle.y + size))
        .move_to((middle.x + size, middle.y - size))
        .line_to((middle.x - size, middle.y + size));
    paint.stroke(&sign, 3.0, RED.alpha(shown));
}

/// A rubber stamp, never twice at the same angle.
fn stamped(paint: &mut Painter, middle: Point, slot: usize, down: f32) {
    const TILTS: [f32; MOST] = [-9.0, -5.0, -12.0, -7.0, -10.0, -4.0];
    let size = 1.0 + (1.0 - down) * 0.8;
    paint.turned(TILTS[slot % MOST], middle, |paint| {
        paint.scaled(size, middle, |paint| {
            let ink = NIGHT.alpha(0.85 * down);
            let frame = Area::new(middle.x - 35.0, middle.y - 13.0, 70.0, 26.0);
            paint.outline(frame, 3.0, 2.0, ink);
            write(
                paint,
                (middle.x, middle.y),
                "BOOKED",
                (17.0, BOLD),
                ink,
                Side::Middle,
            );
        });
    });
}

fn counter(ui: &mut Ui, office: &mut Office) {
    let count = office.chosen.len();
    let is_done = office.stamp.is_some();
    let words = match (is_done, count) {
        (true, _) => "See you there. Book more".to_owned(),
        (false, 1) => "Book 1 chair".to_owned(),
        (false, _) => format!("Book {count} chairs"),
    };
    if count == MOST && !is_done {
        let words = format!("{MOST} chairs is the most for one booking");
        ui.at(LEFT, COUNTER - 28.0, |ui| {
            ui.custom(Role::Text, words.clone()).size(WIDE, 24.0).draw(
                move |paint: &mut Painter, state: &State| {
                    let place = (state.area.x, state.area.center().y);
                    write(paint, place, &words, (15.0, MEDIUM), MAROON, Side::Left);
                },
            );
        });
    }
    let total = office.total();
    let mut clicked = false;
    ui.at(LEFT, COUNTER, |ui| {
        clicked = ui
            .custom(Role::Button, words.clone())
            .size(WIDE, 60.0)
            .draw(move |paint: &mut Painter, state: &State| {
                let area = state.area.down(2.0 * state.press_amount);
                let color = if is_done { MAROON } else { NIGHT };
                paint.fill(&paper(area), color.mix(CARD, 0.12 * state.hover_amount));
                let y = area.center().y;
                write(
                    paint,
                    (area.x + 18.0, y),
                    &words,
                    (19.0, BOLD),
                    CARD,
                    Side::Left,
                );
                if !is_done {
                    paint.font(POSTER, |paint| {
                        write(
                            paint,
                            (area.right() - 18.0, y),
                            &format!("£{total}"),
                            (32.0, BLACK),
                            CARD,
                            Side::Right,
                        );
                    });
                }
            })
            .clicked();
    });
    if clicked && is_done {
        office.start_again();
    } else if clicked {
        office.book();
    }
}

/// A ticket's outline, with a bite above and below where it tears.
fn paper(area: Area) -> Path {
    let tear = area.x + TEAR;
    let (left, top, right, bottom) = (area.x, area.y, area.right(), area.bottom());
    const ROUND: f32 = 5.0;
    Path::arc((left + ROUND, top + ROUND), ROUND, 180.0, 270.0)
        .arc_around((tear, top), BITE, 180.0, 0.0)
        .arc_around((right - ROUND, top + ROUND), ROUND, 270.0, 360.0)
        .arc_around((right - ROUND, bottom - ROUND), ROUND, 0.0, 90.0)
        .arc_around((tear, bottom), BITE, 0.0, -180.0)
        .arc_around((left + ROUND, bottom - ROUND), ROUND, 90.0, 180.0)
        .close()
}
