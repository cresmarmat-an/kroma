use std::fs;

use kroma::{Length, Ui};

const FILE: &str = "notes.txt";

struct Notes {
    text: String,
}

impl Notes {
    fn view(&mut self, ui: &mut Ui) {
        ui.text_area("Notes", &mut self.text)
            .hint("What do you want to remember?")
            .width(Length::Fill(1.0))
            .height(Length::Fill(1.0));
    }
}

fn main() -> kroma::Result {
    // There is no file yet when the app starts for the first time.
    let text = fs::read_to_string(FILE).unwrap_or_default();
    let mut notes = Notes { text };
    kroma::app("Notes")
        .size(420.0, 320.0)
        .run(move |ui| notes.view(ui))
}
