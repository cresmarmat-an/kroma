use std::time::{Duration, Instant};

use kroma::{
    Align, Area, Color, Fill, Justify, Length, Painter, Path, Point,
    Role, Shadow, State, Style, Theme, Ui, WHITE, rgb,
};

struct Timer {
    minutes: f32,
    left: Duration,
    /// When the time is up. Nothing while the timer is paused.
    ends: Option<Instant>,
}

impl Timer {
    fn new() -> Self {
        Self {
            minutes: 25.0,
            left: Duration::from_secs(25 * 60),
            ends: None,
        }
    }

    fn view(&mut self, ui: &mut Ui) {
        if let Some(ends) = self.ends {
            self.left =
                ends.saturating_duration_since(Instant::now());
            ui.wake_after(Duration::from_millis(200));
        }
        let running = self.ends.is_some();
        let label = if running { "Pause" } else { "Start" };
        ui.column(|ui| {
            if dial(ui, &mut self.minutes, self.left, running) {
                self.left = self.length();
            }
            ui.row(|ui| {
                if ui.main_button(label).style(glowing()).clicked() {
                    self.ends = if running {
                        None
                    } else {
                        Some(Instant::now() + self.left)
                    };
                }
                if ui
                    .button("Reset")
                    .look(reset)
                    .width(44.0)
                    .height(44.0)
                    .clicked()
                {
                    self.ends = None;
                    self.left = self.length();
                }
            });
        })
        .gap(20.0)
        .align(Align::Center)
        .justify(Justify::Center)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
    }

    /// How long the slider says, in whole minutes.
    fn length(&self) -> Duration {
        Duration::from_secs(60 * self.minutes.round() as u64)
    }
}

