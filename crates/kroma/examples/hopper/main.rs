/*!
    Hopper, a small editor for pixel animations. A frog jumps in six pictures. Draw on it, change
    its colors while it moves, and add pictures of your own to the strip.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod bench;
mod sprite;

fn main() -> kroma::Result {
    let mut bench = bench::Bench::new();
    let app = kroma::app("Hopper")
        .theme(art::theme())
        .size(1240.0, 790.0)
        .min_size(1000.0, 660.0);
    art::FILES
        .into_iter()
        .fold(app, |app, file| app.add_font(file))
        .run(move |ui| bench.show(ui))
}
