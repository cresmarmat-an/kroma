use kroma::Ui;

struct Settings {
    page: usize,
    large_text: bool,
    dark: bool,
    volume: f32,
}

impl Settings {
    fn view(&mut self, ui: &mut Ui) {
        ui.tabs(&mut self.page, &["Look", "Sound"]);
        match self.page {
            0 => {
                ui.toggle("Large text", &mut self.large_text);
                ui.toggle("Dark at night", &mut self.dark);
            }
            _ => {
                ui.text("Volume");
                ui.slider("Volume", &mut self.volume, 0.0..=100.0);
            }
        }
    }
}

fn main() -> kroma::Result {
    let mut settings = Settings {
        page: 0,
        large_text: false,
        dark: true,
        volume: 60.0,
    };
    kroma::app("Settings")
        .size(320.0, 150.0)
        .run(move |ui| settings.view(ui))
}
