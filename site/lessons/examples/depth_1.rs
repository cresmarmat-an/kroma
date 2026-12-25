use kroma::Ui;

fn view(ui: &mut Ui, dives: &mut u32) {
    if ui.button("Dive").clicked() {
        *dives += 1;
    }
}

fn main() -> kroma::Result {
    let mut dives = 0;
    kroma::app("Dive")
        .size(360.0, 220.0)
        .run(move |ui| view(ui, &mut dives))
}
