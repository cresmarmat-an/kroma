use std::time::Duration;

use kroma::Ui;

struct Timer {
    left: Duration,
}

impl Timer {
    fn new() -> Self {
        Self {
            left: Duration::from_secs(25 * 60),
        }
    }

    fn view(&mut self, ui: &mut Ui) {
        ui.heading(clock(self.left));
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