/// Minutes and seconds, as in 24:59.
fn clock(time: Duration) -> String {
    let seconds = time.as_secs_f32().ceil() as u32;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

const PLUM: Color = rgb(0x2a1633);
const PEACH: Color = rgb(0xffb199);

fn theme() -> Theme {
    let mut theme =
        Theme::dark().accent(PEACH).radius(20.0).spacing(10.0);
    theme.background = PLUM;
    theme.control = PLUM.mix(PEACH, 0.14);
    theme.outline = PLUM.mix(PEACH, 0.3);
    theme
}

const VIOLET: Color = rgb(0x9d6bff);
const ROSE: Color = rgb(0xff5d8f);

fn glowing() -> Style {
    Style::new()
        .fill(Fill::gradient(PEACH, ROSE, 45.0))
        .shadow(ROSE.alpha(0.45), 4.0, 18.0)
        .padding(32.0, 10.0)
        .hovered(|style| style.shadow(ROSE.alpha(0.7), 4.0, 26.0))
        .pressed(|style| style.scale(0.96))
}

/// An arrow that goes back, as a drawing tool would export it.
const BACK: &str = "M4 5v5h5M4.6 10A8 8 0 1 1 4 14";

/// A round button with that arrow. It winds back under the mouse.
fn reset(paint: &mut Painter, button: &State) {
    let center = button.area.center();
    let icon = Path::svg(BACK).unwrap_or_default();
    let icon = icon.fit(button.area.shrink(13.0));
    paint.circle(
        center,
        22.0 - 2.0 * button.press_amount,
        PEACH.alpha(0.12),
    );
    paint.turned(-90.0 * button.hover_amount, center, |paint| {
        paint.stroke(
            &icon,
            2.0,
            PEACH.alpha(0.7 + 0.3 * button.hover_amount),
        );
    });
}

const DIAL: f32 = 260.0;
const RING: f32 = 112.0;
/// The top of a circle. 0 degrees is on the right.
const TOP: f32 = -90.0;
/// Dragging this far up adds a minute.
const PIXELS_PER_MINUTE: f32 = 4.0;

/// A full circle is an hour. Says whether the user turned it.
fn dial(
    ui: &mut Ui,
    minutes: &mut f32,
    left: Duration,
    running: bool,
) -> bool {
    let hour = left.as_secs_f32() / 3600.0;
    let before = *minutes;
    let dial = ui
        .custom(Role::Slider, "Minutes")
        .size(DIAL, DIAL)
        .value(minutes, 1.0..=60.0);
    *minutes = (*minutes + dial.dragged_up() / PIXELS_PER_MINUTE)
        .clamp(1.0, 60.0);
    dial.draw(move |paint: &mut Painter, dial: &State| {
        let center = dial.area.center();
        let end = TOP + 360.0 * hour;
        let wide = 14.0 + 3.0 * dial.hover_amount;
        // It starts early, as the round end sticks out over the top.
        let warm = Fill::around(
            TOP - 10.0,
            [(0.0, PEACH), (0.5, ROSE), (1.0, VIOLET)],
        );
        paint.stroke(
            &Path::circle(center, RING),
            14.0,
            PEACH.alpha(0.1),
        );
        paint.stroke(
            &Path::arc(center, RING, TOP, end),
            wide,
            warm.over(dial.area),
        );
        marks(paint, center);
        handle(paint, center, end, wide);
        paint.lettered(48.0, 650.0, |paint| {
            paint.text(dial.area, &clock(left), WHITE);
        });
    })
    .disabled(running);
    *minutes != before
}

/// A line for every five minutes, longer at the quarters.
fn marks(paint: &mut Painter, center: Point) {
    for mark in 0..12 {
        let length = if mark % 3 == 0 { 10.0 } else { 5.0 };
        paint.turned(30.0 * mark as f32, center, |paint| {
            let from = center.x + RING - 18.0;
            paint.line(
                (from, center.y),
                (from - length, center.y),
                2.0,
                PEACH.alpha(0.4),
            );
        });
    }
}

/// The glowing knob at the end of the ring.
fn handle(
    paint: &mut Painter,
    center: Point,
    degrees: f32,
    wide: f32,
) {
    paint.turned(degrees, center, |paint| {
        let knob =
            Area::around(&[Point::new(center.x + RING, center.y)])
                .grow(wide * 0.8);
        let glow = Shadow {
            color: ROSE.alpha(0.8),
            drop: 0.0,
            blur: 16.0,
        };
        paint.shadow(knob, knob.width / 2.0, glow);
        paint.rounded(knob, knob.width / 2.0, WHITE);
    });
}

fn main() -> kroma::Result {
    let mut timer = Timer::new();
    kroma::app("Focus")
        .theme(theme())
        .size(360.0, 420.0)
        .run(move |ui| timer.view(ui))
}

#[cfg(test)]
mod tests {
    use kroma::testing::Tester;

    use super::*;

    fn open() -> Tester {
        let mut timer = Timer::new();
        Tester::new(move |ui| timer.view(ui))
            .window(360.0, 420.0, 1.0)
    }

    #[test]
    fn a_click_starts_it() -> kroma::Result {
        let mut test = open();
        test.click("Start")?;
        assert!(test.has("Pause"));
        Ok(())
    }

    #[test]
    fn turning_the_dial_sets_the_minutes() -> kroma::Result {
        let mut test = open();
        test.drag("Minutes", 0.0, -40.0)?;
        assert_eq!(minutes(&test), Some(35.0));
        Ok(())
    }

    #[test]
    fn a_running_timer_cannot_be_turned() -> kroma::Result {
        let mut test = open();
        test.click("Start")?;
        test.drag("Minutes", 0.0, -40.0)?;
        assert_eq!(minutes(&test), Some(25.0));
        Ok(())
    }

    #[test]
    fn it_draws() -> kroma::Result {
        let file = std::env::temp_dir().join("focus.png");
        open().screenshot()?.save(file)?;
        Ok(())
    }

    /// What a screen reader would say the dial is at.
    fn minutes(test: &Tester) -> Option<f32> {
        let elements = test.elements();
        let dial = elements
            .iter()
            .find(|element| &*element.label == "Minutes");
        dial?.value.map(|value| value.now)
    }
}
