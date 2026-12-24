//! The smallest useful app.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> kroma::Result {
    let mut count = 0;
    kroma::run("Counter", move |ui| {
        ui.heading(format!("Count: {count}"));
        if ui.button("Add one").clicked() {
            count += 1;
        }
    })
}
