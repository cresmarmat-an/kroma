//! The counter in Kroma.

fn main() -> kroma::Result {
    let mut count = 0;
    kroma::run("Counter", move |ui| {
        ui.heading(format!("Count: {count}"));
        if ui.button("Add one").clicked() {
            count += 1;
        }
    })
}
