use kroma::{Align, Ui};

struct Maps {
    /// How much of the map is here, from 0 to 1.
    done: f32,
    looks_for_newer: bool,
}

impl Maps {
    fn view(&mut self, ui: &mut Ui) {
        ui.text("Map of the coast");
        ui.progress("Map of the coast", self.done);
        if self.looks_for_newer {
            ui.row(|ui| {
                ui.busy("Looking");
                ui.quiet_text("Looking for newer maps");
            })
            .align(Align::Center);
        }
    }
}

fn main() -> kroma::Result {
    let mut maps = Maps {
        done: 0.62,
        looks_for_newer: true,
    };
    kroma::app("Maps")
        .size(320.0, 124.0)
        .run(move |ui| maps.view(ui))
}
