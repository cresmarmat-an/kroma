//! The checks for a PC, in one window.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> kroma::Result {
    let mut count = 0;
    kroma::app("Kroma check")
        .size(860.0, 670.0)
        .run(move |ui| kroma_lab::pc(ui, &mut count))
}
