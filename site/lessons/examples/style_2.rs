use std::time::{Duration, Instant};

use kroma::{
    Align, BLACK, Color, Justify, Length, Style, Theme, Ui, WHITE,
    rgb,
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
            ui.heading(clock(self.left))
                .style(Style::new().font_size(64.0));
            if ui
                .slider("Minutes", &mut self.minutes, 1.0..=60.0)
                .disabled(running)
                .width(220.0)
                .changed()
            {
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
                if ui.button("Reset").clicked() {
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

fn main() -> kroma::Result {
    let mut timer = Timer::new();
    kroma::app("Focus")
        .theme(theme())
        .size(360.0, 280.0)
        .run(move |ui| timer.view(ui))
}
