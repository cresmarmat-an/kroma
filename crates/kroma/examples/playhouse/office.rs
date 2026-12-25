//! What the app remembers, and the plan of the house with the stage in the middle.

use std::rc::Rc;

use kroma::{Area, Color, Painter, Path, Point, Role, State, Style, Ui};

use crate::hall::{Chair, GLASS, MIDDLE, PRICES, chairs, is_taken};
use crate::ink::{BOLD, CARD, FADED, MAROON, MEDIUM, NIGHT, ORANGE, RED, Side, write};
use crate::scenery;
use crate::tickets;
use crate::view::{Eyes, Place};

pub const WIDTH: f32 = 1280.0;
pub const HEIGHT: f32 = 800.0;
/// A window smaller than this part of the sheet shows only a part of it.
const SMALLEST: f32 = 0.3;
/// The most chairs one person can book.
pub const MOST: usize = 6;
/// How quickly the eyes move to another chair. More is faster.
const HASTE: f32 = 6.5;
/// Closer than this, in meters, they have arrived.
const ARRIVED: f32 = 0.004;
/// How long the stamp takes to come down, in seconds.
const STAMP: f32 = 0.22;
/// Where the middle of the view is below the middle of the glass, and how large the view is, as
/// shares of the glass's radius.
const SHOWN_LOWER: f32 = 0.46;
const SHOWN_SMALLER: f32 = 0.66;
/// The space one chair takes, and how far around its middle it reacts.
const ROOM: f32 = 30.0;
const REACH: f32 = 13.5;

pub struct Night {
    pub day: &'static str,
    pub date: u32,
    pub time: &'static str,
    /// How full the house is.
    pub demand: f32,
}

pub const NIGHTS: [Night; 5] = [
    Night {
        day: "Thu",
        date: 14,
        time: "7.30",
        demand: 0.38,
    },
    Night {
        day: "Fri",
        date: 15,
        time: "7.30",
        demand: 0.62,
    },
    Night {
        day: "Sat",
        date: 16,
        time: "2.30",
        demand: 0.5,
    },
    Night {
        day: "Sat",
        date: 16,
        time: "7.30",
        demand: 0.8,
    },
    Night {
        day: "Sun",
        date: 17,
        time: "3.00",
        demand: 0.55,
    },
];

pub struct Office {
    chairs: Rc<[Chair]>,
    pub night: usize,
    /// The chairs on the tickets, in the order they were picked.
    pub chosen: Vec<usize>,
    /// Chairs that were booked here, with their night.
    booked: Vec<(usize, usize)>,
    /// The chair the stage is seen from, and where the eyes are on their way there.
    looked_from: usize,
    eyes: Place,
    time: f32,
    /// How far down the stamp is once the tickets are booked.
    pub stamp: Option<f32>,
}

impl Office {
    pub fn new() -> Self {
        let chairs: Rc<[Chair]> = chairs().into();
        let first = chairs
            .iter()
            .position(|chair| chair.row == 'F' && chair.number == 22)
            .unwrap_or(0);
        Self {
            night: 1,
            chosen: Vec::new(),
            booked: Vec::new(),
            looked_from: first,
            eyes: chairs[first].eyes,
            time: 0.0,
            stamp: None,
            chairs,
        }
    }

    pub fn chair(&self, index: usize) -> &Chair {
        &self.chairs[index]
    }

    pub fn total(&self) -> u32 {
        self.chosen
            .iter()
            .map(|&chair| self.chairs[chair].price)
            .sum()
    }

    pub fn show_night(&mut self, night: usize) {
        self.night = night;
        self.start_again();
    }

    pub fn book(&mut self) {
        let night = self.night;
        self.booked
            .extend(self.chosen.iter().map(|&chair| (night, chair)));
        self.stamp = Some(0.0);
    }

    pub fn start_again(&mut self) {
        self.chosen.clear();
        self.stamp = None;
    }

    fn is_free(&self, index: usize) -> bool {
        let night = self.night;
        !is_taken(&self.chairs[index], night, NIGHTS[night].demand)
            && !self.booked.contains(&(night, index))
    }

