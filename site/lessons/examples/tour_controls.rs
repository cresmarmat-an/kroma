use kroma::Ui;

struct Mixer {
    name: String,
    volume: f32,
    muted: bool,
    saved: u32,
}

impl Mixer {
    fn view(&mut self, ui: &mut Ui) {
        ui.heading("Mixer");
        ui.text_field("Name", &mut self.name)
            .hint("Name this track");
        ui.slider("Volume", &mut self.volume, 0.0..=100.0)
            .disabled(self.muted);
        ui.toggle("Mute", &mut self.muted);
        ui.row(|ui| {
            if ui.main_button("Save").clicked() {
                self.saved += 1;
            }
            if ui.button("Undo").disabled(self.saved == 0).clicked() {
                self.saved -= 1;
            }
        });
        ui.quiet_text(format!("Times saved: {}", self.saved));
    }
}

fn main() -> kroma::Result {
    let mut mixer = Mixer {
        name: String::new(),
        volume: 70.0,
        muted: false,
        saved: 0,
    };
    kroma::app("Mixer")
        .size(360.0, 320.0)
        .run(move |ui| mixer.view(ui))
}
