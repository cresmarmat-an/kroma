/*!
    Hollin Fell, the log of a weather station: a hundred thousand readings on printer paper, and a
    drum that draws the air pressure as it is turned.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod drum;
mod ink;
mod paper;
mod record;
mod station;

fn main() -> kroma::Result {
    let mut station = station::Station::new();
    let app = kroma::app("Hollin Fell")
        .theme(ink::theme())
        .size(1180.0, 760.0)
        .min_size(1160.0, 700.0);
    ink::FILES
        .into_iter()
        .fold(app, |app, file| app.add_font(file))
        .run(move |ui| station.show(ui))
}