    fn pick(&mut self, index: usize) {
        if self.stamp.is_some() {
            self.start_again();
        }
        if let Some(place) = self.chosen.iter().position(|&chair| chair == index) {
            self.chosen.remove(place);
        } else if self.chosen.len() < MOST {
            self.chosen.push(index);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.go_on(ui);
        let window = ui.window_size();
        let zoom = (window.width / WIDTH)
            .min(window.height / HEIGHT)
            .max(SMALLEST);
        let left = (window.width - WIDTH) / 2.0;
        // The stage always touches the top of the window. The sheet grows around its middle.
        let top = HEIGHT * (zoom - 1.0) / 2.0;
        ui.at(left, top, |ui| {
            self.house(ui);
            tickets::show(ui, self);
        })
        .width(WIDTH)
        .height(HEIGHT)
        .style(Style::new().scale(zoom));
        if self.is_moving() {
            // Something may have started just now, after this frame was worked out.
            ui.animate();
        }
    }

    /// Whether the eyes or the stamp are still on their way.
    fn is_moving(&self) -> bool {
        self.stamp.is_some_and(|stamp| stamp < 1.0) || self.way_left() > 0.0
    }

    /// How far the eyes still have to go, in meters.
    fn way_left(&self) -> f32 {
        let aim = self.chairs[self.looked_from].eyes;
        aim.iter()
            .zip(self.eyes)
            .map(|(aim, eye)| (aim - eye).abs())
            .sum()
    }

    fn go_on(&mut self, ui: &mut Ui) {
        if !self.is_moving() {
            return;
        }
        let seconds = ui.animate();
        let aim = self.chairs[self.looked_from].eyes;
        if ui.wants_calm() || self.way_left() < ARRIVED {
            self.eyes = aim;
        }
        let share = 1.0 - (-seconds * HASTE).exp();
        for (eye, aim) in self.eyes.iter_mut().zip(aim) {
            *eye += (aim - *eye) * share;
        }
        self.time += seconds;
        self.stamp = self.stamp.map(|stamp| match ui.wants_calm() {
            true => 1.0,
            false => (stamp + seconds / STAMP).min(1.0),
        });
    }

    fn house(&mut self, ui: &mut Ui) {
        self.taken_chairs(ui);
        self.stage(ui);
        let mut picked = None;
        for index in 0..self.chairs.len() {
            if !self.is_free(index) {
                continue;
            }
            let (clicked, hovered) = self.free_chair(ui, index);
            if clicked {
                picked = Some(index);
            }
            if hovered {
                self.looked_from = index;
            }
        }
        if let Some(index) = picked {
            self.pick(index);
        }
        self.tag(ui);
        legend(ui);
    }

    fn stage(&self, ui: &mut Ui) {
        let chair = self.chairs[self.looked_from].clone();
        let (from, time) = (self.eyes, self.time);
        let away = self.way_left();
        let heads = scenery::heads_ahead(&chair);
        let label = format!("The stage as {} sees it", chair.name());
        ui.at(MIDDLE.x - GLASS, MIDDLE.y - GLASS, |ui| {
            ui.custom(Role::Image, label)
                .size(GLASS * 2.0, GLASS * 2.0)
                .draw(move |paint: &mut Painter, glass: &State| {
                    let middle = glass.area.center();
                    // The upper half of the glass is above the window.
                    let shown = Point::new(middle.x, middle.y + GLASS * SHOWN_LOWER);
                    let eyes = Eyes::new(from, shown, GLASS * SHOWN_SMALLER);
                    paint.clipped(glass.area, GLASS, |paint| {
                        paint.rect(glass.area, MAROON);
                        scenery::draw(paint, &eyes, time, &heads, 1.0 - (away * 0.8).min(1.0));
                    });
                });
        });
    }

    /// Chairs that other people have can't be pressed, so one drawing holds them all.
    fn taken_chairs(&self, ui: &mut Ui) {
        let taken: Vec<Chair> = (0..self.chairs.len())
            .filter(|&index| !self.is_free(index))
            .map(|index| self.chairs[index].clone())
            .collect();
        let label = format!("{} chairs are taken", taken.len());
        ui.at(0.0, 0.0, |ui| {
            ui.custom(Role::Image, label).size(WIDTH, HEIGHT).draw(
                move |paint: &mut Painter, plan: &State| {
                    for chair in &taken {
                        let place =
                            Point::new(plan.area.x + chair.place.x, plan.area.y + chair.place.y);
                        seat(paint, place, chair.turn, 1.0, FADED);
                    }
                    for (words, y) in [("CIRCLE", 533.0), ("GALLERY", 671.0)] {
                        let place = (plan.area.x + MIDDLE.x, plan.area.y + y);
                        write(paint, place, words, (14.0, BOLD), MAROON, Side::Middle);
                    }
                },
            );
        });
    }

    fn free_chair(&self, ui: &mut Ui, index: usize) -> (bool, bool) {
        let chair = &self.chairs[index];
        let is_chosen = self.chosen.contains(&index);
        let is_looked_from = self.looked_from == index;
        let (turn, number, price) = (chair.turn, chair.number, chair.price);
        let label = format!("{}, {price} pounds", chair.name());
        let mut on = is_chosen;
        let mut touched = (false, false);
        ui.at(
            chair.place.x - ROOM / 2.0,
            chair.place.y - ROOM / 2.0,
            |ui| {
                let mut response = ui
                    .custom(Role::Switch, label)
                    .size(ROOM, ROOM)
                    .toggles(&mut on)
                    .draw(move |paint: &mut Painter, state: &State| {
                        let middle = state.area.center();
                        let size = 1.0 + 0.16 * state.on_amount.max(state.hover_amount)
                            - 0.1 * state.press_amount;
                        let color = color_of(price).mix(NIGHT, state.on_amount);
                        seat(paint, middle, turn, size, color);
                        if is_chosen || state.hovered || is_looked_from {
                            let place = (middle.x, middle.y + 0.5);
                            write(
                                paint,
                                place,
                                &number.to_string(),
                                (13.0, BOLD),
                                CARD,
                                Side::Middle,
                            );
                        }
                    })
                    .form(Path::circle((ROOM / 2.0, ROOM / 2.0), REACH));
                touched = (
                    response.changed() || response.clicked(),
                    response.hovered() || response.focused(),
                );
            },
        );
        touched
    }

    /// Whose view the picture shows, on its lower edge.
    fn tag(&self, ui: &mut Ui) {
        let chair = &self.chairs[self.looked_from];
        let words = match chair.is_at_the_side() {
            true => format!("From {}, one side is hidden", chair.name()),
            false => format!("From {}", chair.name()),
        };
        const TALL: f32 = 26.0;
        const ROOM: f32 = 280.0;
        ui.at(MIDDLE.x - ROOM / 2.0, MIDDLE.y + GLASS - TALL + 4.0, |ui| {
            ui.custom(Role::Text, words.clone()).size(ROOM, TALL).draw(
                move |paint: &mut Painter, tag: &State| {
                    let mut width = 0.0;
                    paint.lettered(15.0, BOLD, |paint| width = paint.text_size(&words).width);
                    let middle = tag.area.center();
                    let paper = Area::new(
                        middle.x - width / 2.0 - 11.0,
                        tag.area.y,
                        width + 22.0,
                        TALL,
                    );
                    paint.rounded(paper, 4.0, CARD);
                    write(
                        paint,
                        (middle.x, middle.y),
                        &words,
                        (15.0, BOLD),
                        MAROON,
                        Side::Middle,
                    );
                },
            );
        });
    }
}

pub fn color_of(price: u32) -> Color {
    let [best, middle, _] = PRICES;
    match price {
        _ if price == best => RED,
        _ if price == middle => MAROON,
        _ => ORANGE,
    }
}

/// One chair from above: the cushion, and the back behind it.
fn seat(paint: &mut Painter, middle: Point, turn: f32, size: f32, color: Color) {
    let part = |x: f32, y: f32, width: f32, height: f32| {
        Area::new(
            middle.x + x * size,
            middle.y + y * size,
            width * size,
            height * size,
        )
    };
    paint.turned(-turn, middle, |paint| {
        paint.rounded(part(-9.0, -10.0, 18.0, 17.0), 5.0 * size, color);
        paint.rounded(part(-10.5, 8.2, 21.0, 3.4), 1.7 * size, color);
    });
}

fn legend(ui: &mut Ui) {
    ui.at(24.0, 690.0, |ui| {
        ui.custom(
            Role::Text,
            "Red chairs cost 42 pounds, dark ones 30 and orange ones 18",
        )
        .size(130.0, 90.0)
        .draw(|paint: &mut Painter, legend: &State| {
            let (left, top) = (legend.area.x, legend.area.y);
            for (index, price) in PRICES.into_iter().enumerate() {
                let y = top + 11.0 + index as f32 * 23.0;
                seat(paint, Point::new(left + 11.0, y), 0.0, 0.8, color_of(price));
                write(
                    paint,
                    (left + 28.0, y),
                    &format!("£{price}"),
                    (16.0, BOLD),
                    MAROON,
                    Side::Left,
                );
            }
            let y = top + 11.0 + PRICES.len() as f32 * 23.0;
            seat(paint, Point::new(left + 11.0, y), 0.0, 0.8, FADED);
            write(
                paint,
                (left + 28.0, y),
                "Taken",
                (16.0, MEDIUM),
                MAROON,
                Side::Left,
            );
        });
    });
}
