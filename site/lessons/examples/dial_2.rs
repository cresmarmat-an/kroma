use std::time::{Duration, Instant};

use kroma::{
    Align, BLACK, Color, Justify, Length, Painter, Path, Role, State,
    Style, Theme, Ui, WHITE, rgb,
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
                if ui.main_button(label).style(slab()).clicked() {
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

const CHARCOAL: Color = rgb(0x26292b);
const YELLOW: Color = rgb(0xffc928);

fn theme() -> Theme {
    let mut theme =
        Theme::dark().accent(YELLOW).radius(20.0).spacing(10.0);
    theme.background = CHARCOAL;
    theme.control = CHARCOAL.mix(WHITE, 0.08);
    theme.outline = CHARCOAL.mix(WHITE, 0.2);
    theme
}

/// Thick, like something you could pick up.
fn slab() -> Style {
    let side = YELLOW.mix(BLACK, 0.4);
    Style::new()
        .padding(36.0, 12.0)
        .radius(12.0)
        .shadow(side, 6.0, 0.0)
        .hovered(|style| style.fill(YELLOW.mix(WHITE, 0.3)))
        .pressed(|style| style.shadow(side, 2.0, 0.0))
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
        YELLOW.alpha(0.12),
    );
    paint.turned(-90.0 * button.hover_amount, center, |paint| {
        paint.stroke(
            &icon,
            2.0,
            YELLOW.alpha(0.7 + 0.3 * button.hover_amount),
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
        paint.stroke(
            &Path::circle(center, RING),
            14.0,
            WHITE.alpha(0.12),
        );
        paint.stroke(
            &Path::arc(center, RING, TOP, end),
            wide,
            YELLOW,
        );
        paint.lettered(56.0, 300.0, |paint| {
            paint.text(dial.area, &clock(left), WHITE);
        });
    })
    .disabled(running);
    *minutes != before
}

fn main() -> kroma::Result {
    let mut timer = Timer::new();
    kroma::app("Focus")
        .theme(theme())
        .size(360.0, 420.0)
        .run(move |ui| timer.view(ui))
}
