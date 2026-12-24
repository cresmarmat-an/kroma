//! Times one whole frame of a tool window with 5,000 visible elements: running the app's code,
//! layout, and listing what to draw. The time the GPU takes is not in here.

use std::time::Instant;

use kroma::Ui;
use kroma::testing::Tester;

const ROWS: usize = 50;
const CELLS: usize = 33;
const FRAMES: usize = 300;

fn tool_window(ui: &mut Ui) {
    for row in 0..ROWS {
        ui.key(row).row(|ui| {
            for cell in 0..CELLS {
                ui.key(cell).row(|ui| {
                    ui.text(format!("{row}.{cell}"));
                    ui.button("Edit");
                });
            }
        });
    }
}

fn main() {
    let mut tester = Tester::new(tool_window).window(3840.0, 2160.0, 1.0);
    let elements = tester.elements().len();
    let mut times = Vec::with_capacity(FRAMES);
    for frame in 0..FRAMES {
        // A new window size makes Kroma do all of its work again.
        let width = 3840.0 - (frame % 2) as f32;
        let began = Instant::now();
        tester = tester.window(width, 2160.0, 1.0);
        times.push(began.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let at = |share: f64| times[((FRAMES - 1) as f64 * share) as usize];
    println!(
        "{elements} elements: {:.2} ms for half the frames, {:.2} ms for 99%",
        at(0.5),
        at(0.99)
    );
}
