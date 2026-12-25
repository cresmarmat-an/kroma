/*!
    Playhouse, a theater's ticket office. Every chair is a button of its own, turned towards the
    stage, and the stage is drawn as each chair sees it.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hall;
mod ink;
mod office;
mod scenery;
mod tickets;
mod view;

use office::Office;

fn main() -> kroma::Result {
    let mut office = Office::new();
    let app = kroma::app("Playhouse")
        .size(office::WIDTH, office::HEIGHT)
        .theme(ink::theme());
    ink::FILES
        .into_iter()
        .fold(app, |app, file| app.add_font(file))
        .run(move |ui| office.show(ui))
}
