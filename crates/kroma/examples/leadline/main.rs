/*!
    Leadline, a dive planner. Its panels make way for a button that can be dragged anywhere, and
    its big photo lies behind real waves.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod buoy;
mod cards;
mod chart;
mod ink;
mod layout;
mod place;
mod planner;
mod scene;
mod sheet;
mod signs;
mod water;

use planner::Planner;

fn main() -> kroma::Result {
    let mut planner = Planner::new()?;
    kroma::app("Leadline")
        .size(layout::WIDTH, layout::HEIGHT)
        .theme(ink::theme())
        .add_font(ink::FILE)
        .run(move |ui| planner.show(ui))
}
