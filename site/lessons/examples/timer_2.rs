use std::time::{Duration, Instant};

use kroma::Ui;

struct Timer {
    left: Duration,
    /// When the time is up. Nothing while the timer is paused.
    ends: Option<Instant>,
}

impl Timer {
    fn new() -> Self {
        Self {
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
        ui.heading(clock(self.left));
        let running = self.ends.is_some();
        let label = if running { "Pause" } else { "Start" };
        if ui.main_button(label).clicked() {
            self.ends = if running {
                None
            } else {
                Some(Instant::now() + self.left)
            };
        }
    }
}

/// Minutes and seconds, as in 24:59.
fn clock(time: Duration) -> String {
    let seconds = time.as_secs_f32().ceil() as u32;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn main() -> kroma::Result {
    let mut timer = Timer::new();
    kroma::app("Focus")
        .size(360.0, 240.0)
        .run(move |ui| timer.view(ui))
}
