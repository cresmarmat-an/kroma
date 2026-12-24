//! Six buttons cut from a ring, around a dial.

use kroma::{Area, Fill, Painter, Path, Point, Role, Shadow, State, Stroke, Ui};

use crate::{INK, MINT, ROSE, SUN, VIOLET, WHITE};

const SIZE: f32 = 440.0;
const MIDDLE: Point = Point::new(SIZE / 2.0, SIZE / 2.0);
const OUTER: f32 = 212.0;
const INNER: f32 = 136.0;
const DEGREES_EACH: f32 = 60.0;
/// Degrees left empty between two buttons.
const SPACE: f32 = 3.0;
const ICON: f32 = 34.0;

/// Names, and the text of SVG paths, as a design tool exports them.
const ABILITIES: [(&str, &str); 6] = [
    ("Shock", "M13 2L4 14h6l-1 8L18 10h-6z"),
    (
        "Heal",
        "M12 21C5 15 2 12 2 8a5 5 0 0110-2 5 5 0 0110 2c0 4-3 7-10 13z",
    ),
    ("Shield", "M12 2l8 3v6c0 5-3 9-8 11-5-2-8-6-8-11V5z"),
    ("Frost", "M12 2c4 5 7 8 7 12a7 7 0 01-14 0c0-4 3-7 7-12z"),
    ("Night", "M20 15A9 9 0 119 4a7 7 0 0011 11z"),
    (
        "Star",
        "M12.0 2.1 14.7 8.9 22.0 9.4 16.4 14.0 18.2 21.1 12.0 17.2 5.8 21.1 7.6 14.0 2.0 9.4 9.3 8.9z",
    ),
];

pub fn wheel(ui: &mut Ui, chosen: &mut usize, power: &mut f32) {
    ui.column(|ui| {
        for (index, (name, icon)) in ABILITIES.into_iter().enumerate() {
            let turn = index as f32 * DEGREES_EACH - 90.0;
            let icon = Path::svg(icon).unwrap_or_default();
            if wedge(ui, name, icon, turn, *chosen == index) {
                *chosen = index;
            }
        }
        let place = (SIZE - DIAL) / 2.0;
        ui.at(place, place, |ui| dial(ui, ABILITIES[*chosen].0, power));
    })
    .width(SIZE)
    .height(SIZE);
}

/// One slice of the ring. Only the slice reacts, though the control is as large as the wheel.
fn wedge(ui: &mut Ui, name: &str, icon: Path, middle: f32, chosen: bool) -> bool {
    let reach = (DEGREES_EACH - SPACE) / 2.0;
    let slice = Path::slice(MIDDLE, INNER, OUTER, middle - reach, middle + reach);
    let shape = slice.clone();
    let mut clicked = false;
    ui.at(0.0, 0.0, |ui| {
        clicked = ui
            .custom(Role::Button, name)
            .size(SIZE, SIZE)
            .draw(move |paint: &mut Painter, wedge: &State| {
                let area = wedge.area;
                let shape = shape.clone().moved(area.x, area.y);
                let lit = if chosen {
                    1.0
                } else {
                    wedge.hover_amount * 0.45
                };
                let ring = Fill::around(
                    -90.0,
                    [
                        (0.0, MINT),
                        (0.3, VIOLET),
                        (0.55, ROSE),
                        (0.8, SUN),
                        (1.0, MINT),
                    ],
                )
                .over(area);
                let angle = middle.to_radians();
                let push = 6.0 * lit - 4.0 * wedge.press_amount;
                let center = area.center();
                let at = |distance: f32| {
                    Point::new(
                        center.x + angle.cos() * distance,
                        center.y + angle.sin() * distance,
                    )
                };
                paint.fill(&shape, INK);
                paint.fill(&shape, ring.fade(lit * 0.9));
                paint.stroke(&shape, 1.5, ring.fade(0.8));
                let spot = Area::around(&[at((INNER + OUTER) / 2.0 + push)]).grow(ICON / 2.0);
                let color = WHITE.mix(INK, if chosen { 1.0 } else { 0.0 });
                paint.fill(&icon.clone().fit(spot), color);
            })
            .form(slice)
            .clicked();
    });
    clicked
}

const DIAL: f32 = 250.0;
const RING: f32 = 104.0;
/// The dial leaves a gap at the bottom.
const FROM: f32 = 135.0;
const SWEEP: f32 = 270.0;
const TICKS: usize = 41;
/// Dragging this far up goes from empty to full.
const TRAVEL: f32 = 260.0;

fn dial(ui: &mut Ui, name: &'static str, power: &mut f32) {
    let dial = ui
        .custom(Role::Slider, "Power")
        .size(DIAL, DIAL)
        .value(power, 0.0..=1.0);
    *power = (*power + dial.dragged_up() / TRAVEL).clamp(0.0, 1.0);
    let now = *power;
    dial.draw(move |paint: &mut Painter, dial: &State| {
        let center = dial.area.center();
        let end = FROM + SWEEP * now;
        let colors = Fill::around(
            FROM,
            [
                (0.0, MINT),
                (0.4, VIOLET),
                (0.75, ROSE),
                (0.9, ROSE),
                (1.0, MINT),
            ],
        )
        .over(dial.area);
        let track = Path::arc(center, RING, FROM, FROM + SWEEP);
        paint.stroke(&track, 12.0, WHITE.alpha(0.07));
        if now > 0.0 {
            paint.stroke(&Path::arc(center, RING, FROM, end), 12.0, colors);
        }

        for tick in 0..TICKS {
            let share = tick as f32 / (TICKS - 1) as f32;
            let color = WHITE.alpha(if share <= now { 0.8 } else { 0.2 });
            let length = if tick % 5 == 0 { 10.0 } else { 5.0 };
            paint.turned(FROM + SWEEP * share, center, |paint| {
                let start = center.x + RING - 16.0;
                paint.line((start - length, center.y), (start, center.y), 1.5, color);
            });
        }
        paint.turned(end, center, |paint| {
            let glow = Shadow {
                color: ROSE.alpha(0.7),
                drop: 0.0,
                blur: 14.0,
            };
            let knob = Area::around(&[Point::new(center.x + RING, center.y)])
                .grow(9.0 + dial.hover_amount * 2.0);
            paint.shadow(knob, 12.0, glow);
            paint.rounded(knob, 12.0, WHITE);
        });

        let words = Fill::gradient(MINT, VIOLET, 20.0);
        paint.lettered(54.0, 700.0, |paint| {
            paint.text(dial.area.down(-8.0), &format!("{:.0}", now * 100.0), words);
        });
        paint.lettered(13.0, 600.0, |paint| {
            paint.text(dial.area.down(30.0), name, WHITE.alpha(0.7));
        });
        let wave = Path::smooth(&[
            Point::new(center.x - 26.0, center.y + 62.0),
            Point::new(center.x - 13.0, center.y + 54.0),
            Point::new(center.x, center.y + 62.0),
            Point::new(center.x + 13.0, center.y + 70.0),
            Point::new(center.x + 26.0, center.y + 62.0),
        ]);
        paint.stroke(&wave, Stroke::new(3.0), Fill::gradient(MINT, ROSE, 0.0));
    });
}
