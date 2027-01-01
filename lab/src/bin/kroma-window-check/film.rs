//! A film over the whole screen that no click stops at.

use std::time::{Duration, Instant};

use kroma::{Area, Color, Painter, Role, State, Ui, Window, rgb};

use crate::questions::Answer;

const YELLOW: Color = rgb(0xffd21f);
const STRENGTH: f32 = 0.28;
const CLICKS: u32 = 3;
/// A film that somebody can't get rid of would be the end of the check.
const LONGEST: Duration = Duration::from_secs(20);
/// The first moments, in which windows open, would spoil the measurement.
const WARM_UP: Duration = Duration::from_secs(1);
const MEASURED: Duration = Duration::from_secs(4);
const BAR: f32 = 120.0;
/// How far the bar goes in a second, in screens.
const PACE: f32 = 0.4;

#[derive(Default)]
enum Mode {
    #[default]
    Off,
    Still {
        since: Instant,
    },
    Moving {
        since: Instant,
        pictures: u32,
        place: f32,
    },
}

#[derive(Default)]
pub struct Film {
    mode: Mode,
    clicks: u32,
    /// How many pictures a second, once they were measured, or why they weren't.
    measured: Option<String>,
}

impl Film {
    fn is_on(&self) -> bool {
        !matches!(self.mode, Mode::Off)
    }

    pub fn stop(&mut self) {
        self.mode = Mode::Off;
    }

    /// The button that puts the film on, and the one to click through it.
    pub fn clicks_through(&mut self, ui: &mut Ui) -> Option<Answer> {
        let is_on = self.is_on();
        ui.row(|ui| {
            if ui.button("Lay the film on").disabled(is_on).clicked() {
                self.clicks = 0;
                let since = Instant::now();
                self.mode = Mode::Still { since };
            }
            if ui.button(format!("Count: {}", self.clicks)).clicked() && is_on {
                self.clicks += 1;
            }
        });
        if is_on && self.clicks >= CLICKS {
            self.stop();
            return Some(Answer::Yes);
        }
        None
    }

    /// The button that starts the measurement.
    pub fn speed(&mut self, ui: &mut Ui) -> Option<Answer> {
        if ui.button("Start").disabled(self.is_on()).clicked() {
            self.measured = None;
            self.mode = Mode::Moving {
                since: Instant::now(),
                pictures: 0,
                place: 0.0,
            };
        }
        self.measured.clone().map(Answer::Found)
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let Some(screen) = ui.screens().first().cloned() else {
            return;
        };
        let window = Window::new("Kroma window check, the film")
            .covers(&screen)
            .transparent(true)
            .click_through(true)
            .on_top(true)
            .in_taskbar(false)
            .focused(false);
        let mut is_open = self.is_on();
        ui.window(window, &mut is_open, |ui| {
            if !ui.is_see_through() {
                self.measured = Some("the layer isn't see-through here".to_owned());
                self.stop();
                return;
            }
            ui.margin(0.0);
            self.draw(ui);
        });
        if !is_open {
            self.stop();
        }
    }

    fn draw(&mut self, ui: &mut Ui) {
        let size = ui.window_size();
        let canvas = |ui: &mut Ui, area: Area, color: Color| {
            ui.custom(Role::Image, "The film")
                .size(size.width, size.height)
                .draw(move |paint: &mut Painter, _: &State| paint.rect(area, color));
        };
        match &mut self.mode {
            Mode::Off => {}
            Mode::Still { since } => {
                let left = LONGEST.saturating_sub(since.elapsed());
                let whole = Area::new(0.0, 0.0, size.width, size.height);
                canvas(ui, whole, YELLOW.alpha(STRENGTH));
                if left.is_zero() {
                    self.stop();
                } else {
                    ui.wake_after(left);
                }
            }
            Mode::Moving {
                since,
                pictures,
                place,
            } => {
                *place = (*place + ui.animate() * PACE) % 1.0;
                let bar = Area::new(0.0, *place * size.height, size.width, BAR);
                canvas(ui, bar, YELLOW.alpha(0.6));
                let time = since.elapsed();
                if time >= WARM_UP {
                    *pictures += 1;
                }
                if time >= WARM_UP + MEASURED {
                    let rate = *pictures as f32 / MEASURED.as_secs_f32();
                    self.measured = Some(format!("{rate:.0}"));
                    self.stop();
                }
            }
        }
    }
}
